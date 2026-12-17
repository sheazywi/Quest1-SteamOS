//! `q1-ui menu`: the quick-menu backend. Serves a small authenticated HTTP API on localhost and
//! injects the QAM dashboard script into Steam's shared context.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    env, fs,
    net::TcpListener,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::SystemTime,
};

const ORIGIN: &str = "https://steamloopback.host";
const HERE: &str = "/usr/local/lib/q1qam";
/// Where the daemon looks for the dashboard executable and panel helper.
const DASHBOARD_BIN: &str = "/usr/local/bin/q1-dashboard";
const PANEL_LIB: &str = "/usr/local/lib/q1-panel";
/// Cached state of the dashboard launch debounce.
const DASHBOARD_DEBOUNCE: Duration = Duration::from_secs(2);
/// Maximum accepted JSON body size for POST requests.
const MAX_BODY_BYTES: usize = 1024;

#[derive(Default)]
struct Settings {
    opened: Option<Instant>,
    cache: Option<(PathBuf, SystemTime, Value)>,
}

impl Settings {
    /// Reads the Quest 1 driver settings from `steamvr.vrsettings` (cached by mtime), plus the
    /// hands mode file, as the panel's state JSON.
    fn state(&mut self) -> Value {
        let rel = ".local/share/Steam/config/steamvr.vrsettings";
        let mut settings = &Value::Null;
        for home in [env::var("HOME").unwrap_or_default(), "/home/steamos".into()] {
            let path = Path::new(&home).join(rel);
            let Ok(time) = fs::metadata(&path).and_then(|m| m.modified()) else {
                continue;
            };
            if !matches!(&self.cache, Some((p, t, _)) if *t == time && p == &path) {
                let value = fs::read(&path)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .unwrap_or_default();
                self.cache = Some((path, time, value["driver_quest1"].clone()));
            }
            settings = &self.cache.as_ref().unwrap().2;
            break;
        }
        let mode = fs::read_to_string("/tmp/quest1-hands-mode").unwrap_or_default();
        let mode = match mode.trim() {
            m @ ("hands" | "controllers") => m,
            _ => "off",
        };
        json!({"mode": mode,
         "handTracking": settings["handTracking"].as_bool().unwrap_or(false) || Path::new("/etc/quest1-hands").exists(),
         "handAutoSwitch": settings["handAutoSwitch"].as_bool().unwrap_or(true)})
    }
}

/// Writes `content` to `path` atomically (temp file in the same directory, mode 0600, then
/// rename); removes the temp file if writing or renaming fails.
fn atomic(path: &Path, content: &str) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = file
        .write_all(content.as_bytes())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

/// The hands toggle is only allowed when hand tracking is on and auto-switching is off.
fn allowed(mode: &str, state: &Value) -> bool {
    matches!(mode, "hands" | "controllers")
        && state["handTracking"] == true
        && state["handAutoSwitch"] == false
}

/// Writes a JSON HTTP response with CORS headers (`204` gets an empty body).
fn reply(s: &mut TcpStream, code: u16, data: Value) -> Result<()> {
    let body = if code == 204 {
        String::new()
    } else {
        data.to_string()
    };
    write!(s,"HTTP/1.1 {code} Response\r\nAccess-Control-Allow-Origin: {ORIGIN}\r\nAccess-Control-Allow-Headers: X-Q1QAM-Auth, Content-Type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len())?;
    Ok(())
}

/// Handles one HTTP request from the panel (auth, method/path routing, body validation).
fn handle(mut s: TcpStream, token: &str, cfg: &mut Settings) -> Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut buf = [0; 8192];
    let mut filled = 0;
    let start = Instant::now();
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut headers);
    let body_start = loop {
        if start.elapsed() > Duration::from_secs(2) {
            return Err("timeout".into());
        }
        let count = s.read(&mut buf[filled..])?;
        if count == 0 {
            return Err("short request".into());
        }
        filled += count;
        if buf[..filled].windows(4).any(|w| w == b"\r\n\r\n") {
            break req.parse(&buf[..filled])?.unwrap();
        }
    };
    let header = |name: &str| {
        req.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value)
    };
    if req.method == Some("OPTIONS") {
        return reply(&mut s, 204, Value::Null);
    }
    if header("X-Q1QAM-Auth") != Some(token.as_bytes())
        || header("Origin").is_some_and(|o| o != ORIGIN.as_bytes())
    {
        return reply(&mut s, 403, json!({"error":"auth"}));
    }
    let (code, data) = match (req.method, req.path) {
        (Some("POST"), Some("/dashboard")) => {
            if cfg
                .opened
                .is_some_and(|time| time.elapsed() < DASHBOARD_DEBOUNCE)
            {
                return reply(&mut s, 409, json!({"ok":false}));
            }
            let spawned = Path::new(PANEL_LIB).is_file()
                && std::process::Command::new(DASHBOARD_BIN)
                    .env("HOME", "/home/steamos")
                    .env_remove("RUNTIME_DIRECTORY")
                    .spawn()
                    .map(|mut child| {
                        std::thread::spawn(move || {
                            let _ = child.wait();
                        });
                    })
                    .is_ok();
            cfg.opened = Some(Instant::now());
            (if spawned { 200 } else { 503 }, json!({"ok": spawned}))
        }
        (Some("GET"), Some("/state")) => (200, cfg.state()),
        (Some("GET"), Some("/led")) => (200, led::state()),
        (Some("GET"), Some("/led/color")) => (200, led::color()),
        (Some("GET"), Some("/remote")) => (200, remote::state()),
        (Some("POST"), Some(path @ ("/hands" | "/led" | "/remote"))) => {
            let len = header("Content-Length")
                .and_then(|v| std::str::from_utf8(v).ok())
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            if len == 0 || len > MAX_BODY_BYTES || header("Transfer-Encoding").is_some() {
                return reply(&mut s, 400, json!({}));
            }
            let mut data = [0; MAX_BODY_BYTES];
            let filled = len.min(filled - body_start);
            data[..filled].copy_from_slice(&buf[body_start..body_start + filled]);
            s.read_exact(&mut data[filled..len])?;
            let Ok(body) = serde_json::from_slice::<Value>(&data[..len]) else {
                return reply(&mut s, 400, json!({}));
            };
            if path == "/led" {
                (200, json!({"ok":led::set(&body)}))
            } else if path == "/remote" {
                let ok = body["on"].as_bool().is_some_and(remote::set);
                let mut now = remote::state();
                now["ok"] = json!(ok);
                (200, now)
            } else {
                let mode = body["mode"].as_str().unwrap_or("");
                let ok = allowed(mode, &cfg.state())
                    && atomic(Path::new("/tmp/quest1-hands-request"), mode).is_ok();
                (if ok { 200 } else { 409 }, json!({"ok": ok}))
            }
        }
        _ => (404, json!({})),
    };
    reply(&mut s, code, data)
}

/// Injects `inject.js` into Steam's shared context, retrying on page reloads and periodically,
/// and generating the panel icon if needed.
fn inject(token: &str, port: u16, dir: &Path) -> Result<()> {
    let list = targets()?;
    let target = list
        .iter()
        .find(|v| {
            matches!(
                v["title"].as_str(),
                Some(
                    "SharedJSContext"
                        | "Steam Shared Context presented by Valve(TM)"
                        | "Steam"
                        | "SP"
                )
            ) && v["url"]
                .as_str()
                .is_some_and(|u| u.starts_with("https://steamloopback.host/"))
        })
        .ok_or("no target")?;
    let mut page = Page::new(target)?;
    page.call("Page.enable", json!({}))?;
    let check = format!("window.__q1qam&&window.__q1qam.rescan&&window.__q1qamConfig&&window.__q1qamConfig.token==='{token}'?(window.__q1qam.rescan(),1):0");
    let mut next_check = Instant::now();
    loop {
        if page.reload || Instant::now() >= next_check {
            if page.reload {
                sleep(Duration::from_secs(1))
            }
            page.reload = false;
            next_check = Instant::now() + Duration::from_secs(10);
            if page.evaluate(&check, true)? != 1 {
                let icon = env::var("Q1QAM_ICON")
                    .unwrap_or_else(|_| "/usr/local/share/q1qam/icon.png".into());
                let local_icon = dir.join("icon.png");
                if !Path::new(&icon).exists() && !local_icon.exists() {
                    let _ = std::process::Command::new("/usr/bin/timeout")
                        .args([
                            "60",
                            "python3",
                            &format!("{HERE}/mkicon.py"),
                            "/opt/steamvr",
                        ])
                        .arg(&local_icon)
                        .arg(format!("{HERE}/mkrendermodel.py"))
                        .output();
                }
                let image = fs::read(icon)
                    .or_else(|_| fs::read(local_icon))
                    .map(|b| format!("data:image/png;base64,{}", STANDARD.encode(b)))
                    .unwrap_or_default();
                let config = json!({"port":port,"token":token,"icon":image,"dashboard":Path::new("/usr/local/lib/q1-panel").is_file()});
                let script = fs::read_to_string(format!("{HERE}/inject.js"))?;
                let ok = page
                    .evaluate(&format!("window.__q1qamConfig={config};\n{script}"), true)?
                    .as_str()
                    .is_some_and(|s| s.starts_with("found QAM: yes"));
                eprintln!("Quest tab mounted={ok}");
                if !ok {
                    next_check += Duration::from_secs(50)
                }
            }
        }
        page.recv()?;
    }
}

/// Starts the HTTP server thread and loops injecting into Steam's shared context.
pub fn run() -> Result<()> {
    let port = env::var("Q1QAM_PORT")
        .unwrap_or_else(|_| "8765".into())
        .parse::<u16>()?;
    let dir =
        PathBuf::from(env::var_os("RUNTIME_DIRECTORY").unwrap_or_else(|| "/run/q1qam".into()));
    let mut bytes = [0; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let token: String = bytes.into_iter().map(|b| format!("{b:02x}")).collect();
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))?;
    fs::create_dir_all(&dir)?;
    atomic(&dir.join("token"), &token)?;
    let auth = token.clone();
    std::thread::spawn(move || {
        let mut cfg = Settings::default();
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let _ = handle(stream, &auth, &mut cfg);
                }
                Err(_) => sleep(Duration::from_millis(100)),
            }
        }
    });
    loop {
        let _ = inject(&token, port, &dir);
        sleep(WAIT)
    }
}

#[test]
fn mode_guard() {
    let mut state = json!({"handTracking":true,"handAutoSwitch":false});
    assert!(allowed("hands", &state));
    assert!(allowed("controllers", &state));
    assert!(!allowed("off", &state));
    state["handAutoSwitch"] = true.into();
    assert!(!allowed("hands", &state));
}
