//! Steam's own settings pages, which the panel shows but does not change: their sections and rows, in Steam's words
//! (read from its web dashboard, 2026-12-14). A control whose value Steam's client gives (q1-ui settings) shows it;
//! the others are empty. All are drawn dim, as Steam draws what cannot be worked.
use super::*;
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
    /// A card with its name, a note under it and a bar of choices, of which one is chosen.
    Bar(&'static str, &'static str, &'static [&'static str]),
    /// A heading with the names of its two columns of switches at the right.
    Cols(&'static str),
    /// A row with two switches: show a toast, play a sound.
    Two(&'static str),
    /// A card with a slider across it and the words at its two ends.
    Wide(&'static str, &'static str),
    /// A name with its value as plain text at the right, no control.
    Info(&'static str, &'static str),
    /// A line of small text under a heading.
    Note(&'static str),
}
use Item::{Bar, Button, Cols, Field, Head, Info, Menu, Note, Radio, Slider, Switch, Two, Wide};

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
/// Steam's quick chat options as they come.
const QUICK: [&str; 8] = ["Yo!!", "Yes", "No", "Want to play?", "Need a few min", "Ready up", "Invite me", "Can't pause right now"];

/// By the page's place in Steam's list (settings.rs).
fn rows(page: u8) -> &'static [Item] {
    match page {
        // 2026-12-15, after Pier's screenshots of the web copy's Settings (rows in its order and words)
        5 => &[
            Menu("Voice Input Device", ""),
            Button("", "", "Start Microphone Test"),
            Menu("Voice Output Device", ""),
            Slider("Input volume/gain", "(My microphone)"),
            Slider("Output volume/gain", "(My friends)"),
            Bar("Voice Transmission Type", "", &["Open Microphone", "Push-to-Talk", "Push-to-Mute"]),
            Button("Mute toggle hotkey assigned as", "", "None"),
            Switch("Play a short sound on microphone toggle", ""),
            Bar(
                "Voice Transmission Threshold",
                "When your microphone is on, we won't transmit noise below this threshold:",
                &["Off", "Medium (Recommended)", "High"],
            ),
            Head("Advanced Settings"),
            Note("(These are microphone settings handled by your platform or browser.)"),
            Switch("Echo cancellation", ""),
            Switch("Noise cancellation", ""),
            Switch("Automatic volume/gain control", ""),
            Button("Copy Voice Logs To Clipboard", "", "Copy"),
        ],
        7 => &[
            Menu("Current Keyboard Theme", "Go to your Account Profile to claim your free keyboard themes!"),
            Button("Find More Keyboard Themes", "Use your Steam Points to acquire more Keyboard Themes to customize your Steam experience.", "Visit the Points Shop"),
            Menu("Haptics", ""),
            Menu("Initial Location (Desktop)", ""),
            Menu("Initial Location (Overlay)", ""),
            Head("Active Keyboards"),
            Button("Select Available Keyboards", "", "Edit"),
            Info("English QWERTY", "Current Layout"),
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
        8 => &[Wide("UI Scale", "SMALLER TEXT|LARGER TEXT")],
        9 => &[
            Menu("Show Notification Toasts...", "Notifications will be displayed as they arrive. You can customize individual types below."),
            Switch("Play a sound when a notification toast is displayed", ""),
            Cols("Client Notifications"),
            Two("When I unlock an achievement"),
            Two("When I connect or disconnect a controller"),
            Two("When a controller's battery is low"),
            Two("On wake when multiple users are signed in"),
            Cols("Friend Notifications"),
            Two("When a friend joins a game"),
            Two("When a friend comes online"),
            Two("When I receive a direct chat message"),
            Two("When I receive a chat room notification"),
            Bar("Flash window when I receive a chat message:", "", &["Always", "Only when minimized", "Never"]),
            Head("Store News"),
            Menu("A seasonal promotion is beginning", ""),
            Head("Personal Activity"),
            Menu("A developer on Steam sends a review copy of a game or application to a Steam Curator group that I'm a part of", ""),
            Menu("I receive Steam Community Awards", ""),
            Menu("My annual Steam Replay is now available", ""),
            Head("Wishlist Activity"),
            Menu("A discount is applied to an item on my wishlist", ""),
            Menu("An item on my wishlist has released (including full release or Early Access), or has transitioned from Early Access to full release", ""),
            Menu("A demo for an item on my wishlist has released", ""),
            Head("Developer / Game News"),
            Menu("A publisher or developer I followed has released (including full release or Early Access), or has transitioned from Early Access to full release", ""),
            Menu("A publisher or developer I followed has released a demo", ""),
            Menu("Game-specific event notifications", ""),
            Menu("A season pass I own ships new content", ""),
            Menu("A game I follow has shipped new content from their roadmap", ""),
            Head("Email Opt-out"),
            Switch("Opt out from all email marketing communications", "You will still receive purchase receipts, Steam Guard access codes, and other account-related notifications."),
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
        (7, _) => {
            let n: u8 = name.strip_prefix("Option ")?.parse().ok()?;
            return text(&format!("controller_chat_radial_menu_option_{}", n.checked_sub(1)?));
        }
        // Steam's own slider for it goes from 0.5 to 2
        (8, "UI Scale") => {
            let scale = get("accessibility_desktop_ui_scale")?.parse::<f32>().ok()?;
            return Some(Now::At(((scale - 0.5) / 1.5).clamp(0., 1.)));
        }
        (9, "Show Notification Toasts...") => {
            let (all, game) = (get("disable_all_toasts")?, get("disable_toasts_in_game")?);
            // Steam's words for its three choices
            let word = if all == "1" { "Never" } else if game == "1" { "When I'm not in-game" } else { "Anytime" };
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
            // kept in kilobits a second; Steam shows bytes unless rates are asked for in bits
            let kbit = get("download_throttle_rate")?.parse::<u64>().ok()?;
            let rate = match get("download_rate_bits_per_s") {
                _ if kbit == 0 => "No limit".into(),
                Some("1") => format!("{kbit} Kbit/s"),
                _ => format!("{} KB/s", kbit / 8),
            };
            return Some(Now::Text(rate));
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
            // 0 is off; which corner the others are is not known
            let word = if get("overlay_fps_counter_corner")? == "0" { "Off" } else { "On" };
            return Some(Now::Text(word.into()));
        }
        (13, "When a screenshot is taken, display a notification") => "enable_screenshot_notification",
        (13, "When a screenshot is taken, play a sound") => "enable_screenshot_sound",
        (13, "Save an external copy of my screenshots") => "save_uncompressed_screenshots",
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
        Head(_) | Cols(_) => 48,
        Note(_) => 28,
        Switch(_, "") | Radio(_, "") | Two(_) | Info(..) => 50,
        Bar(_, "", _) => 94,
        Bar(..) => 124,
        Wide(..) => 98,
        Button("", ..) => 70,
        _ => 70,
    }
}

impl Panel {
    /// The page of Steam's at this place in its list.
    pub(super) fn steams_own(&mut self, p: &Pen, page: u8) {
        let rows = rows(page);
        let lead = 0; // the web copy's pages have no card saying where they are changed
        let height = lead + rows.iter().map(|&r| tall(r)).sum::<i32>() + 8;
        let area = Rect(X, TOP + 38, WIDE, SURFACE - TOP - 38);
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        self.with_clip(p, Rect(X - 4, area.1, WIDE + 8, area.3), |this| {
            let mut y = area.1 - scroll;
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
        // Steam dims a control it cannot work to 40 %.
        let (dim, ink) = (mix(RAISED, CONTROL, 0.4), mix(RAISED, 0xffffff, 0.4));
        let lit = mix(RAISED, BLUE, 0.6);
        let right = RIGHT - 12;
        match row {
            Head(name) => return p.medium(Rect(X, y + 12, WIDE, 36), 15, 0xdcdedf, name),
            Cols(name) => {
                p.medium(Rect(X, y + 12, WIDE, 36), 15, 0xdcdedf, name);
                for (cx, word) in [(right - 146, "SHOW TOAST"), (right - 24, "PLAY SOUND")] {
                    p.spaced(Rect(cx - 60, y + 22, 120, 16), 9, 0xdcdedf, 0.4, Align::Center, word);
                }
                return;
            }
            Note(text) => {
                p.label(Rect(X, y + 2, WIDE, 20), 12, 0xdcdedf, text);
                return;
            }
            _ => {}
        }
        let h = tall(row) - 6;
        p.round(Rect(X, y, WIDE, h), RAISED, 2);
        let (name, what) = match row {
            Switch(n, w) | Menu(n, w) | Button(n, w, _) | Slider(n, w) | Radio(n, w) | Bar(n, w, _) | Wide(n, w) => (n, w),
            Field(n) | Two(n) | Info(n, _) => (n, ""),
            Head(_) | Cols(_) | Note(_) => return,
        };
        let lead = if matches!(row, Radio(..)) { 30 } else { 0 };
        let emailed = EMAILED.contains(&name);
        let name_w = if emailed { right - X - 12 - 170 } else { 380 - lead };
        let bar_card = matches!(row, Bar(..) | Wide(..));
        let name_y = if what.is_empty() && !bar_card { y + (h - 20) / 2 } else { y + 12 };
        if emailed && p.width(13, false, name) > name_w {
            p.wrap(Rect(X + 12, y + 8, name_w, 40), 13, 0xffffff, 18, 2, name);
        } else {
            p.label(Rect(X + 12 + lead, name_y, name_w, 20), 15, 0xffffff, name);
        }
        if !what.is_empty() && !matches!(row, Wide(..)) {
            let w = if bar_card { WIDE - 24 } else { 380 - lead };
            p.label(Rect(X + 12 + lead, y + if bar_card { 34 } else { 36 }, w, 16), 11, 0xb8bcbf, what);
        }
        let mid = y + h / 2;
        let value = now(page, name, &self.rows);
        let on = value == Some(Now::On(true));
        match row {
            Switch(..) => {
                p.round(Rect(right - 38, mid - 10, 38, 20), if on { lit } else { dim }, 10);
                if value.is_some() {
                    p.circle(right - if on { 10 } else { 28 }, mid, 8, ink);
                }
            }
            Two(_) => {
                for (cx, key) in [(right - 146, 0), (right - 24, 1)] {
                    let live = key == 0 && on;
                    p.round(Rect(cx - 19, mid - 10, 38, 20), if live { lit } else { dim }, 10);
                    if value.is_some() {
                        p.circle(cx + if live { 9 } else { -9 }, mid, 8, ink);
                    }
                }
            }
            Radio(..) => {
                p.circle(X + 22, mid, 9, ink);
                p.circle(X + 22, mid, 7, RAISED);
                if on {
                    p.circle(X + 22, mid, 4, lit);
                }
            }
            Slider(..) => {
                p.round(Rect(right - 250, mid - 3, 250, 6), dim, 3);
                if let Some(Now::At(v)) = value {
                    let w = (250. * v) as i32;
                    p.round(Rect(right - 250, mid - 3, w.max(6), 6), lit, 3);
                    p.circle(right - 250 + w.clamp(10, 240), mid, 10, ink);
                }
            }
            Wide(_, ends) => {
                let (from, to) = (X + 12, right);
                p.round(Rect(from, y + 56, to - from, 6), dim, 3);
                let v = match value {
                    Some(Now::At(v)) => v,
                    _ => 0.5,
                };
                let w = ((to - from) as f32 * v) as i32;
                p.round(Rect(from, y + 56, w.max(6), 6), lit, 3);
                p.circle(from + w.clamp(10, to - from - 10), y + 59, 10, ink);
                let (left, far) = ends.split_once('|').unwrap_or((ends, ""));
                p.spaced(Rect(from, y + 74, 200, 14), 9, 0xdcdedf, 0.4, Align::Left, left);
                p.spaced(Rect(to - 200, y + 74, 200, 14), 9, 0xdcdedf, 0.4, Align::Right, far);
            }
            Bar(_, _, options) => {
                let strip = Rect(X + 12, y + h - 46, WIDE - 24, 34);
                p.round(strip, mix(RAISED, 0x000000, 0.12), 2);
                // none is known to be chosen: show Steam's own default, as its page does
                let known = options.iter().position(|o| now(page, o, &self.rows) == Some(Now::On(true)));
                let chosen = known.unwrap_or(if options.len() == 3 && options[1].contains("Recommended") { 1 } else { 0 });
                let w = strip.2 / options.len() as i32;
                for (i, option) in options.iter().enumerate() {
                    let cell = Rect(strip.0 + i as i32 * w, strip.1, w, strip.3);
                    if i == chosen {
                        p.round(Rect(cell.0 + 3, cell.1 + 3, cell.2 - 6, cell.3 - 6), lit, 1);
                    }
                    let ink = if i == chosen { 0xffffff } else { ink };
                    match option.split_once(" (") {
                        Some((a, b)) => {
                            p.put(Rect(cell.0, cell.1 + 2, cell.2, 15), 11, ink, false, Align::Center, a);
                            p.put(Rect(cell.0, cell.1 + 16, cell.2, 15), 11, ink, false, Align::Center, &format!("({b}"));
                        }
                        None => {
                            p.put(cell, 12, ink, false, Align::Center, option);
                        }
                    }
                }
            }
            Info(_, text) => {
                p.put(Rect(right - 300, mid - 10, 300, 20), 14, mix(RAISED, 0xffffff, 0.5), false, Align::Right, text);
            }
            Menu(..) | Field(_) => {
                let small = emailed;
                let r = if small { Rect(right - 160, mid - 18, 160, 36) } else { Rect(right - 250, mid - 20, 250, 40) };
                p.round(r, dim, 2);
                let fallback = match (page, name) {
                    (9, _) if emailed => "Email",
                    (7, "Haptics") => "Medium",
                    (7, "Initial Location (Desktop)" | "Initial Location (Overlay)") => "Center Bottom",
                    (7, "Current Keyboard Theme") => "Default Theme",
                    (5, "Voice Input Device" | "Voice Output Device") => "Default",
                    (9, "Show Notification Toasts...") => "Anytime",
                    (7, _) => name
                        .strip_prefix("Option ")
                        .and_then(|n| n.parse::<usize>().ok())
                        .and_then(|n| QUICK.get(n.wrapping_sub(1)).copied())
                        .unwrap_or("—"),
                    _ => "—",
                };
                let text = match &value {
                    Some(Now::Text(text)) => text.as_str(),
                    _ => fallback,
                };
                p.label(Rect(r.0 + 16, r.1, r.2 - 40, r.3), if small { 12 } else { 15 }, ink, text);
                if matches!(row, Menu(..)) {
                    p.icon(r.right() - 22, mid, Icon::Down, ink, dim);
                }
            }
            Button(label, _, word) => {
                let w = (p.width(13, true, word) + 48).max(160);
                let r = Rect(right - w, mid - 20, w, 40);
                if label.is_empty() {
                    // the microphone test: its level bar runs along the card
                    p.round(Rect(X + 12, mid - 4, r.0 - X - 36, 8), dim, 4);
                }
                p.round(r, dim, 2);
                p.put(r, 13, ink, true, Align::Center, word);
            }
            Head(_) | Cols(_) | Note(_) => {}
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
