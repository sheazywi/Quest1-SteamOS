use super::{poll, run, watch};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::Path,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Volume,
    Power,
    Jack,
}

fn devices(mode: Mode) -> io::Result<Vec<File>> {
    let mut files = Vec::new();
    for entry in fs::read_dir("/sys/class/input")? {
        let e = entry?;
        if !e.file_name().as_encoded_bytes().starts_with(b"event") {
            continue;
        }
        let Ok(name) = fs::read_to_string(e.path().join("device/name")) else {
            continue;
        };
        let matched = match mode {
            Mode::Power => name.trim() == "qpnp_pon",
            Mode::Volume => matches!(name.trim(), "qpnp_pon" | "gpio-keys"),
            Mode::Jack => name.trim().ends_with("Headphone Jack"),
        };
        if matched {
            files.push(
                OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NONBLOCK)
                    .open(Path::new("/dev/input").join(e.file_name()))?,
            );
            if mode == Mode::Jack {
                break;
            }
        }
    }
    Ok(files)
}

fn waking() -> bool {
    if Path::new("/run/quest1-standby").exists() {
        return true;
    }
    let Some(wake) = fs::read_to_string("/run/quest1-standby-wake")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
    else {
        return false;
    };
    // SAFETY: clock_gettime fills a writable timespec, read only on success.
    unsafe {
        let mut ts = std::mem::MaybeUninit::uninit();
        if libc::clock_gettime(libc::CLOCK_MONOTONIC, ts.as_mut_ptr()) != 0 {
            return true;
        }
        let ts = ts.assume_init();
        ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9 - wake < 1.
    }
}

fn plugged(file: &File) -> io::Result<bool> {
    let mut bits = [0u8; 8];
    // SAFETY: EVIOCGSW(8) writes eight bytes to bits. The fd stays open throughout.
    if unsafe { libc::ioctl(file.as_raw_fd(), 0x8008451Bu32 as _, bits.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(bits[0] & 4 != 0)
}

#[derive(Debug, PartialEq)]
enum Action {
    Volume(u16),
    Power(bool),
    Route(bool),
}

fn apply(action: Action) -> io::Result<()> {
    match action {
        Action::Route(on) => run(
            10,
            "/usr/local/sbin/holo-audio",
            &["output", if on { "headphones" } else { "speaker" }],
        ),
        Action::Power(long) => run(
            5,
            "/usr/bin/env",
            &[
                "DISPLAY=:1",
                "LD_LIBRARY_PATH=/home/steamos/.local/share/Steam/steamrtarm64",
                "/home/steamos/.local/share/Steam/steamrtarm64/steam",
                "-ifrunning",
                if long {
                    "steam://longpowerpress"
                } else {
                    "steam://shortpowerpress"
                },
            ],
        ),
        Action::Volume(code) => {
            let mut step = env::var("QUEST1_VOLUME_STEP").unwrap_or_else(|_| "5%".into());
            if code == 115 {
                let _ = run(3, "wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"]);
                step.push('+');
            } else {
                step.push('-');
            }
            run(
                3,
                "wpctl",
                &["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", &step],
            )
        }
    }
}

#[derive(Default)]
struct Keys {
    held: Option<(u16, Instant)>,
    dropped: bool,
    jack: bool,
}

impl Keys {
    fn repeat(&mut self, now: Instant) -> Option<Action> {
        let (key, deadline) = self.held?;
        if now < deadline {
            return None;
        }
        if key == 116 {
            self.held = None;
            Some(Action::Power(true))
        } else {
            self.held = Some((key, now + Duration::from_millis(120)));
            Some(Action::Volume(key))
        }
    }

    fn event(
        &mut self,
        mode: Mode,
        (kind, code, value): (u16, u16, i32),
        now: Instant,
        wake: bool,
        resync: impl FnOnce() -> io::Result<bool>,
    ) -> io::Result<Option<Action>> {
        if kind == 0 && code == 3 {
            // SYN_DROPPED
            self.dropped = true;
            self.held = None;
        } else if self.dropped {
            if kind == 0 && code == 0 {
                self.dropped = false;
                if mode == Mode::Jack {
                    self.jack = resync()?;
                    return Ok(Some(Action::Route(self.jack)));
                }
            }
        } else if mode == Mode::Jack && kind == 5 && code == 2 && (value != 0) != self.jack {
            self.jack = value != 0;
            return Ok(Some(Action::Route(self.jack)));
        } else if kind == 1 {
            match (mode, code, value) {
                (Mode::Power, 116, 1) => {
                    self.held = (!wake).then_some((116, now + Duration::from_secs(1)))
                }
                (Mode::Power, 116, 0) => {
                    return Ok(self
                        .held
                        .take()
                        .map(|(_, deadline)| Action::Power(now >= deadline)))
                }
                (Mode::Volume, 114 | 115, 1) => {
                    self.held = Some((code, now + Duration::from_millis(400)));
                    return Ok(Some(Action::Volume(code)));
                }
                (Mode::Volume, 114 | 115, 0) if self.held.is_some_and(|(key, _)| key == code) => {
                    self.held = None
                }
                _ => {}
            }
        }
        Ok(None)
    }
}

pub fn listen(mode: Mode) -> io::Result<()> {
    let files = loop {
        let files = devices(mode)?;
        if !files.is_empty() {
            break files;
        }
        if mode != Mode::Jack {
            return Err(io::Error::other("no matching input devices"));
        }
        thread::sleep(Duration::from_secs(5));
    };
    let mut keys = Keys::default();
    if mode == Mode::Jack {
        keys.jack = plugged(&files[0])?;
        apply(Action::Route(keys.jack))?;
    }
    let mut fds: Vec<_> = files.iter().map(|f| watch(f.as_raw_fd())).collect();
    // Linux ARM64 input_event consists of a 16-byte timeval and HHi.
    let mut buf = [0; 24 * 64];
    loop {
        poll(
            &mut fds,
            keys.held
                .map(|(_, at)| at.saturating_duration_since(Instant::now())),
        )?;
        for (fd, mut file) in fds.iter().zip(&files) {
            if fd.revents == 0 {
                continue;
            }
            let n = match file.read(&mut buf) {
                Ok(0) => return Err(io::Error::other("input device disconnected")),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                n => n?,
            };
            for ev in buf[..n].as_chunks::<24>().0 {
                let kind = u16::from_ne_bytes([ev[16], ev[17]]);
                let code = u16::from_ne_bytes([ev[18], ev[19]]);
                let value = i32::from_ne_bytes(ev[20..24].try_into().unwrap());
                let wake = mode == Mode::Power && (kind, code, value) == (1, 116, 1) && waking();
                if let Some(act) =
                    keys.event(mode, (kind, code, value), Instant::now(), wake, || {
                        plugged(file)
                    })?
                {
                    apply(act)?;
                }
            }
        }
        if let Some(action) = keys.repeat(Instant::now()) {
            apply(action)?;
            if let Some((_, deadline)) = &mut keys.held {
                *deadline = Instant::now() + Duration::from_millis(120);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_sequences() {
        let mut k = Keys::default();
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        for wake in [true, false] {
            k.event(Mode::Power, (1, 116, 1), now, wake, || Ok(false))
                .unwrap();
            assert_eq!(k.repeat(later), (!wake).then_some(Action::Power(true)));
            assert_eq!(
                k.event(Mode::Power, (1, 116, 0), later, false, || Ok(false))
                    .unwrap(),
                None
            );
        }
        k.event(Mode::Power, (1, 116, 1), now, false, || Ok(false))
            .unwrap();
        assert_eq!(
            k.event(Mode::Power, (1, 116, 0), now, false, || Ok(false))
                .unwrap(),
            Some(Action::Power(false))
        );
        assert_eq!(
            k.event(Mode::Volume, (1, 115, 1), now, false, || Ok(false))
                .unwrap(),
            Some(Action::Volume(115))
        );
        assert_eq!(k.repeat(now), None);
        assert_eq!(k.repeat(later), Some(Action::Volume(115)));
        k.event(Mode::Volume, (1, 115, 0), later, false, || Ok(false))
            .unwrap();
        assert_eq!(k.repeat(later + Duration::from_secs(1)), None);
    }
    #[test]
    fn jack_resync() {
        let mut k = Keys::default();
        let mut event = |e| {
            k.event(Mode::Jack, e, Instant::now(), false, || Ok(true))
                .unwrap()
        };
        assert_eq!(event((0, 3, 0)), None);
        assert_eq!(event((5, 2, 1)), None);
        assert_eq!(event((0, 0, 0)), Some(Action::Route(true)));
        assert_eq!(event((5, 2, 0)), Some(Action::Route(false)));
    }
}
