//! SteamVR's dashboard interface sounds, played from the installed client at run time.
//!
//! No sound file is kept in this repository: the WAVs are read from SteamVR's own folder, like the icons/fonts.
//! Playback is best effort, off the UI thread, through the user's audio server (PipeWire's PulseAudio interface
//! first, then PipeWire's own player, then ALSA). Steam's `enable_ui_sounds` client setting gates every sound,
//! and is on when the setting is absent.
use crate::options::Store;
use crate::ui::Row;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// SteamVR's `SoundEffect` values that have a source in its dashboard bundle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    ControlBarButtonClick,
    ButtonClick,
    GrabRelease,
    VolumePreview,
    PagedSettingsNavigation,
}

impl Sound {
    /// The WAV in `resources/webinterface/dashboard/sounds`, as SteamVR's `SoundEffects.Sources` names it.
    pub fn file(self) -> &'static str {
        match self {
            Sound::ControlBarButtonClick | Sound::ButtonClick | Sound::GrabRelease => {
                "deck_ui_misc_10.wav"
            }
            Sound::VolumePreview => "volume_change.wav",
            Sound::PagedSettingsNavigation => "deck_ui_navigation.wav",
        }
    }
}

/// The sound of a slider whose interaction just ended.
pub fn slider_sound(store: Store) -> Sound {
    if matches!(store, Store::Level(_)) {
        Sound::VolumePreview
    } else {
        Sound::GrabRelease
    }
}

/// The sound of one of Steam's own settings sliders: the voice volume/gain ones preview at the same volume.
pub fn slider_key_sound(key: &str) -> Sound {
    match key {
        "voice_input_gain"
        | "voice_output_gain"
        | "voice_mic_input_gain"
        | "voice_speaker_output_gain" => Sound::VolumePreview,
        _ => Sound::GrabRelease,
    }
}

/// Steam's `enable_ui_sounds` from the `q1-ui settings` rows. `None` when the row is not there (enabled).
pub fn enabled(rows: &[Row]) -> Option<bool> {
    rows.iter()
        .find(|r| r.key == "enable_ui_sounds")
        .map(|r| setting_value(&r.detail))
}

/// A Steam boolean setting as the headset shows it.
pub fn setting_value(detail: &str) -> bool {
    !matches!(detail.trim(), "0" | "false")
}

/// The sound file under the first of `roots` that has it.
fn resolve_in(roots: &[PathBuf], file: &str) -> Option<PathBuf> {
    roots
        .iter()
        .map(|root| {
            root.join("resources/webinterface/dashboard/sounds")
                .join(file)
        })
        .find(|path| path.is_file())
}

/// The installed SteamVR's sound file: `/opt/steamvr` first, then the Steam library's SteamVR.
fn resolve(file: &str) -> Option<PathBuf> {
    let steam = crate::library::root();
    resolve_in(
        &[
            PathBuf::from("/opt/steamvr"),
            steam.join("steamapps/common/SteamVR"),
        ],
        file,
    )
}

/// The user's runtime directory, including when the service did not export `XDG_RUNTIME_DIR`.
fn runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let default = PathBuf::from("/run/user/1000");
            default.is_dir().then_some(default)
        })
}

/// True when a PulseAudio or PipeWire socket is listening in `dir`.
fn server_present(dir: &Path) -> bool {
    dir.join("pulse/native").exists() || dir.join("pipewire-0").exists()
}

/// Plays `sound` without blocking the caller: resolution and the player run on a short-lived thread.
pub fn play(sound: Sound) {
    let Some(file) = resolve(sound.file()) else {
        return;
    };
    let Some(runtime) = runtime_dir() else {
        return;
    };
    if !server_present(&runtime) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("q1-sound".into())
        .stack_size(128 * 1024)
        .spawn(move || play_blocking(&file, &runtime));
}

/// Plays one file, trying the installed players in order; every failure is silent.
fn play_blocking(file: &Path, runtime: &Path) {
    let players: [(&str, &[&str]); 3] = [
        ("/usr/bin/paplay", &[]),
        ("/usr/bin/pw-play", &[]),
        ("/usr/bin/aplay", &["-q"]),
    ];
    for (player, args) in players {
        if !Path::new(player).is_file() {
            continue;
        }
        let mut command = Command::new("/usr/bin/timeout");
        command
            .env_remove("LD_PRELOAD")
            .env_remove("LD_LIBRARY_PATH")
            .env("LC_ALL", "C")
            .env("XDG_RUNTIME_DIR", runtime)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .args(["-k", "1", "5", player])
            .args(args)
            .arg(file);
        if command.status().is_ok_and(|s| s.success()) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, detail: &str) -> Row {
        Row {
            key: key.into(),
            detail: detail.into(),
            ..Default::default()
        }
    }

    #[test]
    fn sources_match_steamvrs_dashboard_sounds() {
        assert_eq!(Sound::ControlBarButtonClick.file(), "deck_ui_misc_10.wav");
        assert_eq!(Sound::ButtonClick.file(), "deck_ui_misc_10.wav");
        assert_eq!(Sound::GrabRelease.file(), "deck_ui_misc_10.wav");
        assert_eq!(Sound::VolumePreview.file(), "volume_change.wav");
        assert_eq!(
            Sound::PagedSettingsNavigation.file(),
            "deck_ui_navigation.wav"
        );
        assert_eq!(slider_sound(Store::Level("sink")), Sound::VolumePreview);
        assert_eq!(
            slider_sound(Store::Vr("steamvr", "key", crate::options::Type::Float)),
            Sound::GrabRelease
        );
        assert_eq!(slider_key_sound("voice_input_gain"), Sound::VolumePreview);
        assert_eq!(
            slider_key_sound("accessibility_minimum_font_size"),
            Sound::GrabRelease
        );
    }

    #[test]
    fn steam_sound_setting_defaults_on_and_only_zero_turns_it_off() {
        assert_eq!(enabled(&[]), None);
        assert_eq!(enabled(&[row("other", "0")]), None);
        assert_eq!(enabled(&[row("enable_ui_sounds", "0")]), Some(false));
        assert_eq!(enabled(&[row("enable_ui_sounds", "1")]), Some(true));
        assert_eq!(enabled(&[row("enable_ui_sounds", "true")]), Some(true));
    }

    #[test]
    fn installed_sounds_are_searched_in_order() {
        let base = std::env::temp_dir().join(format!("q1-sound-test-{}", std::process::id()));
        let first = base.join("first");
        let second = base.join("second");
        let directory = second.join("resources/webinterface/dashboard/sounds");
        let _ = std::fs::remove_dir_all(&base);
        assert!(std::fs::create_dir_all(&directory).is_ok());
        assert!(std::fs::write(directory.join("volume_change.wav"), b"RIFF").is_ok());
        let roots = [first.clone(), second.clone()];
        assert_eq!(
            resolve_in(&roots, "volume_change.wav"),
            Some(directory.join("volume_change.wav"))
        );
        assert_eq!(resolve_in(&roots, "deck_ui_misc_10.wav"), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}
