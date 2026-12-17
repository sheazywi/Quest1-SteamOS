//! Keeps the echo-cancel reference links in the PipeWire graph: when an echo-cancel microphone
//! (`quest1-mic-aec:`) exists, links both monitor channels into the echo-cancel sink's inputs;
//! otherwise removes them. Follows `pw-link -l -m` output and reconciles on changes.
use super::{poll, run, watch};
use std::{
    io::{self, Read},
    os::fd::AsRawFd,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

/// The (source, destination) links this helper manages.
const REF: [(&str, &str); 2] = [
    ("quest1-output:monitor_FL", "echo-cancel-sink:input_FL"),
    ("quest1-output:monitor_FR", "echo-cancel-sink:input_FR"),
];

/// Returns the links to change: `(port index, should_be_linked)`. An echo-cancel mic present in
/// the graph means both links should exist; `force` treats the mic as present.
fn changes(list: &str, force: bool) -> Vec<(usize, bool)> {
    let mut source = "";
    let mut active = force;
    let mut linked = [false; 2];
    for line in list.lines() {
        if !line.starts_with(char::is_whitespace) {
            source = line.trim();
        } else if let Some((_, dest)) = line.split_once("|->") {
            active |= source.starts_with("quest1-mic-aec:");
            if let Some(i) = REF.iter().position(|pair| *pair == (source, dest.trim())) {
                linked[i] = true;
            }
        }
    }
    linked
        .iter()
        .enumerate()
        .filter_map(|(i, on)| (*on != active).then_some((i, active)))
        .collect()
}

/// Applies the needed link changes from the current PipeWire graph; true when all commands worked.
fn reconcile(force: bool) -> io::Result<bool> {
    let graph = Command::new("/usr/bin/timeout")
        .args(["-k", "1", "10", "pw-link", "-l"])
        .output()?;
    if !graph.status.success() {
        return Err(io::Error::other("could not read PipeWire graph"));
    }
    let mut ok = true;
    for (i, add) in changes(&String::from_utf8_lossy(&graph.stdout), force) {
        let (src, dst) = REF[i];
        ok &= if add {
            run(3, "pw-link", &[src, dst])
        } else {
            run(3, "pw-link", &["-d", src, dst])
        }
        .is_ok();
    }
    Ok(ok)
}

/// Follows `pw-link -l -m` output, reconciling after coalesced graph changes.
fn follow(mut stream: impl Read + AsRawFd) -> io::Result<()> {
    let mut fds = [watch(stream.as_raw_fd())];
    let mut buf = [0; 16384];
    let mut delay = (!reconcile(false)?).then_some(Duration::from_secs(1));
    while !STOP.load(Ordering::Relaxed) {
        poll(&mut fds, delay)?;
        if fds[0].revents != 0 {
            if stream.read(&mut buf)? == 0 {
                break;
            }
            delay = Some(Duration::from_millis(50)); // coalesce graph changes
        } else {
            delay = (!reconcile(false)?).then_some(Duration::from_secs(1));
        }
    }
    Ok(())
}

pub fn monitor() -> io::Result<()> {
    // SAFETY: process-wide handler lives for the whole program and only sets
    // a lock-free flag. Do all PipeWire work on the normal control path.
    if unsafe { libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t) }
        == libc::SIG_ERR
    {
        return Err(io::Error::last_os_error());
    }
    let mut child = Command::new("pw-link")
        .args(["-l", "-m"])
        .stdout(Stdio::piped())
        .spawn()?;
    let res = follow(child.stdout.take().unwrap());
    let _ = child.kill();
    let _ = child.wait();
    if STOP.load(Ordering::Relaxed) {
        reconcile(true)?;
        return Ok(());
    }
    res // Restart=always reconnects after PipeWire exits.
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_graph() {
        let left = "quest1-output:monitor_FL\n  |-> echo-cancel-sink:input_FL\n";
        let right = "quest1-output:monitor_FR\n  |-> echo-cancel-sink:input_FR\n";
        let mic = "quest1-mic-aec:output_MONO\n  |-> client:input_MONO\n";
        let unrelated = "quest1-output:monitor_FL\n  |-> other:input_FL\n";
        assert_eq!(changes(left, false), [(0, false)]);
        assert_eq!(changes(right, true), [(0, true)]);
        assert_eq!(changes(&format!("{mic}{left}"), false), [(1, true)]);
        assert!(changes(&format!("{left}{right}{mic}"), false).is_empty());
        assert!(changes(unrelated, false).is_empty());
    }
}
