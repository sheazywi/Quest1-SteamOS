//! `q1-ui`: the dashboard's helper CLI. Talks to Steam's remote-debugging port and shared JS
//! context to read and change Steam settings, install games, manage streaming and notifications.
mod detail;
mod fonts;
mod inbox;
mod installs;
mod led;
mod menu;
mod quality;
mod remote;
mod stream;

use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    net::TcpStream,
    thread::sleep,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Connect/poll timeout for Steam's debugging endpoint.
const WAIT: Duration = Duration::from_secs(5);
/// The patching script and its readiness check, extracted from device/q1-steamui-patch.py by build.rs.
const PATCH: &str = include_str!(concat!(env!("OUT_DIR"), "/PATCH"));
const CSS: &str = include_str!(concat!(env!("OUT_DIR"), "/HAS_PATCH"));
/// Steam's remote debugging port listens only on localhost.
const DEBUG_ADDRESS: ([u8; 4], u16) = ([127, 0, 0, 1], 8080);

/// Opens a TCP connection to Steam's remote debugging port with read/write timeouts.
fn connect() -> Result<TcpStream> {
    let socket = TcpStream::connect_timeout(&DEBUG_ADDRESS.into(), WAIT)?;
    socket.set_read_timeout(Some(WAIT))?;
    socket.set_write_timeout(Some(WAIT))?;
    Ok(socket)
}

/// Fetches the list of debuggable pages from `GET /json`.
fn targets() -> Result<Vec<Value>> {
    let mut socket = connect()?;
    socket.write_all(b"GET /json HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nConnection: close\r\n\r\n")?;
    read_targets(socket)
}

/// Parses an HTTP response from `input` and decodes its JSON body as the target list.
fn read_targets(mut input: impl Read) -> Result<Vec<Value>> {
    let mut buf = [0; 8192];
    let mut filled = 0;
    let (body_start, content_length) = loop {
        let count = input.read(&mut buf[filled..])?;
        if count == 0 {
            return Err("short response".into());
        }
        filled += count;
        let mut headers = [httparse::EMPTY_HEADER; 32];
        let mut response = httparse::Response::new(&mut headers);
        if let httparse::Status::Complete(header_end) = response.parse(&buf[..filled])? {
            if response.code != Some(200) {
                return Err("target discovery failed".into());
            }
            let length_header = response
                .headers
                .iter()
                .find(|h| h.name.eq_ignore_ascii_case("content-length"))
                .ok_or("missing length")?;
            break (
                header_end,
                std::str::from_utf8(length_header.value)?.parse::<usize>()?,
            );
        }
    };
    if content_length > 2 << 20 {
        return Err("target list too large".into());
    }
    let mut body = vec![0; content_length];
    let already_read = content_length.min(filled - body_start);
    body[..already_read].copy_from_slice(&buf[body_start..body_start + already_read]);
    input.read_exact(&mut body[already_read..])?;
    Ok(serde_json::from_slice(&body)?)
}

#[test]
fn keep_alive() {
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]next";
    assert!(read_targets(&response[..]).unwrap().is_empty());
    assert!(read_targets(&response[..response.len() - 5]).is_err());
}

/// One Chrome DevTools Protocol WebSocket page (Steam's CEF debug target).
struct Page {
    ws: WebSocket<TcpStream>,
    reload: bool,
    id: u64,
}

impl Page {
    /// Connects to the page's `webSocketDebuggerUrl` through Steam's debugging port.
    fn new(target: &Value) -> Result<Self> {
        let url = target["webSocketDebuggerUrl"]
            .as_str()
            .ok_or("missing endpoint")?;
        let endpoint_path = url.split_once("/devtools/").ok_or("invalid endpoint")?.1;
        let config = tungstenite::protocol::WebSocketConfig::default()
            .read_buffer_size(8192)
            .write_buffer_size(0)
            .max_message_size(Some(2 << 20))
            .max_frame_size(Some(2 << 20));
        let (ws, _) = tungstenite::client::client_with_config(
            format!("ws://127.0.0.1:8080/devtools/{endpoint_path}"),
            connect()?,
            Some(config),
        )?;
        Ok(Self {
            ws,
            reload: false,
            id: 0,
        })
    }

    /// Reads one message; ignores non-text frames and reports timeouts as `None`. Marks `reload`
    /// when the page navigated or its DOM was replaced.
    fn recv(&mut self) -> Result<Option<Value>> {
        match self.ws.read() {
            Ok(Message::Text(data)) => {
                let val: Value = serde_json::from_str(&data)?;
                if matches!(
                    val["method"].as_str(),
                    Some("Page.domContentEventFired" | "Page.frameNavigated")
                ) {
                    self.reload = true;
                }
                Ok(Some(val))
            }
            Ok(Message::Close(_)) => Err("closed".into()),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Sends a CDP request and waits for its response, returning the result's `value`.
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.id += 1;
        self.ws.send(Message::text(
            json!({"id":self.id,"method":method,"params":params}).to_string(),
        ))?;
        let deadline = Instant::now() + WAIT;
        while Instant::now() < deadline {
            if let Some(msg) = self.recv()? {
                if msg["id"] == self.id {
                    if msg.get("error").is_some() || msg["result"].get("exceptionDetails").is_some()
                    {
                        return Err("evaluation failed".into());
                    }
                    return Ok(msg["result"]["result"]["value"].clone());
                }
            }
        }
        Err("timeout".into())
    }

    /// Evaluates a JavaScript expression in the page. `await_promise` also enables awaiting and
    /// treats it as a user gesture (needed by menu/injection code).
    fn evaluate(&mut self, expr: &str, await_promise: bool) -> Result<Value> {
        self.call(
            "Runtime.evaluate",
            json!({"expression":expr,"returnByValue":true,"awaitPromise":await_promise,"userGesture":await_promise}),
        )
    }
}

#[test]
#[ignore]
fn live_pages() {
    let pages = targets().expect("target list");
    for title in ["SharedJSContext", "SteamVR"] {
        let target = pages.iter().find(|p| p["title"] == title).expect("page");
        let mut page = Page::new(target).unwrap_or_else(|e| panic!("connect {title}: {e}"));
        assert_eq!(page.evaluate("1+1", false).unwrap(), 2);
    }
}

/// Steam's pages give back what they can rebuild (garbage, raster and GPU caches): sent when Steam's dashboard is
/// closed. 2026-12-14, measured on the headset: ~100 MB of GPU memory and ~40 MB of RAM, and it draws the same after.
fn trim() -> Result<()> {
    for target in targets()? {
        let Ok(mut page) = Page::new(&target) else {
            continue;
        };
        let _ = page.call("HeapProfiler.collectGarbage", json!({}));
        let _ = page.call(
            "Memory.simulatePressureNotification",
            json!({"level": "critical"}),
        );
    }
    Ok(())
}

/// Applies the dashboard patch to the shared JS context and its CSS to the SteamVR page.
fn patch() -> Result<()> {
    let pages = targets()?;
    let find = |title: &str| {
        pages
            .iter()
            .find(|p| p["title"] == title && p["webSocketDebuggerUrl"].is_string())
    };
    let mut shared = Page::new(find("SharedJSContext").ok_or("waiting")?)?;
    let state = shared.evaluate(PATCH, false)?;
    if let Some(vr) = find("SteamVR") {
        Page::new(vr)?.evaluate(CSS, false)?;
    }
    if state.as_str().is_none_or(|s| s.contains("wait")) {
        return Err("loading".into());
    }
    Ok(())
}

/// Dispatches the CLI verb in `argv[1]`. Any error is printed by `main`'s `Result` return.
fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("patch") => {
            let mut ready = None;
            loop {
                let now = patch().is_ok();
                if ready != Some(now) {
                    eprintln!("Steam UI ready={now}");
                    ready = Some(now)
                }
                sleep(if now { WAIT } else { Duration::from_secs(1) });
            }
        }
        Some("menu") => menu::run(),
        Some("fonts") => fonts::run(),
        Some("trim") => trim(),
        Some("catalog") => stream::catalog(),
        Some("friends" | "downloads" | "profile" | "settings" | "system-info") => {
            let page = std::env::args().nth(1).unwrap();
            stream::page(&page)
        }
        Some("set") => {
            let key = std::env::args().nth(2).ok_or("missing setting")?;
            let value = std::env::args().nth(3).ok_or("missing value")?;
            let kind = std::env::args().nth(4).unwrap_or_default();
            stream::set(&key, &value, &kind)
        }
        Some(what @ ("game" | "store")) => {
            let id = std::env::args().nth(2).ok_or("missing game")?.parse()?;
            detail::run(what, id)
        }
        Some("notifications") => inbox::run(std::env::args().nth(2).as_deref()),
        Some(what @ ("install-check" | "install" | "uninstall")) => {
            let id = std::env::args().nth(2).ok_or("missing game")?.parse()?;
            let done = match what {
                "install" => installs::install(id),
                "uninstall" => installs::uninstall(id),
                _ => installs::check(id),
            };
            if let Err(code) = done {
                std::process::exit(100 + i32::from(code));
            }
            Ok(())
        }
        Some("download") => {
            let id = std::env::args().nth(3).map_or(Ok(0), |v| v.parse())?;
            let what = std::env::args().nth(2).unwrap_or_default();
            installs::download(&what, id)
        }
        // stream <game> [vr]: on failure the exit code is 100 + Steam's reason
        Some("stream") => {
            let id = std::env::args().nth(2).ok_or("missing game")?.parse()?;
            let vr = std::env::args().nth(3).as_deref() == Some("vr");
            if let Err(code) = stream::start(id, vr) {
                eprintln!("the game did not start on the PC (reason {code})");
                std::process::exit(100 + i32::from(code));
            }
            Ok(())
        }
        Some("quality") => quality::run(std::env::args().nth(2), std::env::args().nth(3)),
        Some("desktop") => stream::desktop(),
        Some("stop-stream") => stream::stop(),
        Some("vr-stream") => stream::vr_start(),
        Some("stop-vr-stream") => stream::vr_stop(),
        _ => Err("expected patch, menu, fonts, catalog, friends, profile, settings, system-info, set, game, store, downloads, download, install-check, install, uninstall, notifications, stream, quality, desktop, stop-stream, vr-stream, stop-vr-stream or trim".into()),
    }
}
