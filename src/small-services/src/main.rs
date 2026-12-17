//! One executable, several systemd units (one per subcommand). Preserve each helper's UID,
//! groups, restart policy and failure isolation.
//!
//! Subcommands: `battery`, `wifi`, `volume`, `power`, `jack`, `echo`, `audioring`, `throttle`.
use std::{
    env, io,
    os::fd::RawFd,
    process::{Command, Stdio},
    time::Duration,
};

mod audioring;
mod echo;
mod keys;
mod power;
mod throttle;

/// Runs a helper command with a hard timeout; stderr/stdout are dropped.
fn run(seconds: u32, program: &str, args: &[&str]) -> io::Result<()> {
    let status = Command::new("/usr/bin/timeout")
        .args(["-k", "1", &seconds.to_string(), program])
        .args(args)
        .stdout(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{program} failed: {status}")))
    }
}

/// Waits for readiness on `fds` up to `wait` (forever when `None`).
fn poll(fds: &mut [libc::pollfd], wait: Option<Duration>) -> io::Result<()> {
    let ms = wait.map_or(-1, |v| {
        v.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32
    });
    // SAFETY: poll borrows exactly the initialized array for the duration of this call.
    if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, ms) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// A poll descriptor watching `fd` for input.
fn watch(fd: RawFd) -> libc::pollfd {
    libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    }
}

fn main() -> io::Result<()> {
    match env::args().nth(1).as_deref() {
        Some("battery") => power::battery(),
        Some("wifi") => power::wifi(),
        Some("volume") => keys::listen(keys::Mode::Volume),
        Some("power") => keys::listen(keys::Mode::Power),
        Some("jack") => keys::listen(keys::Mode::Jack),
        Some("echo") => echo::monitor(),
        Some("audioring") => audioring::run(),
        Some("throttle") => throttle::run(env::args().nth(2).as_deref()),
        _ => Err(io::Error::other(
            "expected battery, wifi, volume, power, jack, echo, audioring or throttle",
        )),
    }
}
