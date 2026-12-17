//! Diagnostic audio ring buffer (replaces device/q1-audioring.py).
//!
//! While a PulseAudio/PipeWire sink-input is active, keeps the last 90 s of monitor PCM audio
//! and 20 ms ALSA PCM status snapshots in memory. SIGUSR1 dumps both plus kernel/PipeWire/system
//! diagnostics into `/root/audioring-HHMMSS/`.

use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{self, Read, Write},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Seconds of audio kept in memory.
const KEEP_S: f64 = 90.0;
/// Monitor format: 48 kHz stereo s16le.
const RATE: u32 = 48_000;
const CH: u16 = 2;
const BPS: u16 = 2;
/// One 20 ms read from pw-record.
const CHUNK_BYTES: usize = (RATE as usize * CH as usize * BPS as usize) / 50;
const ALSA_STATUS: &str = "/proc/asound/card0/pcm0p/sub0/status";

/// How often ALSA status is sampled.
const STATUS_POLL: Duration = Duration::from_millis(20);
/// Ticks with no sink-input playing (1 s apart) before the recorder is stopped.
const IDLE_TICKS_BEFORE_STOP: u32 = 3;

static DUMP_REQ: AtomicBool = AtomicBool::new(false);

extern "C" fn on_usr1(_: libc::c_int) {
    DUMP_REQ.store(true, Ordering::SeqCst);
}

struct Ring {
    audio: VecDeque<(Instant, Vec<u8>)>,
    status: VecDeque<(Instant, f64, String)>,
}

impl Ring {
    fn new() -> Self {
        Self {
            audio: VecDeque::new(),
            status: VecDeque::new(),
        }
    }
}

fn trim<T>(dq: &mut VecDeque<(Instant, T)>, now: Instant, keep: Duration) {
    while let Some((t, _)) = dq.front() {
        if now.saturating_duration_since(*t) > keep {
            dq.pop_front();
        } else {
            break;
        }
    }
}

fn trim_status(dq: &mut VecDeque<(Instant, f64, String)>, now: Instant, keep: Duration) {
    while let Some((t, _, _)) = dq.front() {
        if now.saturating_duration_since(*t) > keep {
            dq.pop_front();
        } else {
            break;
        }
    }
}

fn format_alsa_status(raw: &str) -> String {
    let mut fields = Vec::new();
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once(':') {
            fields.push((k.trim(), v.trim()));
        }
    }
    let keys = ["state", "hw_ptr", "appl_ptr", "avail", "delay", "avail_max"];
    let mut parts = Vec::new();
    for key in keys {
        if let Some((_, v)) = fields.iter().find(|(k, _)| *k == key) {
            parts.push(format!("{key}={v}"));
        }
    }
    if parts.is_empty() {
        raw.trim().to_string()
    } else {
        parts.join(" ")
    }
}

fn write_wav(path: &std::path::Path, chunks: &[Vec<u8>]) -> io::Result<()> {
    let data_len: u32 = chunks
        .iter()
        .map(|c| c.len())
        .sum::<usize>()
        .min(u32::MAX as usize - 36) as u32;
    let byte_rate = RATE * CH as u32 * BPS as u32;
    let block_align = CH * BPS;
    let mut hdr = [0u8; 44];
    hdr[0..4].copy_from_slice(b"RIFF");
    hdr[4..8].copy_from_slice(&(36 + data_len).to_le_bytes());
    hdr[8..12].copy_from_slice(b"WAVE");
    hdr[12..16].copy_from_slice(b"fmt ");
    hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
    hdr[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    hdr[22..24].copy_from_slice(&CH.to_le_bytes());
    hdr[24..28].copy_from_slice(&RATE.to_le_bytes());
    hdr[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    hdr[32..34].copy_from_slice(&block_align.to_le_bytes());
    hdr[34..36].copy_from_slice(&(BPS * 8).to_le_bytes());
    hdr[36..40].copy_from_slice(b"data");
    hdr[40..44].copy_from_slice(&data_len.to_le_bytes());

    let mut f = File::create(path)?;
    f.write_all(&hdr)?;
    for c in chunks {
        f.write_all(c)?;
    }
    Ok(())
}

fn user_cmd(program: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new("/usr/bin/setpriv");
    cmd.args(["--reuid=1000", "--regid=1000", "--clear-groups", program])
        .args(args)
        .env("HOME", "/home/steamos")
        .env("XDG_RUNTIME_DIR", "/run/user/1000")
        .env("PULSE_SERVER", "unix:/run/user/1000/pulse/native");
    cmd
}

fn playing() -> bool {
    user_cmd(
        "/usr/bin/timeout",
        &["3", "pactl", "list", "short", "sink-inputs"],
    )
    .output()
    .ok()
    .is_some_and(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
}

fn wall_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn timestamp_hhmmss() -> String {
    let t = wall_secs() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    format!("{:02}{:02}{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
}

fn save_cmd_output(path: &std::path::Path, mut cmd: Command) {
    if let Ok(out) = cmd.output() {
        let mut buf = out.stdout;
        buf.extend_from_slice(&out.stderr);
        let _ = fs::write(path, buf);
    }
}

/// Writes the buffered audio and ALSA status plus recent logs to `/root/audioring-HHMMSS/`.
fn dump(ring: &Arc<Mutex<Ring>>) {
    let dir = std::path::PathBuf::from(format!("/root/audioring-{}", timestamp_hhmmss()));
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let (chunks, st) = {
        let g = ring.lock().unwrap();
        (g.audio.clone(), g.status.clone())
    };
    let t_end = wall_secs();
    let m0 = Instant::now();

    let raw_chunks: Vec<Vec<u8>> = chunks.iter().map(|(_, b)| b.clone()).collect();
    let _ = write_wav(&dir.join("monitor.wav"), &raw_chunks);

    if let Ok(mut f) = File::create(dir.join("monitor-chunks.txt")) {
        for (t, b) in &chunks {
            let wall = t_end - m0.saturating_duration_since(*t).as_secs_f64();
            let _ = writeln!(f, "{wall:.3} {}", b.len());
        }
    }
    if let Ok(mut f) = File::create(dir.join("alsa-status.txt")) {
        for (_, wall, text) in &st {
            let _ = writeln!(f, "{wall:.3} {text}");
        }
    }

    let mut k = Command::new("journalctl");
    k.args(["-k", "--since", "-3min", "--no-pager"]);
    save_cmd_output(&dir.join("kernel.txt"), k);

    let mut pw = Command::new("journalctl");
    pw.args(["--user-unit", "pipewire", "--since", "-3min", "--no-pager"]);
    save_cmd_output(&dir.join("pipewire.txt"), pw);

    let mut sys = String::new();
    for p in [
        "/proc/meminfo",
        "/proc/loadavg",
        "/proc/asound/card0/pcm0p/sub0/hw_params",
    ] {
        if let Ok(s) = fs::read_to_string(p) {
            sys.push_str(&s);
        }
    }
    let _ = fs::write(dir.join("system.txt"), sys);

    save_cmd_output(
        &dir.join("pwtop.txt"),
        user_cmd("/usr/bin/timeout", &["3", "pw-top", "-b", "-n", "2"]),
    );
    println!(
        "q1-audioring: dumped {:.0} s of audio to {}",
        chunks.len() as f64 * 0.02,
        dir.display()
    );
}

pub fn run() -> io::Result<()> {
    unsafe {
        libc::signal(libc::SIGUSR1, on_usr1 as *const () as usize);
    }
    let ring = Arc::new(Mutex::new(Ring::new()));
    let keep = Duration::from_secs_f64(KEEP_S);

    let st_ring = Arc::clone(&ring);
    thread::spawn(move || loop {
        let now = Instant::now();
        let text = match fs::read_to_string(ALSA_STATUS) {
            Ok(s) => format_alsa_status(&s),
            Err(e) => format!("err {e}"),
        };
        {
            let mut g = st_ring.lock().unwrap();
            g.status.push_back((now, wall_secs(), text));
            trim_status(&mut g.status, now, keep);
        }
        thread::sleep(Duration::from_millis(20));
    });

    let mut rec: Option<Child> = None;
    let mut idle = 0u32;
    loop {
        if DUMP_REQ.swap(false, Ordering::SeqCst) {
            dump(&ring);
        }
        let running = rec
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if !running {
            if let Some(mut c) = rec.take() {
                let _ = c.wait();
            }
            if playing() {
                if let Ok(mut child) = user_cmd(
                    "pw-record",
                    &[
                        "--target",
                        "quest1-output.monitor",
                        "--format",
                        "s16",
                        "--rate",
                        "48000",
                        "--channels",
                        "2",
                        "--raw",
                        "-",
                    ],
                )
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                {
                    if let Some(mut out) = child.stdout.take() {
                        let a_ring = Arc::clone(&ring);
                        thread::spawn(move || {
                            let mut buf = vec![0u8; CHUNK_BYTES];
                            loop {
                                match out.read(&mut buf) {
                                    Ok(0) | Err(_) => break,
                                    Ok(n) => {
                                        let now = Instant::now();
                                        let mut g = a_ring.lock().unwrap();
                                        g.audio.push_back((now, buf[..n].to_vec()));
                                        trim(&mut g.audio, now, keep);
                                    }
                                }
                            }
                        });
                    }
                    rec = Some(child);
                    idle = 0;
                }
            }
        } else if playing() {
            idle = 0;
        } else {
            idle += 1;
            if idle >= IDLE_TICKS_BEFORE_STOP {
                if let Some(mut c) = rec.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alsa_status_formatting() {
        let raw = "state: RUNNING\ntrigger_time: 1.0\nhw_ptr      : 1024\nappl_ptr    : 2048\navail       : 512\ndelay       : 1024\n";
        assert_eq!(
            format_alsa_status(raw),
            "state=RUNNING hw_ptr=1024 appl_ptr=2048 avail=512 delay=1024"
        );
        assert_eq!(format_alsa_status("closed\n"), "closed");
    }

    #[test]
    fn wav_header_and_payload() {
        let p = std::env::temp_dir().join(format!("q1-audioring-test-{}.wav", std::process::id()));
        write_wav(&p, &[vec![1, 2, 3, 4], vec![5, 6, 7, 8]]).unwrap();
        let bytes = fs::read(&p).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 8);
        assert_eq!(&bytes[44..], &[1, 2, 3, 4, 5, 6, 7, 8]);
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn ring_trims_old_entries() {
        let base = Instant::now();
        let mut dq = VecDeque::new();
        dq.push_back((base, 1u8));
        dq.push_back((base + Duration::from_secs(10), 2u8));
        trim(
            &mut dq,
            base + Duration::from_secs(15),
            Duration::from_secs(10),
        );
        assert_eq!(dq.len(), 1);
        assert_eq!(dq.front().unwrap().1, 2);
    }
}
