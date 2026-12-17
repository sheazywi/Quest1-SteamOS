//! Only export the painted Orbit layer. A compositor capture could include the room.
//! No reader thread or frame allocation while the PC viewer is disconnected.
//!
//! Protocol: one byte tag per message, then for tag 2 the raw half-resolution RGB frame.
//! Tag 0 means "not visible", tag 1 means "visible, unchanged", tag 2 means "visible, new frame".
use super::{GUTTER, H, TEX_W, W};
use std::{
    io::Write,
    os::unix::net::UnixListener,
    sync::mpsc::{self, SyncSender, TrySendError},
    time::{Duration, Instant},
};

/// How often the mirror checks for a viewer and sends a frame.
const TICK_INTERVAL: Duration = Duration::from_millis(250);
/// The viewer socket Steam's overlay connects to.
const SOCKET_PATH: &str = "/run/user/1000/orbit-view.sock";
/// A viewer that stops reading for this long is dropped.
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
/// Protocol tags.
const TAG_HIDDEN: u8 = 0;
const TAG_UNCHANGED: u8 = 1;
const TAG_FRAME: u8 = 2;

/// A non-blocking Unix socket server that mirrors new panel frames to one PC viewer.
pub struct Mirror {
    listener: UnixListener,
    /// Sender to the per-viewer writer thread; `None` while disconnected.
    client: Option<SyncSender<Vec<u8>>>,
    /// Earliest time of the next accept/send attempt.
    next: Instant,
    /// Whether the page changed since the last frame sent.
    changed: bool,
}

/// Downscales the painted page by half on both axes (skipping the left gutter) into a
/// buffer of `W * H * 4` bytes: one 4-byte pixel per 2x2 block of the source.
fn sample(page: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((W * H) as usize);
    for row in page.chunks_exact(TEX_W as usize * 4).step_by(2) {
        for pair in row[GUTTER as usize * 4..].chunks_exact(8) {
            out.extend_from_slice(&pair[..4]);
        }
    }
    out
}

impl Mirror {
    /// Binds the viewer socket, replacing any stale socket file.
    pub fn open() -> Option<Self> {
        let _ = std::fs::remove_file(SOCKET_PATH);
        let listener = UnixListener::bind(SOCKET_PATH).ok()?;
        listener.set_nonblocking(true).ok()?;
        Some(Self {
            listener,
            client: None,
            next: Instant::now(),
            changed: true,
        })
    }

    /// Called every frame: accepts a new viewer if needed and sends at most one message per
    /// `TICK_INTERVAL`. `visible` tells whether the overlay is in view, `painted` whether the
    /// page was repainted since the last call.
    pub fn tick(&mut self, now: Instant, page: &[u8], visible: bool, painted: bool) {
        self.changed |= painted;
        if now < self.next {
            return;
        }
        self.next = now + TICK_INTERVAL;
        if self.client.is_none() {
            let Ok((mut stream, _)) = self.listener.accept() else {
                return;
            };
            let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(0);
            if std::thread::Builder::new()
                .name("Orbit mirror".into())
                .spawn(move || {
                    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
                    while let Ok(frame) = rx.recv() {
                        let tag = if frame.is_empty() {
                            TAG_HIDDEN
                        } else if frame.len() == 1 {
                            TAG_UNCHANGED
                        } else {
                            TAG_FRAME
                        };
                        if stream.write_all(&[tag]).is_err()
                            || (tag == TAG_FRAME && stream.write_all(&frame).is_err())
                        {
                            break;
                        }
                    }
                })
                .is_ok()
            {
                self.client = Some(tx);
                self.changed = true;
            }
            return;
        }
        let frame = if !visible {
            Vec::new()
        } else if !self.changed {
            vec![TAG_UNCHANGED]
        } else {
            sample(page)
        };
        match self.client.as_ref().unwrap().try_send(frame) {
            Ok(()) => self.changed = !visible,
            Err(TrySendError::Disconnected(_)) => self.client = None,
            Err(TrySendError::Full(_)) => {}
        }
    }
}

#[test]
fn crop_excludes_the_gutter() {
    let mut page = vec![0; super::memory::BYTES];
    page[..GUTTER as usize * 4].fill(255);
    page[GUTTER as usize * 4] = 42;
    let out = sample(&page);
    assert_eq!(out.len(), 512 * 304 * 4);
    assert_eq!(out[0], 42);
    assert!(!out.contains(&255));
}
