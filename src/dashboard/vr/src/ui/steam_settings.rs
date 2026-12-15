//! Steam's own settings pages, which the panel shows but does not change: their sections and rows, in Steam's words
//! (read from its web dashboard, 2026-12-14). A control whose value Steam's client gives (q1-ui settings) shows it;
//! the others are empty. All are drawn dim, as Steam draws what cannot be worked.
use super::*;
use kit::Look;
use settings::{TOP, WIDE, X};

#[derive(Clone, Copy)]
enum Item {
    /// A section's heading.
    Head(&'static str),
    Switch(&'static str, &'static str),
    Menu(&'static str, &'static str),
    /// Name, what it does, the button's word.
    Button(&'static str, &'static str, &'static str),
    Slider(&'static str, &'static str),
    /// One of a group of which one is chosen.
    Radio(&'static str, &'static str),
    /// A line of text the user types.
    Field(&'static str),
}
use Item::{Button, Field, Head, Menu, Radio, Slider, Switch};

/// By the page's place in Steam's list (settings.rs).
fn rows(page: u8) -> &'static [Item] {
    match page {
        5 => &[
            Menu("Input Device", ""),
            Button("Start Microphone Test", "", "Start"),
            Menu("Voice Output Device", ""),
            Slider("Input volume/gain", "My microphone"),
            Slider("Output volume/gain", "My friends"),
            Head("Voice Transmission Type"),
            Radio("Open Microphone", ""),
            Radio("Push-to-Talk", ""),
            Radio("Push-to-Mute", ""),
            Button("Mute toggle hotkey", "", "Set"),
            Switch("Play a short sound on microphone toggle", ""),
            Head("Voice Transmission Threshold"),
            Radio("Off", ""),
            Radio("Medium (Recommended)", ""),
            Radio("High", ""),
            Button("Advanced Options", "", "Show"),
        ],
        7 => &[
            Menu("Current Keyboard Theme", ""),
            Button("Find More Keyboard Themes", "Use your Steam Points", "Visit"),
            Menu("Haptics", ""),
            Menu("Initial Location (Desktop)", ""),
            Menu("Initial Location (Overlay)", ""),
            Button("Active Keyboards", "Select Available Keyboards", "Edit"),
            Head("Quick Chat Options"),
            Field("Option 1"),
            Field("Option 2"),
            Field("Option 3"),
            Field("Option 4"),
            Field("Option 5"),
            Field("Option 6"),
            Field("Option 7"),
            Field("Option 8"),
        ],
        8 => &[Slider("UI Scale", "Smaller text / Larger text")],
        9 => &[
            Menu("Show Notification Toasts", "You can customize individual types below"),
            Switch("Play a sound when a notification toast is displayed", ""),
            Head("Client Notifications"),
            Switch("When I unlock an achievement", ""),
            Switch("When I connect or disconnect a controller", ""),
            Switch("When a controller's battery is low", ""),
            Switch("On wake when multiple users are signed in", ""),
            Head("Friend Notifications"),
            Switch("When a friend joins a game", ""),
            Switch("When a friend comes online", ""),
            Switch("When I receive a direct chat message", ""),
            Switch("When I receive a chat room notification", ""),
            Head("Flash window when I receive a chat message"),
            Radio("Always", ""),
            Radio("Only when minimized", ""),
            Radio("Never", ""),
            Head("Store News"),
            Menu("A seasonal promotion is beginning", ""),
            Head("Personal Activity"),
            Menu("I receive Steam Community Awards", ""),
            Menu("My annual Steam Replay is now available", ""),
            Head("Wishlist Activity"),
            Menu("A discount is applied to a wishlist item", ""),
            Menu("A wishlist item has released", ""),
            Menu("A demo for a wishlist item has released", ""),
            Head("Email Opt-out"),
            Switch("Opt out from all email marketing", "You will still receive purchase receipts and codes"),
        ],
        10 => &[
            Switch("Append nicknames to friends' names", ""),
            Switch("Group friends together by game", ""),
            Switch("Hide offline friends in custom categories", ""),
            Switch("Hide categorized friends in Online/Offline Friends", ""),
            Switch("Ignore 'Away' status when sorting friends", ""),
            Switch("Sign in to friends when Steam starts", ""),
            Switch("Enable Animated Avatars & Avatar Frames", "In your Friends List and Chat"),
            Switch("Compact friends list & chat view", ""),
            Switch("Compact favorite friends area", ""),
            Head("Chat"),
            Switch("Dock chats to the friends list", ""),
            Switch("Open a new window for new chats", "Rather than a tab"),
            Switch("Don't embed images and other media in-line", ""),
            Switch("Remember my open chats", "Restores the tabs that were open"),
            Switch("Disable spellcheck in chat message entry", ""),
            Switch("Disable animated room effects", ""),
            Button("Chat Filtering", "", "Manage"),
            Head("Chat Font Size"),
            Radio("Small", ""),
            Radio("Default", ""),
            Radio("Large", ""),
        ],
        11 => &[
            Menu("Download region", ""),
            Menu("Limit download speed", ""),
            Switch("Display download rates in bits per second", ""),
            Head("Game Updates"),
            Menu("Game update timing", ""),
            Switch("Allow downloads during gameplay", "Can severely impact game performance"),
            Switch("Throttle downloads while streaming", "Keeps Steam Remote Play smooth"),
            Head("Game File Transfer over Local Network"),
            Menu("Allow transfers from this device to", ""),
        ],
        12 => &[
            Head("Screenshot Management"),
            Switch("Open the Screenshot Manager after closing a game", "If screenshots were taken"),
        ],
        13 => &[
            Head("The Steam Overlay"),
            Switch("Enable the Steam Overlay while in-game", ""),
            Switch("Show toolbar as list view", ""),
            Switch("Restore my previous browser tabs", "When starting a game"),
            Switch("Use the Big Picture Overlay with a controller", ""),
            Switch("Scale Overlay text and icons", "To match monitor settings"),
            Button("Overlay shortcut key(s)", "", "Set"),
            Field("Web browser home page"),
            Button("Delete Web Browser Data", "Cached files, cookies and history", "Delete"),
            Button("Toolbar Preferences", "", "Open"),
            Head("Overlay Performance Monitor"),
            Menu("Show performance monitor", ""),
            Button("Toggle performance monitor key(s)", "", "Set"),
            Head("Screenshots"),
            Button("Take a screenshot", "", "Set"),
            Switch("When a screenshot is taken, display a notification", ""),
            Switch("When a screenshot is taken, play a sound", ""),
            Switch("Save an external copy of my screenshots", ""),
            Head("More"),
            Menu("Server browser pings/minute", "Lower it if game servers give connection problems"),
            Menu("Steam Networking", "Share my IP address for a faster connection"),
        ],
        14 => &[Button("Steam Families", "Library sharing and parental controls", "Create or Join")],
        16 => &[
            Head("Steam In-Game Voice Settings"),
            Button("Microphone", "", "Select Device"),
            Button("Start Microphone Test", "", "Start"),
            Slider("Input volume/gain", "My microphone"),
            Slider("Output volume/gain", "My friends"),
        ],
        17 => &[
            Radio("Recording Off", "Steam will not record your gameplay"),
            Radio("Record in Background", "Steam records when you start playing"),
            Radio("Record Manually", "Only after you press the bound key"),
            Button("Learn More about Game Recording", "", "View FAQ"),
        ],
        18 => &[
            Switch("Big Art Mode", "Highlights the chosen recent game's background art"),
            Switch("Show personalized store content on my Home", ""),
            Head("What's New Settings"),
            Switch("Only show product updates in What's New", ""),
        ],
        19 => &[
            Head("Activate a product on Steam"),
            Button("Add to Library", "Use a product code or CD Key to add a game", "Add game"),
        ],
        20 => &[
            Button("Mature Content", "On the Store and Community", "Manage"),
            Button("Exclude from My Store", "Product types, tags and titles", "Manage"),
            Button("Discovery Queue Content", "Exclude some products", "Manage"),
            Button("New On Steam Queue Content", "Exclude some products", "Manage"),
            Button("Platform Preference", "Hide games you can't play", "Manage"),
            Button("Steam Deck Feedback", "Steam may ask how games play on the Deck", "Manage"),
            Button("Live Broadcasts", "Developer broadcasts on store pages", "Manage"),
        ],
        21 => &[
            Switch("Scale text and icons to match monitor settings", "Requires restart"),
            Switch("Run Steam when my computer starts", ""),
            Switch("Start Steam in Big Picture Mode", ""),
            Switch("Ask which account to use each time Steam starts", ""),
            Switch("Notify me about additions or changes to my games", ""),
            Head("Advanced"),
            Switch("Enable smooth scrolling in web views", "Requires restart"),
            Switch("Enable GPU accelerated rendering in web views", "Requires restart"),
            Switch("Enable hardware video decoding, if supported", "Requires restart"),
        ],
        // Storage (2) lists drives, which only Steam knows.
        _ => &[],
    }
}

/// What a control shows.
#[derive(Debug, PartialEq)]
enum Now {
    On(bool),
    /// a slider, 0 to 1
    At(f32),
    Text(String),
}

/// The value of the row of this name on this page, from what Steam's client holds under its own keys.
fn now(page: u8, name: &str, values: &[Row]) -> Option<Now> {
    let get = |key: &str| values.iter().find(|r| r.key == key).map(|r| r.detail.as_str());
    let flag = |key: &str| get(key).map(|v| Now::On(v == "1"));
    let level = |key: &str| get(key)?.parse::<f32>().ok().map(|v| Now::At(v.clamp(0., 1.)));
    let is = |key: &str, want: &str| get(key).map(|v| Now::On(v == want));
    let text = |key: &str| get(key).filter(|v| !v.is_empty()).map(|v| Now::Text(v.into()));
    let key = match (page, name) {
        (5, "Input Device") => return text("voice_mic_device_name"),
        (5 | 16, "Input volume/gain") => return level("voice_mic_input_gain"),
        (5 | 16, "Output volume/gain") => return level("voice_speaker_output_gain"),
        (5, "Open Microphone") => return is("voice_push_to_talk_setting", "0"),
        (5, "Push-to-Talk") => return is("voice_push_to_talk_setting", "1"),
        (5, "Push-to-Mute") => return is("voice_push_to_talk_setting", "2"),
        (7, _) => {
            let n: u8 = name.strip_prefix("Option ")?.parse().ok()?;
            return text(&format!("controller_chat_radial_menu_option_{}", n.checked_sub(1)?));
        }
        (8, "UI Scale") => return level("accessibility_desktop_ui_scale"),
        (9, "Show Notification Toasts") => {
            let (all, game) = (get("disable_all_toasts")?, get("disable_toasts_in_game")?);
            let word = if all == "1" { "Never" } else if game == "1" { "Outside games" } else { "Always" };
            return Some(Now::Text(word.into()));
        }
        (9, "Play a sound when a notification toast is displayed") => "play_sound_on_toast",
        (9, "When I unlock an achievement") => "achievement_notification_toast",
        (9, "When I connect or disconnect a controller") => "controllerconnect_notification_toast",
        (9, "When a controller's battery is low") => "controller_low_battery_notification_toast",
        (9, "On wake when multiple users are signed in") => "logged_in_as_user_notification_toast",
        (9, "When a friend joins a game") => "bNotifications_ShowIngame",
        (9, "When a friend comes online") => "bNotifications_ShowOnline",
        (9, "When I receive a direct chat message") => "bNotifications_ShowMessage",
        (9, "When I receive a chat room notification") => "bNotifications_ShowChatRoomNotification",
        (9, "Always") => return is("nChatFlashMode", "0"),
        (9, "Only when minimized") => return is("nChatFlashMode", "1"),
        (9, "Never") => return is("nChatFlashMode", "2"),
        (10, "Group friends together by game") => "bCategorizeInGameFriendsByGame",
        (10, "Hide offline friends in custom categories") => "bHideOfflineFriendsInTagGroups",
        (10, "Hide categorized friends in Online/Offline Friends") => "bHideCategorizedFriends",
        (10, "Sign in to friends when Steam starts") => "bSignIntoFriends",
        (10, "Enable Animated Avatars & Avatar Frames") => "bAnimatedAvatars",
        (10, "Compact friends list & chat view") => "bCompactFriendsList",
        (10, "Compact favorite friends area") => "bCompactQuickAccess",
        (10, "Open a new window for new chats") => "bAlwaysNewChatWindow",
        (10, "Don't embed images and other media in-line") => "bDisableEmbedInlining",
        (10, "Remember my open chats") => "bRememberOpenChats",
        (10, "Disable spellcheck in chat message entry") => "bDisableSpellcheck",
        (10, "Disable animated room effects") => "bDisableRoomEffects",
        (10, "Small") => return is("nChatFontSize", "1"),
        (10, "Default") => return is("nChatFontSize", "2"),
        (10, "Large") => return is("nChatFontSize", "3"),
        (11, "Limit download speed") => {
            let kbps = get("download_throttle_rate")?;
            return Some(Now::Text(if kbps == "0" { "No limit".into() } else { format!("{kbps} KB/s") }));
        }
        (11, "Display download rates in bits per second") => "download_rate_bits_per_s",
        (11, "Allow downloads during gameplay") => "download_while_app_running",
        (11, "Throttle downloads while streaming") => "download_throttle_while_streaming",
        (12, "Open the Screenshot Manager after closing a game") => "show_screenshot_manager",
        (13, "Enable the Steam Overlay while in-game") => "enable_overlay",
        (13, "Show toolbar as list view") => "overlay_toolbar_list_view",
        (13, "Restore my previous browser tabs") => "overlay_restore_browser_tabs",
        (13, "Use the Big Picture Overlay with a controller") => "always_use_gamepadui_overlay",
        (13, "Scale Overlay text and icons") => "overlay_scale_interface",
        (13, "Web browser home page") => return text("web_browser_home"),
        (13, "Show performance monitor") => {
            let word = match get("overlay_fps_counter_corner")? {
                "0" => "Off",
                "1" => "Top left",
                "2" => "Top right",
                "3" => "Bottom right",
                "4" => "Bottom left",
                _ => return None,
            };
            return Some(Now::Text(word.into()));
        }
        (13, "When a screenshot is taken, display a notification") => "enable_screenshot_notification",
        (13, "When a screenshot is taken, play a sound") => "enable_screenshot_sound",
        (13, "Save an external copy of my screenshots") => "save_uncompressed_screenshots",
        (17, "Recording Off") => return is("gamerecording_background_mode", "0"),
        (17, "Record in Background") => return is("gamerecording_background_mode", "1"),
        (17, "Record Manually") => return is("gamerecording_background_mode", "2"),
        (18, "Big Art Mode") => "library_home_big_art",
        (18, "Show personalized store content on my Home") => "show_store_content_on_home",
        (18, "Only show product updates in What's New") => "library_whats_new_show_only_product_updates",
        (21, "Scale text and icons to match monitor settings") => "enable_dpi_scaling",
        (21, "Run Steam when my computer starts") => "run_at_startup",
        (21, "Start Steam in Big Picture Mode") => "start_in_big_picture_mode",
        (21, "Ask which account to use each time Steam starts") => "always_show_user_chooser",
        (21, "Notify me about additions or changes to my games") => "enable_marketing_messages",
        (21, "Enable smooth scrolling in web views") => "smooth_scroll_webviews",
        (21, "Enable GPU accelerated rendering in web views") => "enable_gpu_accelerated_webviews",
        (21, "Enable hardware video decoding, if supported") => "enable_hardware_video_decoding",
        _ => return None,
    };
    flag(key)
}

/// A heading takes 48 px; a card 64, or 44 when it is one line with a small control, and 6 under it.
fn tall(row: Item) -> i32 {
    match row {
        Head(_) => 48,
        Switch(_, "") | Radio(_, "") => 50,
        _ => 70,
    }
}

impl Panel {
    /// The page of Steam's at this place in its list.
    pub(super) fn steams_own(&mut self, p: &Pen, page: u8) {
        let rows = rows(page);
        let lead = 70; // the card that says where these are changed
        let height = lead + rows.iter().map(|&r| tall(r)).sum::<i32>() + 8;
        let area = Rect(X, TOP + 38, WIDE, SURFACE - TOP - 38);
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        self.with_clip(p, Rect(X - 4, area.1, WIDE + 8, area.3), |this| {
            let mut y = area.1 - scroll;
            this.setting(p, y, "These are Steam's settings, as they are now", "Change them in Steam's own dashboard");
            if this.steam {
                let r = Rect(RIGHT - 154, y + 12, 142, 40);
                this.button(p, r, Look::Plain, Some(Icon::Steam), "Open", Steam);
            }
            y += lead;
            for &row in rows {
                if y + tall(row) > area.1 && y < area.bottom() {
                    this.unread(p, page, row, y);
                }
                y += tall(row);
            }
        });
        p.scrollbar(Rect(RIGHT + 5, area.1, 4, area.3 - 12), self.scroll, self.scroll_max);
    }
    /// One row and its control, showing its value when Steam gives it; nothing can be pressed.
    fn unread(&self, p: &Pen, page: u8, row: Item, y: i32) {
        if let Head(name) = row {
            return p.medium(Rect(X, y + 12, WIDE, 36), 15, 0xdcdedf, name);
        }
        let h = tall(row) - 6;
        p.round(Rect(X, y, WIDE, h), RAISED, 2);
        let (name, what) = match row {
            Switch(n, w) | Menu(n, w) | Button(n, w, _) | Slider(n, w) | Radio(n, w) => (n, w),
            Field(n) => (n, ""),
            Head(_) => return,
        };
        let lead = if matches!(row, Radio(..)) { 30 } else { 0 };
        let name_y = if what.is_empty() { y + (h - 20) / 2 } else { y + 12 };
        p.label(Rect(X + 12 + lead, name_y, 380 - lead, 20), 15, 0xffffff, name);
        if !what.is_empty() {
            p.label(Rect(X + 12 + lead, y + 36, 380 - lead, 16), 11, 0xb8bcbf, what);
        }
        // Steam dims a control it cannot work to 40 %.
        let (dim, ink) = (mix(RAISED, CONTROL, 0.4), mix(RAISED, 0xffffff, 0.4));
        let right = RIGHT - 12;
        let mid = y + h / 2;
        let value = now(page, name, &self.rows);
        let on = value == Some(Now::On(true));
        match row {
            Switch(..) => {
                p.round(Rect(right - 38, mid - 10, 38, 20), if on { mix(RAISED, BLUE, 0.6) } else { dim }, 10);
                if value.is_some() {
                    p.circle(right - if on { 10 } else { 28 }, mid, 8, ink);
                }
            }
            Radio(..) => {
                p.circle(X + 22, mid, 9, ink);
                p.circle(X + 22, mid, 7, RAISED);
                if on {
                    p.circle(X + 22, mid, 4, mix(RAISED, BLUE, 0.6));
                }
            }
            Slider(..) => {
                p.round(Rect(right - 250, mid - 3, 250, 6), dim, 3);
                if let Some(Now::At(v)) = value {
                    let w = (250. * v) as i32;
                    p.round(Rect(right - 250, mid - 3, w.max(6), 6), mix(RAISED, BLUE, 0.6), 3);
                    p.circle(right - 250 + w.clamp(10, 240), mid, 10, ink);
                }
            }
            Menu(..) | Field(_) => {
                let r = Rect(right - 250, mid - 20, 250, 40);
                p.round(r, dim, 2);
                let text = match &value {
                    Some(Now::Text(text)) => text.as_str(),
                    _ => "—",
                };
                p.label(Rect(r.0 + 16, r.1, 190, r.3), 15, ink, text);
                if matches!(row, Menu(..)) {
                    p.icon(r.right() - 22, mid, Icon::Down, ink, dim);
                }
            }
            Button(_, _, word) => {
                let r = Rect(right - 160, mid - 20, 160, 40);
                p.round(r, dim, 2);
                p.put(r, 13, ink, true, Align::Center, word);
            }
            Head(_) => {}
        }
    }
}

#[test]
fn a_rows_value_comes_from_steams_key() {
    let row = |k: &str, v: &str| Row { key: k.into(), detail: v.into(), ..Default::default() };
    let values =
        [row("enable_overlay", "1"), row("voice_speaker_output_gain", "0.5"), row("controller_chat_radial_menu_option_2", "gg")];
    assert_eq!(now(13, "Enable the Steam Overlay while in-game", &values), Some(Now::On(true)));
    assert_eq!(now(5, "Output volume/gain", &values), Some(Now::At(0.5)));
    assert_eq!(now(7, "Option 3", &values), Some(Now::Text("gg".into())));
    assert_eq!(now(21, "Run Steam when my computer starts", &values), None);
}
#[test]
fn every_one_of_steams_pages_but_storage_has_its_rows() {
    for page in [5, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21] {
        assert!(!rows(page).is_empty(), "page {page}");
    }
}
