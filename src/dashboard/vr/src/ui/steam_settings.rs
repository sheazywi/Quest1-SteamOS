//! Steam's own settings pages: their sections and rows, in Steam's words (read from its web dashboard, 2026-12-14),
//! read from Steam's client with q1-ui settings and written with q1-ui set.
use super::*;
use settings::{TOP, WIDE, X};

/// A kind of value written to Steam, as q1-ui set names it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Bool,
    Int,
    Float,
    Str,
}
impl Kind {
    pub(crate) fn code(self) -> u8 {
        match self {
            Kind::Bool => 0,
            Kind::Int => 1,
            Kind::Float => 2,
            Kind::Str => 3,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Bool => "b",
            Kind::Int => "i",
            Kind::Float => "f",
            Kind::Str => "s",
        }
    }
    pub(crate) fn of(code: u8) -> Kind {
        match code {
            0 => Kind::Bool,
            1 => Kind::Int,
            2 => Kind::Float,
            _ => Kind::Str,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Item {
    /// A section's heading.
    Head(&'static str),
    /// A line of small text under a heading.
    Note(&'static str),
    /// A heading with the names of its two columns of switches at the right.
    Cols(&'static str),
    /// A card with an info mark and a line of text.
    Hint(&'static str),
    /// A button across the page, with no card.
    Full(&'static str),
    /// A name with its value as plain text at the right.
    Info(&'static str, &'static str),
    /// Name, what it does, key.
    Switch(&'static str, &'static str, &'static str),
    /// A number kept as its value: on when not 0; switching it on writes `on`.
    IntSwitch(&'static str, &'static str, &'static str, &'static str),
    /// A row with two switches: show a toast, play a sound; their keys.
    Two(&'static str, &'static str, &'static str),
    /// Name, what it does, key, kind. Choices come from `options`.
    Menu(&'static str, &'static str, &'static str, Kind),
    /// A card with a name, a note under it and a bar of choices, of which one is chosen.
    Bar(&'static str, &'static str, &'static str, Kind),
    /// One of a group of which one is chosen: name, what, key, its value, kind.
    Radio(&'static str, &'static str, &'static str, &'static str, Kind),
    /// Name, what, key, least, most, step, and what to multiply the reading by for its number.
    Slider(&'static str, &'static str, &'static str, f32, f32, f32, f32),
    /// A card with a slider across it: name, ends, key, least, most, step.
    Wide(&'static str, &'static str, &'static str, f32, f32, f32),
    /// A line of text the user types: name, key, kind, digits only.
    Field(&'static str, &'static str, Kind, bool),
    /// A name and a button that picks from a list (a key holding JSON of `{label, data}`):
    /// name, button word, key of the chosen id, key of the list. An empty list key: shows the key's text.
    Pick(&'static str, &'static str, &'static str, &'static str),
    /// A switch whose card shows an example: Steam's "Nickname" chip: name, key.
    Sample(&'static str, &'static str),
    /// Name, what, the button's word, what it does: a setting's key (with its kind code), or empty when nothing.
    Button(&'static str, &'static str, &'static str, &'static str, u8),
}
use Item::{
    Bar, Button, Cols, Field, Full, Head, Hint, Info, IntSwitch, Menu, Note, Pick, Radio, Sample,
    Slider, Switch, Two, Wide,
};

/// The notification kinds whose menu says where they arrive; Steam's default is the email.
const EMAILED: &[&str] = &[
    "A seasonal promotion is beginning",
    "A developer on Steam sends a review copy of a game or application to a Steam Curator group that I'm a part of",
    "I receive Steam Community Awards",
    "My annual Steam Replay is now available",
    "A discount is applied to an item on my wishlist",
    "An item on my wishlist has released (including full release or Early Access), or has transitioned from Early Access to full release",
    "A demo for an item on my wishlist has released",
    "A publisher or developer I followed has released (including full release or Early Access), or has transitioned from Early Access to full release",
    "A publisher or developer I followed has released a demo",
    "Game-specific event notifications",
    "A season pass I own ships new content",
    "A game I follow has shipped new content from their roadmap",
];
const NO: u8 = 255;

const B: Kind = Kind::Bool;
const I: Kind = Kind::Int;
const F: Kind = Kind::Float;
const S: Kind = Kind::Str;

/// The choices of a setting whose options do not depend on Steam's data.
fn fixed_options(key: &str) -> Option<&'static [(&'static str, &'static str)]> {
    Some(match key {
        "voice_transmission_type" => &[
            ("Open Microphone", "0"),
            ("Push-to-Talk", "1"),
            ("Push-to-Mute", "2"),
        ],
        "voice_noise_gate" => &[("Off", "0"), ("Medium (Recommended)", "2"), ("High", "3")],
        "_toasts" => &[
            ("Anytime", "00"),
            ("When I'm not in-game", "01"),
            ("Never", "11"),
        ],
        "nChatFontSize" => &[("Small", "1"), ("Default", "2"), ("Large", "3")],
        "nChatFlashMode" => &[
            ("Always", "0"),
            ("Only when minimized", "1"),
            ("Never", "2"),
        ],
        "eTextFilterSetting" => &[
            (
                "Filter strong profanity and slurs with \"♥♥♥\" or \"***\"",
                "1",
            ),
            ("Allow strong profanity, but filter slurs", "2"),
            ("Do not filter strong profanity or slurs", "3"),
        ],
        "default_app_update_behavior" => &[
            ("Let Steam decide when to update", "3"),
            ("Only update at game launch", "1"),
        ],
        "download_peer_content" => &[
            ("Don't allow any local transfers", "0"),
            ("Only me", "1"),
            ("Steam Friends", "2"),
            ("Anyone", "3"),
        ],
        "library_display_size" => &[
            ("Automatic", "0"),
            ("Small", "1"),
            ("Medium", "2"),
            ("Large", "3"),
        ],
        "overlay_fps_counter_corner" => &[
            ("Off", "0"),
            ("Top-left", "1"),
            ("Top-center", "5"),
            ("Top-right", "2"),
            ("Bottom-right", "3"),
            ("Bottom-center", "6"),
            ("Bottom-left", "4"),
        ],
        "overlay_fps_counter_detail_level" => &[
            ("FPS Single Value", "1"),
            ("FPS Details", "2"),
            ("FPS Details, CPU & GPU Utilization", "3"),
            ("FPS, CPU, GPU & RAM Full Details", "4"),
        ],
        "steam_networking_share_ip" => &[
            ("Default", "0"),
            ("Never", "1"),
            ("Friends Only", "2"),
            ("Always", "3"),
        ],
        "gamerecording_background_mode" => &[
            ("Recording Off", "0"),
            ("Record in Background", "1"),
            ("Record Manually", "2"),
        ],
        _ => return None,
    })
}

/// What a key holds now, from q1-ui settings' rows.
pub(crate) fn get<'a>(values: &'a [Row], key: &str) -> Option<&'a str> {
    values
        .iter()
        .find(|r| r.key == key)
        .map(|r| r.detail.as_str())
}
fn listed(values: &[Row], key: &str) -> Vec<(String, String)> {
    let json = values
        .iter()
        .find(|r| r.key == key)
        .map(|r| r.detail.as_str())
        .unwrap_or("");
    serde_json::from_str::<Vec<serde_json::Value>>(json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| {
            let label = v["label"].as_str().unwrap_or("").to_string();
            let pick = |k: &str| match &v[k] {
                serde_json::Value::String(s) => Some(s.clone()),
                serde_json::Value::Number(n) => Some(n.to_string()),
                _ => None,
            };
            let data = pick("data").or_else(|| pick("id"))?;
            (!label.is_empty()).then_some((label, data))
        })
        .collect()
}
/// A setting's choices as (label, value written).
pub(crate) fn options_of(key: &str, values: &[Row]) -> Vec<(String, String)> {
    if let Some(list) = fixed_options(key) {
        return list
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
    }
    match key {
        "_language" => listed(values, "@languages"),
        "download_region" => listed(values, "@regions"),
        "restrict_auto_updates_start" | "restrict_auto_updates_end" => listed(values, "@hours"),
        "voice_selected_mic" => listed(values, "@mics"),
        "voice_selected_output" => listed(values, "@outputs"),
        "server_ping_rate" => {
            let auto = get(values, "default_ping_rate").unwrap_or("?");
            let mut out = vec![(format!("Automatic ({auto})"), "0".to_string())];
            for v in ["5000", "3000", "1500", "1000", "500", "250"] {
                out.push((v.to_string(), v.to_string()));
            }
            out
        }
        _ => vec![],
    }
}
/// The row of a choice whose value is `raw`.
pub(crate) fn option_label(key: &str, values: &[Row], raw: Option<&str>) -> String {
    let opts = options_of(key, values);
    raw.and_then(|r| opts.iter().find(|(_, v)| v == r))
        .or_else(|| opts.first())
        .map(|(l, _)| l.clone())
        .unwrap_or_else(|| "—".into())
}
fn number(values: &[Row], key: &str) -> Option<f32> {
    get(values, key)?.parse::<f32>().ok()
}
/// Whether a row shows, by what Steam's client holds (a slider whose corner is off stays hidden, as on Steam).
fn visible(row: &Item, values: &[Row]) -> bool {
    let key = match row {
        Switch(_, _, k) | IntSwitch(_, _, k, _) | Sample(_, k) => *k,
        Field(_, k, ..) => *k,
        Menu(_, _, k, _) | Bar(_, _, k, _) | Slider(_, _, k, ..) => *k,
        _ => "",
    };
    match key {
        "download_throttle_rate" if matches!(row, Field(..)) => {
            number(values, key).unwrap_or(0.) > 0.
        }
        "restrict_auto_updates" => get(values, "default_app_update_behavior") == Some("3"),
        "restrict_auto_updates_start" | "restrict_auto_updates_end" => {
            get(values, "restrict_auto_updates") == Some("1")
        }
        "enable_shader_background_processing" => get(values, "enable_shader_precache") == Some("1"),
        "enable_avif_screenshots" => get(values, "save_uncompressed_screenshots") == Some("1"),
        "download_peer_content" if matches!(row, Menu(..)) => {
            get(values, key).is_some_and(|v| v != "0")
        }
        "overlay_fps_counter_fps_graph" => {
            number(values, "overlay_fps_counter_corner").unwrap_or(0.) > 0.
                && number(values, "overlay_fps_counter_detail_level").unwrap_or(1.) > 1.
        }
        "overlay_fps_counter_cpu_graph" => {
            number(values, "overlay_fps_counter_corner").unwrap_or(0.) > 0.
                && number(values, "overlay_fps_counter_detail_level").unwrap_or(1.) > 2.
        }
        "overlay_fps_counter_detail_level"
        | "overlay_fps_counter_allow_km_driver"
        | "overlay_fps_counter_scale_factor"
        | "overlay_fps_counter_saturation_factor"
        | "overlay_fps_counter_bgopacity" => {
            number(values, "overlay_fps_counter_corner").unwrap_or(0.) > 0.
        }
        _ => true,
    }
}

/// By the page's place in Steam's list (settings.rs).
fn rows(page: u8) -> &'static [Item] {
    match page {
        // 2026-12-15, after Pier's screenshots of the web copy's Settings (rows in its order and words)
        5 => &[
            Menu("Voice Input Device", "", "voice_selected_mic", S),
            Button("", "", "Start Microphone Test", "", NO),
            Menu("Voice Output Device", "", "voice_selected_output", S),
            Slider(
                "Input volume/gain",
                "(My microphone)",
                "voice_input_gain",
                0.,
                4.,
                0.05,
                1.,
            ),
            Slider(
                "Output volume/gain",
                "(My friends)",
                "voice_output_gain",
                0.,
                4.,
                0.05,
                1.,
            ),
            Bar("Voice Transmission Type", "", "voice_transmission_type", I),
            Button("Mute toggle hotkey assigned as", "", "None", "", NO),
            Switch(
                "Play a short sound on microphone toggle",
                "",
                "voice_ptt_sounds",
            ),
            Bar(
                "Voice Transmission Threshold",
                "When your microphone is on, we won't transmit noise below this threshold:",
                "voice_noise_gate",
                I,
            ),
            Head("Advanced Settings"),
            Note("(These are microphone settings handled by your platform or browser.)"),
            Switch("Echo cancellation", "", "voice_echo_cancellation"),
            Switch("Noise cancellation", "", "voice_noise_cancellation"),
            Switch("Automatic volume/gain control", "", "voice_agc"),
            Button("Copy Voice Logs To Clipboard", "", "Copy", "", NO),
        ],
        7 => &[
            Menu(
                "Current Keyboard Theme",
                "Go to your Account Profile to claim your free keyboard themes!",
                "",
                S,
            ),
            Button(
                "Find More Keyboard Themes",
                "Use your Steam Points to acquire more Keyboard Themes to customize your Steam experience.",
                "Visit the Points Shop",
                "",
                NO,
            ),
            Menu("Haptics", "", "", S),
            Menu("Initial Location (Desktop)", "", "", S),
            Menu("Initial Location (Overlay)", "", "", S),
            Head("Active Keyboards"),
            Button("Select Available Keyboards", "", "Edit", "", NO),
            Info("English QWERTY", "Current Layout"),
            Head("Quick Chat Options"),
            Field("Option 1", "controller_chat_radial_menu_option_0", S, false),
            Field("Option 2", "controller_chat_radial_menu_option_1", S, false),
            Field("Option 3", "controller_chat_radial_menu_option_2", S, false),
            Field("Option 4", "controller_chat_radial_menu_option_3", S, false),
            Field("Option 5", "controller_chat_radial_menu_option_4", S, false),
            Field("Option 6", "controller_chat_radial_menu_option_5", S, false),
            Field("Option 7", "controller_chat_radial_menu_option_6", S, false),
            Field("Option 8", "controller_chat_radial_menu_option_7", S, false),
        ],
        8 => &[
            Wide(
                "UI Scale",
                "SMALLER TEXT|LARGER TEXT",
                "accessibility_desktop_ui_scale",
                0.5,
                2.,
                0.05,
            ),
            Slider(
                "Minimum Font Size",
                "",
                "accessibility_minimum_font_size",
                8.,
                24.,
                1.,
                1.,
            ),
            Switch(
                "High Contrast Mode",
                "Make Steam text, buttons and icons more distinct from the background.",
                "accessibility_high_contrast_mode",
            ),
            Switch(
                "Reduce Motion",
                "Disable certain Steam animations, effects and transitions to reduce on-screen movement.",
                "accessibility_reduce_motion",
            ),
            Switch(
                "Mono Audio",
                "Combine all channels into one audio channel that plays on all speakers.",
                "accessibility_mono_audio",
            ),
        ],
        9 => &[
            Menu(
                "Show Notification Toasts...",
                "Notifications will be displayed as they arrive. You can customize individual types below.",
                "_toasts",
                S,
            ),
            Switch(
                "Play a sound when a notification toast is displayed",
                "",
                "play_sound_on_toast",
            ),
            Cols("Client Notifications"),
            Two(
                "When I unlock an achievement",
                "achievement_notification_toast",
                "achievement_notification_sound",
            ),
            Two(
                "When I connect or disconnect a controller",
                "controllerconnect_notification_toast",
                "controllerconnect_notification_sound",
            ),
            Two(
                "When a controller's battery is low",
                "controller_low_battery_notification_toast",
                "controller_low_battery_notification_sound",
            ),
            Two(
                "On wake when multiple users are signed in",
                "logged_in_as_user_notification_toast",
                "logged_in_as_user_notification_sound",
            ),
            Cols("Friend Notifications"),
            Two(
                "When a friend joins a game",
                "bNotifications_ShowIngame",
                "bSounds_PlayIngame",
            ),
            Two(
                "When a friend comes online",
                "bNotifications_ShowOnline",
                "bSounds_PlayOnline",
            ),
            Two(
                "When I receive a direct chat message",
                "bNotifications_ShowMessage",
                "bSounds_PlayMessage",
            ),
            Two(
                "When I receive a chat room notification",
                "bNotifications_ShowChatRoomNotification",
                "bSounds_PlayChatRoomNotification",
            ),
            Bar(
                "Flash window when I receive a chat message:",
                "",
                "nChatFlashMode",
                I,
            ),
            Head("Store News"),
            Menu("A seasonal promotion is beginning", "", "", S),
            Head("Personal Activity"),
            Menu(
                "A developer on Steam sends a review copy of a game or application to a Steam Curator group that I'm a part of",
                "",
                "",
                S,
            ),
            Menu("I receive Steam Community Awards", "", "", S),
            Menu("My annual Steam Replay is now available", "", "", S),
            Head("Wishlist Activity"),
            Menu("A discount is applied to an item on my wishlist", "", "", S),
            Menu(
                "An item on my wishlist has released (including full release or Early Access), or has transitioned from Early Access to full release",
                "",
                "",
                S,
            ),
            Menu("A demo for an item on my wishlist has released", "", "", S),
            Head("Developer / Game News"),
            Menu(
                "A publisher or developer I followed has released (including full release or Early Access), or has transitioned from Early Access to full release",
                "",
                "",
                S,
            ),
            Menu(
                "A publisher or developer I followed has released a demo",
                "",
                "",
                S,
            ),
            Menu("Game-specific event notifications", "", "", S),
            Menu("A season pass I own ships new content", "", "", S),
            Menu(
                "A game I follow has shipped new content from their roadmap",
                "",
                "",
                S,
            ),
            Head("Email Opt-out"),
            Switch(
                "Opt out from all email marketing communications",
                "You will still receive purchase receipts, Steam Guard access codes, and other account-related notifications.",
                "",
            ),
        ],
        10 => &[
            Sample(
                "Append nicknames to friends' names",
                "bParenthesizeNicknames",
            ),
            Switch(
                "Group friends together by game",
                "",
                "bCategorizeInGameFriendsByGame",
            ),
            Switch(
                "Hide offline friends in custom categories",
                "",
                "bHideOfflineFriendsInTagGroups",
            ),
            Switch(
                "Hide categorized friends in Online/Offline Friends",
                "",
                "bHideCategorizedFriends",
            ),
            Switch(
                "Ignore 'Away' status when sorting friends",
                "",
                "bForceAlphabeticFriendSorting",
            ),
            Switch(
                "Sign in to friends when Steam Client starts",
                "",
                "bSignIntoFriends",
            ),
            Switch(
                "Enable Animated Avatars & Animated Avatar Frames in your Friends List and Chat",
                "",
                "bAnimatedAvatars",
            ),
            Switch(
                "Compact friends list & chat view",
                "",
                "bCompactFriendsList",
            ),
            Switch("Compact favorite friends area", "", "bCompactQuickAccess"),
            Head("Chat"),
            Switch("Dock chats to the friends list", "", "bSingleWindowMode"),
            Switch(
                "Open a new window for new chats (rather than a tab)",
                "",
                "bAlwaysNewChatWindow",
            ),
            Switch(
                "Don't embed images and other media in-line",
                "",
                "bDisableEmbedInlining",
            ),
            Switch(
                "Remember my open chats",
                "Restores tabs for chats that were previously open when you launch Steam. This option does not apply if Steam starts when your computer starts.",
                "bRememberOpenChats",
            ),
            Switch(
                "Disable spellcheck in chat message entry",
                "",
                "bDisableSpellcheck",
            ),
            Switch("Disable animated room effects", "", "bDisableRoomEffects"),
            Button("Chat Filtering", "", "Manage", "eTextFilterSetting", 1),
            Bar("Chat Font Size", "", "nChatFontSize", I),
        ],
        11 => &[
            Menu(
                "Download region",
                "You must restart Steam for a change to take effect.",
                "download_region",
                I,
            ),
            IntSwitch("Limit download speed", "", "download_throttle_rate", "1000"),
            Field(
                "Enter limit in kilobits per second",
                "download_throttle_rate",
                I,
                true,
            ),
            Switch(
                "Display download rates in bits per second",
                "",
                "download_rate_bits_per_s",
            ),
            Head("Game Updates"),
            Menu(
                "Game update timing",
                "To set exceptions for individual games (for example: The Witcher 3: Wild Hunt \u{2014} Remastered), go to your Library > Game > Properties (from the gear icon.)",
                "default_app_update_behavior",
                I,
            ),
            Switch("Schedule auto-updates", "", "restrict_auto_updates"),
            Menu("Allow updates after", "", "restrict_auto_updates_start", I),
            Menu("Allow updates before", "", "restrict_auto_updates_end", I),
            Switch(
                "Allow downloads during gameplay",
                "If this is enabled, Steam may initiate or continue downloading updates while you have a game or other Steam application running. You can also override this on a per-game basis in your library. Please note - downloading during gameplay can severely impact game performance on this device.",
                "download_while_app_running",
            ),
            Switch(
                "Throttle downloads while streaming",
                "If this is enabled, Steam will limit download speed to maintain a high quality Steam Remote Play experience.",
                "download_throttle_while_streaming",
            ),
            Button(
                "Clear Download Cache",
                "Clearing the download cache might resolve issues downloading or starting apps",
                "Clear Cache",
                "_clear_download_cache",
                NO,
            ),
            IntSwitch(
                "Game File Transfer over Local Network",
                "If this is enabled, Steam allows to transfer game files from other PCs on your local network, reducing your Internet traffic while downloading or updating a game",
                "download_peer_content",
                "1",
            ),
            Menu(
                "Allow transfers from this device to",
                "",
                "download_peer_content",
                I,
            ),
            Head("Shader Pre-Caching"),
            Switch(
                "Enable Shader Pre-caching",
                " If enabled, Steam will collect shaders from your system when needed. Enabling this feature may slightly increase disk and bandwidth usage.",
                "enable_shader_precache",
            ),
            Switch(
                "Allow background processing of Vulkan shaders",
                "",
                "enable_shader_background_processing",
            ),
        ],
        12 => &[
            Switch(
                "Enable Steam Cloud",
                "Enable Steam Cloud synchronization for applications which support it",
                "cloud_enabled",
            ),
            Switch(
                "Screenshot Management",
                "Open the Screenshot Manager after closing a game if screenshots were taken",
                "show_screenshot_manager",
            ),
        ],
        13 => &[
            Head("The Steam Overlay"),
            Switch(
                "Enable the Steam Overlay while in-game",
                "",
                "enable_overlay",
            ),
            Switch("Show toolbar as list view", "", "overlay_toolbar_list_view"),
            Switch(
                "Restore my previous browser tabs when starting a game",
                "",
                "overlay_restore_browser_tabs",
            ),
            Switch(
                "Use the Big Picture Overlay when using a controller",
                "",
                "always_use_gamepadui_overlay",
            ),
            Switch(
                "Scale Steam Overlay text and icons to match monitor settings",
                "",
                "overlay_scale_interface",
            ),
            Button("Overlay shortcut key(s)", "", "Shift+Tab", "", NO),
            Field("Web browser home page", "web_browser_home", S, false),
            Button(
                "Delete Web Browser Data",
                "Delete all Steam browser cached files, cookies, and history?",
                "Delete",
                "",
                NO,
            ),
            Button("Toolbar Preferences", "", "Toolbar Preferences", "", NO),
            Head("Overlay Performance Monitor"),
            Note(
                "The In-Game overlay is designed to help you understand your game and PC performance. It can render a variety of game and hardware performance information over a running game. Learn about the performance monitor numbers here.",
            ),
            Menu(
                "Show performance monitor",
                "",
                "overlay_fps_counter_corner",
                I,
            ),
            Menu(
                "Performance detail level",
                "",
                "overlay_fps_counter_detail_level",
                I,
            ),
            Button("Toggle performance monitor key(s)", "", "F9", "", NO),
            Switch(
                "Show FPS Avg/Min Graph",
                "",
                "overlay_fps_counter_fps_graph",
            ),
            Switch(
                "Show CPU Utilization Per-Core Graph",
                "",
                "overlay_fps_counter_cpu_graph",
            ),
            Switch(
                "Enable kernel driver based metrics (CPU Temperature)",
                "",
                "overlay_fps_counter_allow_km_driver",
            ),
            Slider(
                "Text size scaling",
                "",
                "overlay_fps_counter_scale_factor",
                0.2,
                1.4,
                0.1,
                1.,
            ),
            Slider(
                "Text contrast/saturation",
                "",
                "overlay_fps_counter_saturation_factor",
                0.,
                1.,
                0.1,
                1.,
            ),
            Slider(
                "Background opacity",
                "",
                "overlay_fps_counter_bgopacity",
                0.,
                1.,
                0.1,
                1.,
            ),
            Head("Screenshots"),
            Button("Take a screenshot", "", "F7", "", NO),
            Switch(
                "When a screenshot is taken, display a notification",
                "",
                "enable_screenshot_notification",
            ),
            Switch(
                "When a screenshot is taken, play a sound",
                "",
                "enable_screenshot_sound",
            ),
            Switch(
                "Save an external copy of my screenshots",
                "",
                "save_uncompressed_screenshots",
            ),
            Switch(
                "Save external HDR screenshots as AVIF",
                "",
                "enable_avif_screenshots",
            ),
            Field("External screenshots folder", "screenshots_path", S, false),
            Head("More"),
            Menu(
                "Server browser pings/minute",
                "Connection problems while browsing game servers? Try lowering this value.",
                "server_ping_rate",
                I,
            ),
            Menu(
                "Steam Networking",
                "Allow games using Steam Networking to share my IP address for a faster connection",
                "steam_networking_share_ip",
                I,
            ),
        ],
        14 => &[
            Note(
                "Use the Steam Families feature to enable library sharing, parental controls, and purchase requests for your family.",
            ),
            Full("Create or Join a Steam Family"),
        ],
        16 => &[
            Head("Steam In-Game Voice Settings"),
            Pick(
                "Current Mic Name",
                "Select Device",
                "voice_mic_device_name",
                "",
            ),
            Button("", "", "Start Microphone Test", "", NO),
            Slider(
                "Input volume/gain",
                "(My microphone)",
                "voice_mic_input_gain",
                0.,
                1.,
                0.01,
                100.,
            ),
            Slider(
                "Output volume/gain",
                "(My friends)",
                "voice_speaker_output_gain",
                0.,
                1.,
                0.01,
                100.,
            ),
        ],
        17 => &[
            Note("Select your recording mode:"),
            Radio(
                "Recording Off",
                "Steam will not record your gameplay.",
                "gamerecording_background_mode",
                "0",
                I,
            ),
            Radio(
                "Record in Background",
                "Steam will automatically record your gameplay when you start playing, so you don't miss those unexpected moments.",
                "gamerecording_background_mode",
                "1",
                I,
            ),
            Radio(
                "Record Manually",
                "Steam will record video only after you press the bound key below.",
                "gamerecording_background_mode",
                "2",
                I,
            ),
            Button("Learn More about Game Recording", "", "View FAQ", "", NO),
        ],
        18 => &[
            Switch(
                "Big Art Mode",
                "Turns on an alternate layout for the home screen that highlights background art for the selected title in Recent Games.",
                "library_home_big_art",
            ),
            Switch(
                "Show personalized store content on my Home",
                "",
                "show_store_content_on_home",
            ),
            Head("What's New Settings"),
            Switch(
                "Only show product updates in What's New",
                "",
                "library_whats_new_show_only_product_updates",
            ),
            Hint(
                "You can select Options on an entry in the What's New carousel to show more or less from that game",
            ),
        ],
        19 => &[
            Menu(
                "Display size for Library user interface elements",
                "",
                "library_display_size",
                I,
            ),
            Switch(
                "Low Bandwidth Mode",
                "Reduces bandwidth use by disabling features like auto-load of community content",
                "library_low_bandwidth_mode",
            ),
            Switch(
                "Low Performance Mode",
                "Improves library performance by disabling certain graphical improvements and transitions",
                "library_low_perf_mode",
            ),
            Switch(
                "Disable Community Content",
                "Prevents the automatic load of community content when viewing game details",
                "library_disable_community_content",
            ),
            Switch(
                "Show game icons in the left column",
                "",
                "library_display_icon_in_game_list",
            ),
            Switch(
                "Ready to Play should include streamable games",
                "Should the library include streamable games that aren't installed locally in Ready to Play and also show streaming by default for those games?",
                "ready_to_play_includes_streaming",
            ),
            Switch(
                "Show Steam Deck compatibility information in library",
                "",
                "show_steam_deck_info",
            ),
            Switch(
                "Show number of copies in Steam Family library",
                "",
                "show_copy_count_in_library",
            ),
            Head("Activate a product on Steam"),
            Button(
                "Add to Library",
                "Use a product code or CD Key to add a game",
                "Add game",
                "",
                NO,
            ),
        ],
        20 => &[
            Button(
                "Mature Content",
                "Manage the mature content you might view on the Store and Community",
                "Manage",
                "",
                NO,
            ),
            Button(
                "Exclude from My Store",
                "Manage the types of products, tags, and specific titles you don't want to appear in your Store",
                "Manage",
                "",
                NO,
            ),
            Button(
                "Discovery Queue Content",
                "Customize your Discovery Queue by excluding some products",
                "Manage",
                "",
                NO,
            ),
            Button(
                "New On Steam Queue Content",
                "Customize your New On Steam Queue by excluding some products",
                "Manage",
                "",
                NO,
            ),
            Button(
                "Platform Preference",
                "Select your operating system(s) to exclude games you can't play from appearing in your Store",
                "Manage",
                "",
                NO,
            ),
            Button(
                "Steam Deck Feedback",
                "Allow Steam to occasionally ask about your experience playing games on the Steam Deck",
                "Manage",
                "",
                NO,
            ),
            Button(
                "Live Broadcasts",
                "Manage the visibility of developer broadcasts on their store pages",
                "Manage",
                "",
                NO,
            ),
        ],
        21 => &[
            Switch(
                "Scale text and icons to match monitor settings (requires restart)",
                "",
                "enable_dpi_scaling",
            ),
            Switch("Run Steam when my computer starts", "", "run_at_startup"),
            Switch(
                "Start Steam in Big Picture Mode",
                "",
                "start_in_big_picture_mode",
            ),
            Switch(
                "Ask which account to use each time Steam starts",
                "",
                "always_show_user_chooser",
            ),
            Switch(
                "Notify me about additions or changes to my games, new releases, and upcoming releases",
                "",
                "enable_marketing_messages",
            ),
            Head("Advanced"),
            Switch(
                "Enable smooth scrolling in web views (requires restart)",
                "",
                "smooth_scroll_webviews",
            ),
            Switch(
                "Enable GPU accelerated rendering in web views (requires restart)",
                "",
                "enable_gpu_accelerated_webviews",
            ),
            Switch(
                "Enable hardware video decoding, if supported (requires restart)",
                "",
                "enable_hardware_video_decoding",
            ),
        ],
        // The headset-specific System page is laid out in settings.rs.
        101 => &[
            Head("Output"),
            Slider("Output", "", "", 0., 1., 0.05, 1.),
            Menu("Output Device", "", "", S),
            Head("Voice"),
            Slider("Voice", "", "", 0., 1., 0.05, 1.),
            Menu("Input Device", "", "", S),
            Head("General"),
        ],
        103 => &[
            Head("Advanced Settings"),
            Button(
                "Offline Mode",
                "There is no active Internet connection",
                "Enter Offline Mode",
                "",
                NO,
            ),
            Button("HTTP Proxy", "", "None", "", NO),
            Button("Delete Web Browser Data", "", "Delete", "", NO),
        ],
        104 => &[
            Switch(
                "Enable Remote Play",
                "Stream gameplay between this computer and other devices. To connect, simply log into this same Steam account on another computer, or choose \"Other Computer\" on your Steam Link.",
                "enable_remote_play",
            ),
            Head("Learn More"),
            Button("Learn More about Remote Play", "", "View FAQ", "", NO),
        ],
        102 => &[
            Head("Connected Controllers"),
            Button("Add a new controller", "", "Add Controller", "", NO),
            Head("Advanced Settings"),
            Button("Advanced Settings", "", "Show Advanced Settings", "", NO),
        ],
        // Storage (2) lists drives, which only Steam knows.
        _ => &[],
    }
}

/// A heading takes 48 px; a card 64, or 44 when it is one line with a small control, and 6 under it.
fn tall(row: Item) -> i32 {
    match row {
        Head(_) => 34,
        Cols(_) => 48,
        Note(t) if t.len() > 110 => 48,
        Note(_) => 28,
        Full(_) => 56,
        Pick(..) => 110,
        Hint(_) => 50,
        Sample(..) => 100,
        Switch(_, "", _) | IntSwitch(_, "", ..) | Radio(_, "", ..) | Two(..) | Info(..) => 50,
        Bar(_, "", _, _) => 94,
        Bar(..) => 124,
        Wide(..) => 98,
        Button("", ..) => 70,
        _ => 70,
    }
}
fn shown(page: u8, values: &[Row]) -> Vec<Item> {
    rows(page)
        .iter()
        .copied()
        .filter(|r| visible(r, values))
        .collect()
}

/// How tall the web copy's own rows under a headset page are.
pub(crate) fn extra_item(page: u8, i: usize) -> Option<Item> {
    rows(page).get(i).copied()
}
pub(crate) fn extra_height(page: u8, values: &[Row]) -> i32 {
    let list = shown(page, values);
    list.iter().map(|&r| tall(r)).sum::<i32>() + if list.is_empty() { 0 } else { 10 }
}
impl Panel {
    /// Sets a row's shown value at once, before Steam confirms it.
    pub(crate) fn steam_set_row(&mut self, key: &str, value: &str) {
        if key.is_empty() {
            return;
        }
        if let Some(r) = self.rows.iter_mut().find(|r| r.key == key) {
            r.detail = value.into();
        } else {
            self.rows.push(Row {
                key: key.into(),
                detail: value.into(),
                ..Default::default()
            });
        }
        if key == "enable_ui_sounds" {
            self.ui_sounds = Some(crate::sound::setting_value(value));
        }
    }
    /// The laser is at `x` on a Steam slider's track.
    pub(crate) fn steam_slide_to(&mut self, x: f32) {
        let Some(d) = self.steam_drag.clone() else {
            return;
        };
        let t = ((x - d.track.0 as f32 - 24.) / (d.track.2 - 48) as f32).clamp(0., 1.);
        let raw = d.min + t * (d.max - d.min);
        let q = if d.step > 0. {
            ((raw / d.step).round() * d.step).clamp(d.min, d.max)
        } else {
            raw
        };
        let text = if q.fract().abs() < 1e-4 {
            format!("{}", q.round() as i64)
        } else {
            format!("{}", (q * 1000.).round() / 1000.)
        };
        self.steam_set_row(d.key, &text);
    }
    /// The web copy's own rows of a page the headset's controls fill, drawn from `y`.
    pub(crate) fn steams_extra(&mut self, p: &Pen, page: u8, mut y: i32, top: i32, bottom: i32) {
        y += 10;
        let list = shown(page, &self.rows);
        for row in list {
            if y + tall(row) > top && y < bottom {
                self.steam_row(p, page, row, y);
            }
            y += tall(row);
        }
    }
    /// The page of Steam's at this place in its list.
    pub(crate) fn steams_own(&mut self, p: &Pen, page: u8) {
        if let Some(text) = self.steam_text.clone() {
            return self.steam_editor(p, &text);
        }
        let list = shown(page, &self.rows);
        let lead = 0; // the web copy's pages have no card saying where they are changed
        let height = lead + list.iter().map(|&r| tall(r)).sum::<i32>() + 8;
        let area = Rect(X, TOP + 30, WIDE, SURFACE - TOP - 30);
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        self.with_clip(p, Rect(X - 4, area.1, WIDE + 8, area.3), |this| {
            let mut y = area.1 - scroll;
            y += lead;
            for row in list {
                if y + tall(row) > area.1 && y < area.bottom() {
                    this.steam_row(p, page, row, y);
                }
                y += tall(row);
            }
        });
        p.scrollbar(
            Rect(RIGHT + 5, area.1, 4, area.3 - 12),
            self.scroll,
            self.scroll_max,
        );
    }
    /// The text field across the page, with the on-screen keyboard under it.
    fn steam_editor(&mut self, p: &Pen, t: &SteamText) {
        self.set_scroll_max(0.0);
        p.title(Rect(X, TOP, WIDE, 28), 17, LIGHT, t.title);
        let field = Rect(X, TOP + 36, WIDE, 46);
        p.round(field, RAISED, 8);
        let room = field.2 - 44;
        let mut from = 0;
        while p.width(18, false, &t.value[from..]) > room {
            from += t.value[from..].chars().next().map_or(1, char::len_utf8);
        }
        let text = &t.value[from..];
        p.label(
            Rect(field.0 + 18, field.1, room + 20, field.3),
            18,
            LIGHT,
            text,
        );
        let w = p.width(18, false, text);
        p.block(Rect(field.0 + 20 + w, field.1 + 12, 2, 22), BLUE);
        let y0 = TOP + 96;
        let rows = match (self.symbols, self.shift) {
            (true, _) => ["1234567890", "$%^()+=[]{", "}\\|;:'\",<\u{8}", ">~`_#."],
            (_, true) => [
                "1234567890",
                "QWERTYUIOP",
                "ASDFGHJKL\u{8}",
                "\u{e}ZXCVBNM._",
            ],
            _ => [
                "1234567890",
                "qwertyuiop",
                "asdfghjkl\u{8}",
                "\u{e}zxcvbnm._",
            ],
        };
        for (line, chars) in rows.into_iter().enumerate() {
            for (col, ch) in chars.chars().enumerate() {
                self.key(
                    p,
                    Rect(X + col as i32 * 66, y0 + line as i32 * 54, 60, 46),
                    ch,
                );
            }
        }
        let y = y0 + 4 * 54;
        self.key(p, Rect(X, y, 60, 46), SYMBOLS);
        for (i, ch) in "-@!?&*/.:".chars().enumerate() {
            self.key(p, Rect(X + 66 + i as i32 * 66, y, 60, 46), ch);
        }
        self.key(p, Rect(X + 594, y, 126, 46), ' ');
        self.button(
            p,
            Rect(X, y + 52, 200, 42),
            kit::Look::Plain,
            None,
            "Cancel",
            SteamCancel,
        );
        self.button(
            p,
            Rect(X + 214, y + 52, 440, 42),
            kit::Look::Primary,
            None,
            "Save",
            SteamSave,
        );
    }
    /// A menu's choices, over the page.
    pub(crate) fn steam_sheet_popup(&mut self, p: &Pen) {
        let Some(sheet) = self.steam_sheet.clone() else {
            return;
        };
        let raw = get(&self.rows, sheet.key).map(str::to_string);
        let now = raw
            .as_deref()
            .and_then(|r| sheet.options.iter().position(|(_, v)| v == r));
        let list: Vec<(String, Command)> = sheet
            .options
            .iter()
            .enumerate()
            .map(|(i, (label, _))| (label.clone(), Command::SteamPick(i)))
            .collect();
        let title = sheet.title;
        self.picker(p, title, &list, now, Command::SteamClose, |_, _, _, _| {
            false
        });
    }
    /// One row and its control.
    pub(crate) fn steam_row(&mut self, p: &Pen, page: u8, row: Item, y: i32) {
        let right = RIGHT - 12;
        match row {
            Head(name) => {
                p.title(Rect(X, y + 4, WIDE, 30), 12, 0xdcdedf, name);
                return;
            }
            Cols(name) => {
                p.title(Rect(X, y + 4, WIDE, 30), 12, 0xdcdedf, name);
                for (cx, word) in [(right - 146, "SHOW TOAST"), (right - 24, "PLAY SOUND")] {
                    p.spaced(
                        Rect(cx - 60, y + 22, 120, 16),
                        9,
                        0xdcdedf,
                        0.4,
                        Align::Center,
                        word,
                    );
                }
                return;
            }
            Note(text) => {
                if p.width(12, false, text) > WIDE {
                    p.wrap(Rect(X, y + 2, WIDE, 40), 12, 0xdcdedf, 16, 2, text);
                } else {
                    p.label(Rect(X, y + 2, WIDE, 20), 12, 0xdcdedf, text);
                }
                return;
            }
            Full(word) => {
                let r = Rect(X, y + 4, WIDE, 40);
                p.round(r, mix(RAISED, 0x000000, 0.2), 2);
                p.put(r, 14, 0x9ea4ab, false, Align::Center, word);
                return;
            }
            Hint(text) => {
                let r = Rect(X, y, WIDE, 44);
                p.round(r, RAISED, 2);
                p.icon_sized(r.0 + 22, r.1 + 22, 16, Icon::Help, 0xdcdedf, RAISED);
                p.label(Rect(r.0 + 40, r.1 + 12, r.2 - 50, 20), 12, 0xdcdedf, text);
                return;
            }
            _ => {}
        }
        let h = tall(row) - 6;
        p.round(Rect(X, y, WIDE, h), RAISED, 2);
        let (name, what) = match row {
            Switch(n, w, _)
            | IntSwitch(n, w, ..)
            | Menu(n, w, ..)
            | Button(n, w, ..)
            | Slider(n, w, ..)
            | Radio(n, w, ..)
            | Bar(n, w, ..)
            | Wide(n, w, ..) => (n, w),
            Field(n, ..) | Two(n, ..) | Info(n, _) | Pick(n, ..) | Sample(n, ..) => (n, ""),
            Head(_) | Cols(_) | Note(_) | Full(_) | Hint(_) => return,
        };
        let lead = if matches!(row, Radio(..)) { 30 } else { 0 };
        let emailed = EMAILED.contains(&name);
        let name_w = match row {
            _ if emailed => right - X - 12 - 170,
            Switch(..) | IntSwitch(..) | Sample(..) => right - X - 12 - 60 - lead,
            Menu(..) => right - X - 12 - 310 - lead,
            Button(_, _, word, ..) => {
                (right - X - 12 - (p.width(13, true, word) + 48).max(160) - 20).max(380 - lead)
            }
            _ => 380 - lead,
        };
        let control_w = match row {
            Switch(..) | IntSwitch(..) | Sample(..) | Two(..) => 72,
            Menu(..) if emailed => 176,
            Menu(..) => 312,
            Slider(..) => 264,
            Button(_, _, word, ..) => (p.width(13, true, word) + 48).max(160) + 12,
            _ => 12,
        };
        let bar_card = matches!(row, Bar(..) | Wide(..) | Pick(..) | Sample(..));
        let name_y = if what.is_empty() && !bar_card {
            y + (h - 20) / 2
        } else {
            y + 12
        };
        let heading = match row {
            Switch("Enable Shader Pre-caching", ..) => {
                let mb = get(&self.rows, "shader_precached_size").unwrap_or("0");
                format!("Enable Shader Pre-caching ({mb} MB pre-cached)")
            }
            Field(_, "download_throttle_rate", ..) => {
                if get(&self.rows, "download_rate_bits_per_s") != Some("1") {
                    "Enter limit in kilobytes per second".to_string()
                } else {
                    "Enter limit in kilobits per second".to_string()
                }
            }
            _ => name.to_string(),
        };
        if emailed && p.width(13, false, &heading) > name_w {
            p.wrap(
                Rect(X + 12, y + 8, name_w, 40),
                13,
                0xffffff,
                18,
                2,
                &heading,
            );
        } else {
            let size = if p.width(13, false, &heading) > name_w {
                12
            } else {
                13
            };
            p.label(
                Rect(X + 12 + lead, name_y, name_w, 20),
                size,
                0xffffff,
                &heading,
            );
        }
        if !what.is_empty() && !matches!(row, Wide(..)) {
            let w = if bar_card {
                WIDE - 24 - 80 - lead
            } else {
                (right - control_w - (X + 12 + lead) - 12).max(200)
            };
            let long = p.width(11, false, what) > w;
            if long {
                p.wrap(
                    Rect(X + 12 + lead, y + 34, w, 30),
                    11,
                    0xb8bcbf,
                    14,
                    2,
                    what,
                );
            } else {
                p.label(
                    Rect(X + 12 + lead, y + if bar_card { 34 } else { 36 }, w, 16),
                    11,
                    0xb8bcbf,
                    what,
                );
            }
        }
        let mid = y + h / 2;
        let ink = 0xffffff;
        match row {
            Switch(_, _, key) | Sample(_, key) if !key.is_empty() => {
                let on = get(&self.rows, key) == Some("1");
                let rect = if matches!(row, Sample(..)) {
                    Rect(right - 38, y + 22, 38, 20)
                } else {
                    Rect(right - 38, mid - 10, 38, 20)
                };
                let next = if on { "0" } else { "1" };
                self.toggle(p, rect, SteamPut(key, next, B.code()), on);
                if let Sample(..) = row {
                    let chip = Rect(X + 14, y + 44, 40, 40);
                    p.round(chip, 0x2f8f6a, 2);
                    p.put(chip, 16, 0xffffff, true, Align::Center, "U");
                    p.block(Rect(chip.right(), chip.1, 2, chip.3), 0x4cb4ff);
                    p.label(
                        Rect(chip.right() + 10, chip.1 + 2, 200, 16),
                        12,
                        0x4cb4ff,
                        "Nickname *",
                    );
                    p.label(
                        Rect(chip.right() + 10, chip.1 + 20, 200, 14),
                        10,
                        0x4cb4ff,
                        "Online",
                    );
                }
            }
            Switch(..) | Sample(..) => {
                let rect = if matches!(row, Sample(..)) {
                    Rect(right - 38, y + 22, 38, 20)
                } else {
                    Rect(right - 38, mid - 10, 38, 20)
                };
                p.round(rect, CONTROL, 10);
                p.circle(rect.0 + 10, rect.1 + 10, 8, 0xb8bcbf);
            }
            IntSwitch(_, _, key, on_value) if !key.is_empty() => {
                let on = get(&self.rows, key).is_some_and(|v| v != "0");
                let rect = Rect(right - 38, mid - 10, 38, 20);
                self.toggle(
                    p,
                    rect,
                    SteamPut(key, if on { "0" } else { on_value }, I.code()),
                    on,
                );
            }
            IntSwitch(..) => {}
            Two(_, toast_key, sound_key) => {
                for (cx, key) in [(right - 146, toast_key), (right - 24, sound_key)] {
                    let on = get(&self.rows, key) == Some("1");
                    let rect = Rect(cx - 19, mid - 10, 38, 20);
                    self.toggle(
                        p,
                        rect,
                        SteamPut(key, if on { "0" } else { "1" }, B.code()),
                        on,
                    );
                }
            }
            Radio(_, _, key, value, kind) if !key.is_empty() => {
                let on = get(&self.rows, key) == Some(value);
                let r = Rect(X, y, WIDE, h);
                let hot = self.zone(r, SteamPut(key, value, kind.code()));
                if hot {
                    p.round(r, mix(RAISED, 0xffffff, 0.06), 2);
                }
                p.circle(X + 22, mid, 9, if on { BLUE } else { CONTROL });
                p.circle(
                    X + 22,
                    mid,
                    if on { 4 } else { 6 },
                    if on { ink } else { RAISED },
                );
                if on {
                    p.circle(X + 22, mid, 4, ink);
                }
            }
            Radio(..) => {
                p.circle(X + 22, mid, 9, CONTROL);
            }
            Slider(_, _, key, min, max, step, scale) if !key.is_empty() => {
                let raw = get(&self.rows, key).and_then(|v| v.parse::<f32>().ok());
                let v = raw.unwrap_or(min);
                let t = if max > min {
                    ((v - min) / (max - min)).clamp(0., 1.)
                } else {
                    0.
                };
                let r = Rect(right - 250, mid - 14, 250, 28);
                let hot = self.zone(r, SteamSlide(key, F.code(), min, max, step))
                    || self.steam_drag_key() == Some(key);
                let x = r.0 + 24 + (t * (r.2 - 48) as f32).round() as i32;
                let (from, long) = (r.0 + 12, r.2 - 24);
                let cy = mid;
                p.shade(Rect(from, cy - 3, long, 6), 0xffffff, 0.15, 3);
                p.round(Rect(from, cy - 3, (x - from).max(6), 6), BLUE, 3);
                p.circle(x, cy, if hot { 13 } else { 11 }, ink);
                let shown = if v * scale >= 10. {
                    format!("{:.0}", v * scale)
                } else {
                    format!("{}", (v * scale * 100.).round() / 100.)
                };
                p.put(
                    Rect(r.0 - 72, cy - 10, 64, 20),
                    13,
                    0xb8bcbf,
                    false,
                    Align::Right,
                    &shown,
                );
            }
            Slider(..) => {
                p.shade(Rect(right - 238, mid - 3, 226, 6), 0xffffff, 0.15, 3);
            }
            Wide(_, ends, key, min, max, step) if !key.is_empty() => {
                let raw = get(&self.rows, key).and_then(|v| v.parse::<f32>().ok());
                let v = raw.unwrap_or(min);
                let t = if max > min {
                    ((v - min) / (max - min)).clamp(0., 1.)
                } else {
                    0.
                };
                let (from, to) = (X + 12, right);
                let r = Rect(from, y + 46, to - from, 28);
                let hot = self.zone(r, SteamSlide(key, F.code(), min, max, step))
                    || self.steam_drag_key() == Some(key);
                p.round(Rect(from, y + 57, to - from, 6), 0x3a3e46, 3);
                let x = from + 24 + (t * (to - from - 48) as f32).round() as i32;
                p.round(Rect(from, y + 57, (x - from).max(6), 6), BLUE, 3);
                p.circle(x, y + 60, if hot { 13 } else { 11 }, ink);
                let (left, far) = ends.split_once('|').unwrap_or((ends, ""));
                p.spaced(
                    Rect(from, y + 74, 200, 14),
                    9,
                    0xa8adb3,
                    0.4,
                    Align::Left,
                    left,
                );
                p.spaced(
                    Rect(to - 200, y + 74, 200, 14),
                    9,
                    0xa8adb3,
                    0.4,
                    Align::Right,
                    far,
                );
            }
            Wide(..) => {}
            Bar(_, _, key, kind) if !key.is_empty() => {
                let strip = Rect(X + 12, y + h - 46, WIDE - 24, 34);
                p.round(strip, mix(RAISED, 0x000000, 0.25), 2);
                let raw = get(&self.rows, key).map(str::to_string);
                let fixed = fixed_options(key).map(|l| l.to_vec()).unwrap_or_default();
                let chosen = raw
                    .as_deref()
                    .and_then(|r| fixed.iter().position(|(_, v)| *v == r))
                    .unwrap_or(if key == "voice_noise_gate" || key == "nChatFontSize" {
                        1
                    } else {
                        0
                    });
                let w = strip.2 / fixed.len().max(1) as i32;
                for (i, (label, value)) in fixed.iter().enumerate() {
                    let cell = Rect(strip.0 + i as i32 * w, strip.1, w, strip.3);
                    let on = self.zone(cell, SteamPut(key, value, kind.code()));
                    let lit = i == chosen;
                    if lit {
                        p.round(
                            Rect(cell.0 + 3, cell.1 + 3, cell.2 - 6, cell.3 - 6),
                            if on { FOCUS } else { BLUE },
                            1,
                        );
                    } else if on {
                        p.round(
                            Rect(cell.0 + 3, cell.1 + 3, cell.2 - 6, cell.3 - 6),
                            FOCUS,
                            1,
                        );
                    }
                    let ink = if on || lit { 0xffffff } else { 0xa8adb3 };
                    match label.split_once(" (") {
                        Some((a, b)) => {
                            p.put(
                                Rect(cell.0, cell.1 + 2, cell.2, 15),
                                11,
                                ink,
                                false,
                                Align::Center,
                                a,
                            );
                            p.put(
                                Rect(cell.0, cell.1 + 16, cell.2, 15),
                                11,
                                ink,
                                false,
                                Align::Center,
                                &format!("({b}"),
                            );
                        }
                        None => {
                            p.put(cell, 12, ink, false, Align::Center, label);
                        }
                    }
                }
            }
            Bar(..) => {
                p.round(
                    Rect(X + 12, y + h - 46, WIDE - 24, 34),
                    mix(RAISED, 0x000000, 0.25),
                    2,
                );
            }
            Pick(_, word, key, list) => {
                let r = Rect(X, y + h - 50, WIDE, 40);
                if !list.is_empty() && !key.is_empty() {
                    let raw = get(&self.rows, key).map(str::to_string);
                    let current = option_label(key, &self.rows, raw.as_deref());
                    p.put(
                        Rect(right - 320, y + 12, 320, 20),
                        13,
                        LIGHT,
                        false,
                        Align::Right,
                        &current,
                    );
                    let on = self.zone(r, SteamSheet(key, name, S.code()));
                    let (back, ink) = if on { (FOCUS, INK) } else { (CONTROL, LIGHT) };
                    p.round(r, back, 2);
                    p.put(r, 14, ink, false, Align::Center, word);
                } else {
                    if let Some(v) = get(&self.rows, key).filter(|v| !v.is_empty()) {
                        p.put(
                            Rect(right - 320, y + 12, 320, 20),
                            13,
                            LIGHT,
                            false,
                            Align::Right,
                            v,
                        );
                    }
                    p.round(r, CONTROL, 2);
                    p.put(r, 14, 0xb8bcbf, false, Align::Center, word);
                }
            }
            Info(_, text) => {
                p.put(
                    Rect(right - 300, mid - 10, 300, 20),
                    14,
                    mix(RAISED, 0xffffff, 0.5),
                    false,
                    Align::Right,
                    text,
                );
            }
            Menu(_, _, key, kind) if !key.is_empty() => {
                let r = if emailed {
                    Rect(right - 160, mid - 18, 160, 36)
                } else {
                    Rect(right - 300, mid - 20, 300, 40)
                };
                let raw = get(&self.rows, key).map(str::to_string);
                let text = option_label(key, &self.rows, raw.as_deref());
                let on = self.zone(r, SteamSheet(key, name, kind.code()));
                let (back, ink) = if on { (FOCUS, INK) } else { (CONTROL, LIGHT) };
                p.round(r, back, 2);
                p.label(
                    Rect(r.0 + 16, r.1, r.2 - 44, r.3),
                    if emailed { 12 } else { 15 },
                    ink,
                    &text,
                );
                p.icon(r.right() - 22, mid, Icon::Down, ink, back);
            }
            Menu(_, _, key, _) => {
                let small = emailed;
                let r = if small {
                    Rect(right - 160, mid - 18, 160, 36)
                } else {
                    Rect(right - 300, mid - 20, 300, 40)
                };
                p.round(r, CONTROL, 2);
                let fallback = match (page, name) {
                    (9, _) if emailed => "Email",
                    (7, "Haptics") => "Medium",
                    (7, "Initial Location (Desktop)" | "Initial Location (Overlay)") => {
                        "Center Bottom"
                    }
                    (7, "Current Keyboard Theme") => "Default Theme",
                    _ => "—",
                };
                p.label(
                    Rect(r.0 + 16, r.1, r.2 - 40, r.3),
                    if small { 12 } else { 15 },
                    0xb8bcbf,
                    fallback,
                );
                if key.is_empty() {
                    p.icon(r.right() - 22, mid, Icon::Down, 0xb8bcbf, CONTROL);
                }
            }
            Field(_, key, kind, numeric) if !key.is_empty() => {
                let r = Rect(right - 250, mid - 20, 250, 40);
                let mut raw = get(&self.rows, key).map(str::to_string);
                // Steam keeps the limit in kbit/s: shown in KB/s when rates are not shown in bits
                if key == "download_throttle_rate"
                    && get(&self.rows, "download_rate_bits_per_s") != Some("1")
                {
                    raw = raw
                        .and_then(|v| v.parse::<i64>().ok())
                        .map(|v| (v / 8).to_string());
                }
                let on = self.zone(r, SteamField(key, name, kind.code(), numeric));
                let (back, ink) = if on { (FOCUS, INK) } else { (CONTROL, LIGHT) };
                p.round(r, back, 2);
                let text = raw.as_deref().unwrap_or("");
                p.label(
                    Rect(r.0 + 16, r.1, r.2 - 32, r.3),
                    14,
                    if text.is_empty() { 0x8a9096 } else { ink },
                    text,
                );
            }
            Field(..) => {}
            Button(label, _, word, target, kind) => {
                let w = (p.width(13, true, word) + 48).max(160);
                let r = Rect(right - w, mid - 20, w, 40);
                if label.is_empty() {
                    p.round(Rect(X + 12, mid - 4, r.0 - X - 36, 8), 0x2c3037, 4);
                }
                if target.is_empty() {
                    p.round(r, CONTROL, 2);
                    p.put(r, 13, 0xb8bcbf, true, Align::Center, word);
                } else {
                    let cmd = if kind == NO {
                        SteamAct(target)
                    } else {
                        SteamSheet(target, label, kind)
                    };
                    let on = self.zone(r, cmd);
                    let (back, ink) = if on { (FOCUS, INK) } else { (CONTROL, LIGHT) };
                    p.round(r, back, 2);
                    p.put(r, 13, ink, true, Align::Center, word);
                }
            }
            Head(_) | Cols(_) | Note(_) | Full(_) | Hint(_) => {}
        }
    }
    fn steam_drag_key(&self) -> Option<&'static str> {
        self.steam_drag.as_ref().map(|d| d.key)
    }
}

#[test]
fn a_rows_value_comes_from_steams_key() {
    let row = |k: &str, v: &str| Row {
        key: k.into(),
        detail: v.into(),
        ..Default::default()
    };
    let values = [
        row("enable_overlay", "1"),
        row("voice_speaker_output_gain", "0.5"),
        row("controller_chat_radial_menu_option_2", "gg"),
        row("overlay_fps_counter_corner", "5"),
        row("overlay_fps_counter_detail_level", "3"),
        row("disable_all_toasts", "0"),
        row("disable_toasts_in_game", "1"),
        row("download_region", "14"),
        row(
            "@regions",
            "[{\"id\":14,\"label\":\"Vienna\"},{\"id\":2,\"label\":\"London\"}]",
        ),
    ];
    assert_eq!(get(&values, "enable_overlay"), Some("1"));
    assert_eq!(get(&values, "voice_speaker_output_gain"), Some("0.5"));
    assert_eq!(
        get(&values, "controller_chat_radial_menu_option_2"),
        Some("gg")
    );
    assert_eq!(get(&values, "run_at_startup"), None);
    assert_eq!(
        option_label("overlay_fps_counter_corner", &values, Some("5")),
        "Top-center"
    );
    assert_eq!(
        option_label("overlay_fps_counter_corner", &values, Some("0")),
        "Off"
    );
    assert_eq!(
        option_label("overlay_fps_counter_detail_level", &values, Some("3")),
        "FPS Details, CPU & GPU Utilization"
    );
    assert_eq!(
        option_label("_toasts", &values, Some("01")),
        "When I'm not in-game"
    );
    assert_eq!(
        option_label("download_region", &values, Some("14")),
        "Vienna"
    );
    assert_eq!(
        option_label("download_region", &values, Some("99")),
        "Vienna"
    );
    assert_eq!(
        option_label("server_ping_rate", &values, Some("0")),
        "Automatic (?)"
    );
}
#[test]
fn rows_wait_on_what_steam_holds() {
    let row = |k: &str, v: &str| Row {
        key: k.into(),
        detail: v.into(),
        ..Default::default()
    };
    let field = |values: &[Row]| {
        shown(11, values)
            .iter()
            .any(|r| matches!(r, Field(_, "download_throttle_rate", ..)))
    };
    assert!(!field(&[row("download_throttle_rate", "0")]));
    assert!(field(&[row("download_throttle_rate", "1000")]));
    let perf = |values: &[Row], key: &str| {
        shown(13, values).iter().any(|r| match r {
            Slider(_, _, k, ..) | Menu(_, _, k, ..) => *k == key,
            _ => false,
        })
    };
    assert!(!perf(
        &[row("overlay_fps_counter_corner", "0")],
        "overlay_fps_counter_scale_factor"
    ));
    assert!(perf(
        &[row("overlay_fps_counter_corner", "1")],
        "overlay_fps_counter_scale_factor"
    ));
    assert!(!perf(
        &[row("overlay_fps_counter_corner", "0")],
        "overlay_fps_counter_detail_level"
    ));
    assert!(perf(
        &[row("overlay_fps_counter_corner", "0")],
        "steam_networking_share_ip"
    ));
}
#[test]
fn every_one_of_steams_pages_but_storage_has_its_rows() {
    for page in [5, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21] {
        assert!(!rows(page).is_empty(), "page {page}");
    }
}
