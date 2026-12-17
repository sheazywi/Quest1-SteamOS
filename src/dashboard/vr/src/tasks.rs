//! What a button starts that takes a while: it runs on a thread of its own, one at a time, and says how it went.
use crate::{
    device::{self, Action},
    refusal,
};
use std::{
    env, fmt,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

/// A Wi-Fi password. It only ever goes to NetworkManager, through a pipe: never in a command line or a log.
#[derive(Clone, PartialEq, Default)]
pub struct Secret(pub String);
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("…")
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Task {
    Act(Action),
    /// a network known to the headset (its id), or an open one
    Wifi {
        ssid: String,
        saved: String,
    },
    Join {
        ssid: String,
        secret: Secret,
        sae: bool,
    },
    ForgetWifi(String),
    Blue {
        mac: String,
        known: bool,
        on: bool,
    },
    ForgetBlue(String),
    /// the size of a game, to ask before it is installed
    Check(u32, String),
    Install(u32),
    Uninstall(u32),
    /// pause, resume, now, remove
    Transfer(&'static str, u32),
    ReadAll,
    Revoke(String),
    /// one of Steam's own settings: its key, its new value, its kind (b, i, f, s)
    Setting {
        key: String,
        value: String,
        kind: &'static str,
    },
}
/// A question over the page; the task is done on "yes".
#[derive(Clone, PartialEq, Debug)]
pub struct Ask {
    pub title: String,
    pub text: String,
    pub yes: &'static str,
    pub danger: bool,
    pub task: Task,
}
#[derive(Default)]
pub struct Outcome {
    pub said: &'static str,
    /// the page's list has changed
    pub refresh: bool,
    /// the library has changed
    pub library: bool,
    pub ask: Option<Ask>,
}

pub fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 10. {
        format!("{gb:.0} GB")
    } else if gb >= 0.95 {
        format!("{gb:.1} GB")
    } else {
        format!("{:.0} MB", (bytes as f64 / 1e6).max(1.))
    }
}
/// Passwords of WPA networks: 8 to 63 characters, or 64 hexadecimal ones.
pub fn fits(secret: &str) -> bool {
    secret.bytes().all(|b| (32..127).contains(&b))
        && ((8..=63).contains(&secret.len())
            || (secret.len() == 64 && secret.bytes().all(|b| b.is_ascii_hexdigit())))
}
fn mac(text: &str) -> bool {
    text.len() == 17
        && text.bytes().enumerate().all(|(i, b)| {
            if i % 3 == 2 {
                b == b':'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn uuid(text: &str) -> bool {
    text.len() == 36 && text.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())
}
/// Nothing is run anywhere but on the headset.
fn here() -> bool {
    cfg!(target_os = "linux")
        && Path::new("/run/q1track").is_dir()
        && env::var("USER").as_deref() == Ok("steamos")
}
fn command(seconds: &str, args: &[&str]) -> Command {
    let mut c = Command::new("timeout");
    c.env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .env("LC_ALL", "C");
    c.args(["-k", "1", seconds]).args(args);
    c
}
fn run(seconds: &str, args: &[&str]) -> bool {
    command(seconds, args)
        .output()
        .is_ok_and(|o| o.status.success())
}
/// q1-ui's exit code over 100, 0 when there is none.
fn q1_ui(seconds: &str, args: &[&str]) -> Result<String, u8> {
    let out = command(seconds, &["/usr/local/bin/q1-ui"])
        .args(args)
        .output()
        .map_err(|_| 0)?;
    match out.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        Some(code @ 101..=199) => Err((code - 100) as u8),
        _ => Err(0),
    }
}

fn wifi_up(id: &str) -> bool {
    run(
        "34",
        &["nmcli", "--wait", "30", "connection", "up", "uuid", id],
    )
}
fn join(ssid: &str, secret: &str, sae: bool) -> &'static str {
    if ssid.is_empty() || ssid.chars().any(char::is_control) || !fits(secret) {
        return "That password is not a Wi-Fi password";
    }
    let key = if sae { "sae" } else { "wpa-psk" };
    let add = [
        "nmcli",
        "connection",
        "add",
        "type",
        "wifi",
        "autoconnect",
        "no",
        "con-name",
        ssid,
        "ssid",
        ssid,
        "wifi-sec.key-mgmt",
        key,
    ];
    // "Connection 'name' (id) successfully added."
    let text = command("8", &add)
        .output()
        .ok()
        .filter(|o| o.status.success());
    let text = text
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let Some(id) = text
        .rsplit_once(") ")
        .and_then(|v| v.0.rsplit_once('('))
        .map(|v| v.1)
        .filter(|v| uuid(v))
    else {
        return "This network could not be added";
    };
    // nmcli's editor takes its commands from a pipe: the password is in no command line
    let kept = command("8", &["nmcli", "connection", "edit", "uuid", id])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok_and(|mut child| {
            let text =
                format!("set 802-11-wireless-security.psk {secret}\nsave persistent\nquit\n");
            let sent = child
                .stdin
                .take()
                .is_some_and(|mut pipe| pipe.write_all(text.as_bytes()).is_ok());
            child.wait().is_ok_and(|s| s.success()) && sent
        });
    if kept && wifi_up(id) {
        run(
            "8",
            &[
                "nmcli",
                "connection",
                "modify",
                "uuid",
                id,
                "connection.autoconnect",
                "yes",
            ],
        );
        return "Connected";
    }
    // a wrong password must not stay as a known network
    run("8", &["nmcli", "connection", "delete", "uuid", id]);
    "Not connected: check the password"
}
fn pair(address: &str) -> bool {
    // BlueZ forgets a device found by a search 30 s after it: look again while pairing
    let search = command("16", &["bluetoothctl", "--timeout", "14", "scan", "on"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    std::thread::sleep(std::time::Duration::from_secs(3));
    let paired = run(
        "22",
        &[
            "bluetoothctl",
            "--agent",
            "NoInputNoOutput",
            "pair",
            address,
        ],
    ) && run("5", &["bluetoothctl", "trust", address]);
    if let Ok(mut search) = search {
        let _ = search.wait();
    }
    paired && run("12", &["bluetoothctl", "connect", address])
}
/// Why a game was not installed (installs.rs in q1-ui).
fn install_refusal(code: u8) -> &'static str {
    match code {
        60 => "Not enough room on the headset",
        61 => "Accept this game's licence in Steam on your PC first",
        _ => "Steam did not start this",
    }
}

impl Task {
    /// What to show while it runs.
    pub fn saying(&self) -> &'static str {
        match self {
            Task::Act(_) => "",
            Task::Wifi { .. } | Task::Join { .. } => "Connecting to Wi-Fi…",
            Task::ForgetWifi(_) | Task::ForgetBlue(_) => "Forgetting it…",
            Task::Blue { known: false, .. } => "Pairing…",
            Task::Blue { on: true, .. } => "Connecting…",
            Task::Blue { .. } => "Disconnecting…",
            Task::Check(..) => "Asking Steam for its size…",
            Task::Install(_) => "Starting the download…",
            Task::Uninstall(_) => "Uninstalling…",
            Task::Transfer(..) | Task::ReadAll | Task::Setting { .. } => "",
            Task::Revoke(_) => "Removing key…",
        }
    }
    pub fn run(self) -> Outcome {
        const NO: &str = "That did not work";
        let list = |ok: bool, said| Outcome {
            said: if ok { said } else { NO },
            refresh: true,
            ..Default::default()
        };
        if !here() {
            return list(false, "");
        }
        match self {
            Task::Act(action) => {
                let streaming = matches!(
                    action,
                    Action::Stream(_) | Action::StreamVr(_) | Action::Desktop
                );
                let said = match device::attempt(action) {
                    Ok(()) if streaming => "Your PC's picture is on its way…",
                    Err(code) if streaming => refusal(code),
                    Ok(()) => "",
                    Err(_) => NO,
                };
                Outcome {
                    said,
                    ..Default::default()
                }
            }
            Task::Wifi { ssid, saved } => {
                let ok = if uuid(&saved) {
                    wifi_up(&saved)
                } else {
                    !ssid.is_empty()
                        && run(
                            "34",
                            &["nmcli", "--wait", "30", "device", "wifi", "connect", &ssid],
                        )
                };
                list(ok, "Connected")
            }
            Task::Join { ssid, secret, sae } => list(true, join(&ssid, &secret.0, sae)),
            Task::ForgetWifi(id) => list(
                uuid(&id) && run("8", &["nmcli", "connection", "delete", "uuid", &id]),
                "Forgotten",
            ),
            Task::Blue { mac: address, .. } if !mac(&address) => list(false, ""),
            Task::Blue {
                mac: address,
                known: false,
                ..
            } => list(pair(&address), "Connected"),
            Task::Blue {
                mac: address, on, ..
            } => list(
                run(
                    "12",
                    &[
                        "bluetoothctl",
                        if on { "connect" } else { "disconnect" },
                        &address,
                    ],
                ),
                "",
            ),
            Task::ForgetBlue(address) => list(
                mac(&address) && run("8", &["bluetoothctl", "remove", &address]),
                "Forgotten",
            ),
            Task::Check(id, title) => match q1_ui("30", &["install-check", &id.to_string()]) {
                Ok(text) => {
                    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                    let (need, free) = (
                        v["need"].as_u64().unwrap_or(0),
                        v["free"].as_u64().unwrap_or(0),
                    );
                    if need > free {
                        return Outcome {
                            said: install_refusal(60),
                            ..Default::default()
                        };
                    }
                    let text = format!(
                        "It needs {} of the {} free on the headset. Many PC games do not run on the headset itself yet.",
                        size(need),
                        size(free)
                    );
                    let title = format!("Install {title}?");
                    let ask = Ask {
                        title,
                        text,
                        yes: "Install",
                        danger: false,
                        task: Task::Install(id),
                    };
                    Outcome {
                        ask: Some(ask),
                        ..Default::default()
                    }
                }
                Err(code) => Outcome {
                    said: install_refusal(code),
                    ..Default::default()
                },
            },
            Task::Install(id) => {
                let said = match q1_ui("45", &["install", &id.to_string()]) {
                    Ok(_) => "On its way: see Downloads",
                    Err(code) => install_refusal(code),
                };
                Outcome {
                    said,
                    refresh: true,
                    library: true,
                    ask: None,
                }
            }
            Task::Uninstall(id) => {
                let ok = q1_ui("35", &["uninstall", &id.to_string()]).is_ok();
                Outcome {
                    library: true,
                    ..list(ok, "Uninstalled")
                }
            }
            Task::Transfer(what, id) => {
                list(q1_ui("8", &["download", what, &id.to_string()]).is_ok(), "")
            }
            Task::ReadAll => list(q1_ui("8", &["notifications", "read"]).is_ok(), ""),
            Task::Revoke(key) => list(
                run(
                    "5",
                    &[
                        "sudo",
                        "-n",
                        "/usr/local/sbin/orbit-devices",
                        "revoke",
                        &key,
                    ],
                ),
                "Key revoked",
            ),
            Task::Setting { key, value, kind } => {
                let ok = q1_ui("8", &["set", &key, &value, kind]).is_ok();
                Outcome {
                    said: match (key.as_str(), ok) {
                        ("_check_updates", true) => "Update check requested",
                        ("_check_updates", false) => "Steam could not check for updates",
                        ("_language", true) => "Steam language selected",
                        (_, true) => "",
                        (_, false) => "That setting could not be changed",
                    },
                    refresh: true,
                    ..Default::default()
                }
            }
        }
    }
}

#[test]
fn only_what_fits_is_run() {
    assert!(fits("password") && fits(&"a1".repeat(32)) && fits(&"x".repeat(63)));
    assert!(!fits("short") && !fits(&"x".repeat(64)) && !fits("passw\nord") && !fits("pässwörd"));
    assert!(mac("AA:bb:0C:11:22:33") && !mac("AA:bb:0C:11:22") && !mac("AA-bb-0C-11-22-33"));
    assert!(uuid("123e4567-e89b-12d3-a456-426614174000") && !uuid("--help"));
    let sizes = (size(231_442_963), size(1_540_000_000), size(91_291_897_856));
    assert_eq!(sizes, ("231 MB".into(), "1.5 GB".into(), "91 GB".into()));
    let task = Task::Join {
        ssid: "A".into(),
        secret: Secret("letmein123".into()),
        sae: false,
    };
    assert!(!format!("{task:?}").contains("letmein"));
    // and never on the machine that runs the tests
    assert_eq!(task.run().said, "That did not work");
}
