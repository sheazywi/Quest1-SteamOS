//! Linux hang diagnostics for Quest 1. Keep this resident even under heavy reclaim.
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    sync::mpsc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(5);
const MINUTE: Duration = Duration::from_secs(60);
const SLICE: Duration = Duration::from_millis(4);

#[derive(Debug)]
struct Sample {
    pid: u32,
    name: String,
    blocked: bool,
    ticks: u64,
    start: u64,
    cpu: i32,
    priority: u32,
    policy: u32,
    reported: Option<Instant>,
}

fn sample(pid: u32, data: &[u8]) -> Option<Sample> {
    // comm can contain spaces, right parentheses and non-UTF8 bytes.
    let end = data.iter().rposition(|b| *b == b')')?;
    let mut fields = std::str::from_utf8(data.get(end + 1..)?)
        .ok()?
        .split_ascii_whitespace();
    let state = fields.next()?;
    let flags: u64 = fields.nth(5)?.parse().ok()?; // field 9
    let blocked = state == "D" && flags & 0x00200000 == 0;
    let user: u64 = fields.nth(4)?.parse().ok()?; // field 14
    let system: u64 = fields.next()?.parse().ok()?;
    let start = fields.nth(6)?.parse().ok()?; // field 22
    let cpu = fields.nth(16)?.parse().ok()?; // field 39
    let priority = fields.next()?.parse().ok()?;
    let policy = fields.next()?.parse().ok()?;
    if !blocked && !matches!(policy, 1 | 2) {
        return None;
    }
    let left = data[..end].iter().position(|b| *b == b'(')?;
    Some(Sample {
        pid,
        name: String::from_utf8_lossy(&data[left + 1..end]).into_owned(),
        blocked,
        ticks: user.saturating_add(system),
        start,
        cpu,
        priority,
        policy,
        reported: None,
    })
}

fn ids(dir: &str) -> impl Iterator<Item = u32> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
}

fn scan() -> HashMap<u32, Sample> {
    let mut result = HashMap::new();
    let mut buf = [0; 1024];
    let mut deadline = Instant::now() + SLICE;
    for pid in ids("/proc") {
        let dir = format!("/proc/{pid}/task");
        for tid in ids(&dir) {
            if Instant::now() >= deadline {
                // sched_yield alone cannot give normal tasks a turn under FIFO.
                thread::sleep(Duration::from_micros(50));
                deadline = Instant::now() + SLICE;
            }
            let Ok(n) = File::open(format!("{dir}/{tid}/stat")).and_then(|mut f| f.read(&mut buf))
            else {
                continue;
            };
            if let Some(s) = sample(pid, &buf[..n]) {
                result.insert(tid, s);
            }
        }
    }
    result
}

fn log(kmsg: &mut File, msg: &str) {
    // One write per record, bounded even if a thread name contains a newline.
    let mut line = format!("<4>q1hang: {}", msg.replace(['\n', '\r'], " | ")).into_bytes();
    line.truncate(900);
    line.push(b'\n');
    let _ = kmsg.write_all(&line);
}

fn stack(readers: &mut Vec<JoinHandle<()>>, path: String) -> String {
    // A thread in exec can hold the exec lock indefinitely while waiting for storage.
    readers.retain(|r| !r.is_finished());
    if readers.len() >= 8 {
        return "(earlier reads still blocked)".into();
    }
    let (tx, rx) = mpsc::channel();
    let reader = thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let _ = tx.send(fs::read_to_string(path).unwrap_or_default());
        });
    let Ok(reader) = reader else {
        return "(reader unavailable)".into();
    };
    readers.push(reader);
    rx.recv_timeout(Duration::from_millis(300))
        .unwrap_or_else(|_| "(read timed out)".into())
}

fn field(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let mut f = line.split_ascii_whitespace();
        if f.next()? != key {
            return None;
        }
        f.next()?.parse().ok()
    })
}

fn top_rss(page: u64) -> String {
    let mut big = Vec::new();
    for pid in ids("/proc") {
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/statm")) else {
            continue;
        };
        if let Some(rss) = stat
            .split_ascii_whitespace()
            .nth(1)
            .and_then(|n| n.parse::<u64>().ok())
        {
            big.push((rss * page / 1048576, pid));
        }
    }
    big.sort_unstable();
    big.iter()
        .rev()
        .take(4)
        .map(|(mb, pid)| {
            let name = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
            format!("{} {mb} MB", name.trim())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() -> io::Result<()> {
    let mut kmsg = OpenOptions::new().write(true).open("/dev/kmsg")?;
    // SAFETY: Linux sysconf and mlockall take scalar arguments. A zeroed Linux
    // sched_param is valid, and the kernel copies it synchronously for this thread.
    let (hz, page) = unsafe {
        let hz = libc::sysconf(libc::_SC_CLK_TCK);
        let page = libc::sysconf(libc::_SC_PAGESIZE);
        if hz <= 0 || page <= 0 {
            return Err(io::Error::last_os_error());
        }
        if libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) != 0 {
            log(&mut kmsg, "could not lock memory");
        }
        let mut param: libc::sched_param = std::mem::zeroed();
        param.sched_priority = 1;
        // musl's scheduler wrapper left the static ARM64 build at SCHED_OTHER.
        // Linux pid 0 selects only the calling thread, before we create readers.
        if libc::syscall(
            libc::SYS_sched_setscheduler,
            0 as libc::c_long,
            libc::SCHED_FIFO as libc::c_long,
            &param as *const libc::sched_param,
        ) != 0
        {
            log(&mut kmsg, "could not set FIFO priority");
        }
        (hz as f64, page as u64)
    };
    let mut readers = Vec::new();
    let mut beat: Option<(Instant, u64, u64)> = None;
    let mut next = Instant::now() + INTERVAL;
    let mut prev = scan();
    let mut last = Instant::now();
    log(&mut kmsg, "started");
    loop {
        thread::sleep(next.saturating_duration_since(Instant::now()));
        next = Instant::now() + INTERVAL;
        let mut cur = scan();
        let now = Instant::now();
        let dt = (now - last).as_secs_f64();
        for (&tid, s) in &mut cur {
            let Some(old) = prev.get(&tid) else { continue };
            if s.start != old.start || s.pid != old.pid {
                continue;
            }
            s.reported = old.reported;
            if s.blocked && old.blocked && s.reported.is_none_or(|t| now - t >= MINUTE) {
                s.reported = Some(now);
                let base = format!("/proc/{}/task/{tid}", s.pid);
                let trace = stack(&mut readers, format!("{base}/stack"));
                let wchan = fs::read_to_string(format!("{base}/wchan")).unwrap_or_default();
                log(
                    &mut kmsg,
                    &format!(
                        "D for >{dt:.0} s: {} pid {} tid {tid} wchan {wchan}: {trace}",
                        s.name, s.pid
                    ),
                );
            }
            let pct = 100. * s.ticks.saturating_sub(old.ticks) as f64 / hz / dt;
            if matches!(s.policy, 1 | 2) && pct > 80. {
                let policy = if s.policy == 1 { "FIFO" } else { "RR" };
                log(&mut kmsg,&format!("RT thread {} pid {} tid {tid} ({policy} {}, cpu {}) ran {pct:.0} % of a CPU over {dt:.0} s",s.name,s.pid,s.priority,s.cpu));
            }
        }
        prev = cur;
        last = now;
        let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let mb = |key| field(&mem, key).unwrap_or(0) / 1024;
        let avail = mb("MemAvailable:");
        if beat.is_none_or(|(t, _, _)| now - t >= MINUTE) {
            let vm = fs::read_to_string("/proc/vmstat").unwrap_or_default();
            let load = fs::read_to_string("/proc/loadavg").unwrap_or_default();
            let load = load
                .split_ascii_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join(" ");
            let i = field(&vm, "pswpin").unwrap_or(0);
            let o = field(&vm, "pswpout").unwrap_or(0);
            let mut msg = format!("load {load}, available {avail} MB");
            if let Some((t, a, b)) = beat {
                let secs = (now - t).as_secs_f64();
                msg.push_str(&format!(
                    ", swap in {:.0} out {:.0} pages/s",
                    i.saturating_sub(a) as f64 / secs,
                    o.saturating_sub(b) as f64 / secs
                ));
            }
            log(&mut kmsg, &msg);
            beat = Some((now, i, o));
        }
        if avail < 500 && field(&mem, "MemAvailable:").is_some() {
            log(&mut kmsg,&format!("MEMORY avail {avail} MB free {} cached {} dirty {} writeback {} shmem {} swap used {} MB | {}",
                mb("MemFree:"),mb("Cached:"),mb("Dirty:"),mb("Writeback:"),mb("Shmem:"),
                mb("SwapTotal:").saturating_sub(mb("SwapFree:")),top_rss(page)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection() {
        for (state, flags, policy, keep) in [
            ("S", 0, 0, false),
            ("D", 2097152, 0, false),
            ("D", 0, 0, true),
            ("S", 0, 1, true),
            ("R", 0, 2, true),
        ] {
            let mut cols = vec!["0".to_owned(); 39];
            for (i, v) in [
                (6, flags),
                (11, 15),
                (12, 21),
                (19, 70),
                (36, 3),
                (37, 2),
                (38, policy),
            ] {
                cols[i] = v.to_string();
            }
            cols[0] = state.into();
            let s = sample(
                10,
                format!("11 (thread ) name) {}", cols.join(" ")).as_bytes(),
            );
            assert_eq!(s.is_some(), keep);
            if let Some(s) = s {
                assert_eq!(
                    (
                        s.name.as_str(),
                        s.ticks,
                        s.start,
                        s.cpu,
                        s.priority,
                        s.policy
                    ),
                    ("thread ) name", 36, 70, 3, 2, policy)
                );
            }
        }
        assert!(sample(3, b"1 (truncated) D").is_none());
    }

    #[test]
    fn memory_fields() {
        assert_eq!(
            field("SwapCached: 3 kB\nCached: 4096 kB", "Cached:"),
            Some(4096)
        );
        assert_eq!(field("MemFree: 0 kB", "MemAvailable:"), None);
    }

    #[test]
    fn stack_reader() {
        let mut readers = Vec::new();
        assert!(!stack(&mut readers, "/proc/self/stat".into()).is_empty());
        assert_eq!(stack(&mut readers, "/proc/missing-quest-task".into()), "");
    }
}
