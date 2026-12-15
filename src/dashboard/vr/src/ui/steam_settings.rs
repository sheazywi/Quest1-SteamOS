//! Steam's own settings pages, which the panel shows but does not change: their sections and rows, in Steam's words
//! (read from its web dashboard, 2026-12-14). A control whose value Steam's client gives (q1-ui settings) shows it;
//! the others are empty. All are drawn dim, as Steam draws what cannot be worked.
use super::*;
use settings::{TOP, WIDE, X};

#[derive(Clone, Copy)]
pub(super) enum Item {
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
    /// A button across the page, with no card.
    Full(&'static str),
    /// A card with a name and a button across it.
    Pick(&'static str, &'static str),
    /// A card with an info mark and a line of text.
    Hint(&'static str),
    /// A switch whose card shows an example: Steam's "Nickname" chip.
    Sample(&'static str),
}
use Item::{Bar, Button, Cols, Field, Full, Head, Hint, Info, Menu, Note, Pick, Radio, Sample, Slider, Switch, Two, Wide};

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
            Sample("Append nicknames to friends' names"),
            Switch("Group friends together by game", ""),
            Switch("Hide offline friends in custom categories", ""),
            Switch("Hide categorized friends in Online/Offline Friends", ""),
            Switch("Ignore 'Away' status when sorting friends", ""),
            Switch("Sign in to friends when Steam Client starts", ""),
            Switch("Enable Animated Avatars & Animated Avatar Frames in your Friends List and Chat", ""),
            Switch("Compact friends list & chat view", ""),
            Switch("Compact favorite friends area", ""),
            Head("Chat"),
            Switch("Dock chats to the friends list", ""),
            Switch("Open a new window for new chats (rather than a tab)", ""),
            Switch("Don't embed images and other media in-line", ""),
            Switch("Remember my open chats", "Restores tabs for chats that were previously open when you launch Steam. This option does not apply if Steam starts when your computer starts."),
            Switch("Disable spellcheck in chat message entry", ""),
            Switch("Disable animated room effects", ""),
            Button("Chat Filtering", "", "Manage"),
            Bar("Chat Font Size", "", &["Small", "Default", "Large"]),
        ],
        11 => &[
            Menu("Download region", ""),
            Switch("Limit download speed", ""),
            Switch("Display download rates in bits per second", ""),
            Head("Game Updates"),
            Menu("Game update timing", "To set exceptions for individual games (for example: The Witcher 3: Wild Hunt \u{2014} Remastered), go to your Library > Game > Properties (from the gear icon.)"),
            Switch("Allow downloads during gameplay", "If this is enabled, Steam may initiate or continue downloading updates while you have a game or other Steam application running. You can also override this on a per-game basis in your library. Please note - downloading during gameplay can severely impact game performance on this device."),
            Switch("Throttle downloads while streaming", "If this is enabled, Steam will limit download speed to maintain a high quality Steam Remote Play experience."),
            Switch("Game File Transfer over Local Network", "If this is enabled, Steam allows to transfer game files from other PCs on your local network, reducing your Internet traffic while downloading or updating a game"),
            Menu("Allow transfers from this device to", ""),
        ],
        12 => &[Switch("Screenshot Management", "Open the Screenshot Manager after closing a game if screenshots were taken")],
        13 => &[
            Head("The Steam Overlay"),
            Switch("Enable the Steam Overlay while in-game", ""),
            Switch("Show toolbar as list view", ""),
            Switch("Restore my previous browser tabs when starting a game", ""),
            Switch("Use the Big Picture Overlay when using a controller", ""),
            Switch("Scale Steam Overlay text and icons to match monitor settings", ""),
            Button("Overlay shortcut key(s)", "", "Shift+Tab"),
            Field("Web browser home page"),
            Button("Delete Web Browser Data", "Delete all Steam browser cached files, cookies, and history?", "Delete"),
            Button("Toolbar Preferences", "", "Toolbar Preferences"),
            Head("Overlay Performance Monitor"),
            Note("The In-Game overlay is designed to help you understand your game and PC performance. It can render a variety of game and hardware performance information over a running game. Learn about the performance monitor numbers here."),
            Menu("Show performance monitor", ""),
            Button("Toggle performance monitor key(s)", "", "F9"),
            Head("Screenshots"),
            Button("Take a screenshot", "", "F7"),
            Switch("When a screenshot is taken, display a notification", ""),
            Switch("When a screenshot is taken, play a sound", ""),
            Switch("Save an external copy of my screenshots", ""),
            Head("More"),
            Menu("Server browser pings/minute", "Connection problems while browsing game servers? Try lowering this value."),
            Menu("Steam Networking", "Allow games using Steam Networking to share my IP address for a faster connection"),
        ],
        14 => &[
            Note("Use the Steam Families feature to enable library sharing, parental controls, and purchase requests for your family."),
            Full("Create or Join a Steam Family"),
        ],
        16 => &[
            Head("Steam In-Game Voice Settings"),
            Pick("Current Mic Name", "Select Device"),
            Button("", "", "Start Microphone Test"),
            Slider("Input volume/gain", "(My microphone)"),
            Slider("Output volume/gain", "(My friends)"),
        ],
        17 => &[
            Note("Select your recording mode:"),
            Radio("Recording Off", "Steam will not record your gameplay."),
            Radio("Record in Background", "Steam will automatically record your gameplay when you start playing, so you don't miss those unexpected moments."),
            Radio("Record Manually", "Steam will record video only after you press the bound key below."),
            Button("Learn More about Game Recording", "", "View FAQ"),
        ],
        18 => &[
            Switch("Big Art Mode", "Turns on an alternate layout for the home screen that highlights background art for the selected title in Recent Games."),
            Switch("Show personalized store content on my Home", ""),
            Head("What's New Settings"),
            Switch("Only show product updates in What's New", ""),
            Hint("You can select Options on an entry in the What's New carousel to show more or less from that game"),
        ],
        19 => &[
            Head("Activate a product on Steam"),
            Button("Add to Library", "Use a product code or CD Key to add a game", "Add game"),
        ],
        20 => &[
            Button("Mature Content", "Manage the mature content you might view on the Store and Community", "Manage"),
            Button("Exclude from My Store", "Manage the types of products, tags, and specific titles you don't want to appear in your Store", "Manage"),
            Button("Discovery Queue Content", "Customize your Discovery Queue by excluding some products", "Manage"),
            Button("New On Steam Queue Content", "Customize your New On Steam Queue by excluding some products", "Manage"),
            Button("Platform Preference", "Select your operating system(s) to exclude games you can't play from appearing in your Store", "Manage"),
            Button("Steam Deck Feedback", "Allow Steam to occasionally ask about your experience playing games on the Steam Deck", "Manage"),
            Button("Live Broadcasts", "Manage the visibility of developer broadcasts on their store pages", "Manage"),
        ],
        21 => &[
            Switch("Scale text and icons to match monitor settings (requires restart)", ""),
            Switch("Run Steam when my computer starts", ""),
            Switch("Start Steam in Big Picture Mode", ""),
            Switch("Ask which account to use each time Steam starts", ""),
            Switch("Notify me about additions or changes to my games, new releases, and upcoming releases", ""),
            Head("Advanced"),
            Switch("Enable smooth scrolling in web views (requires restart)", ""),
            Switch("Enable GPU accelerated rendering in web views (requires restart)", ""),
            Switch("Enable hardware video decoding, if supported (requires restart)", ""),
        ],
        // 2026-12-15: the web copy's own rows of the pages whose controls here are the headset's (settings.rs adds
        // them under those): System (100), Audio (101), Controller (102). Hostname is left out: it is personal.
        100 => &[
            Menu("Select preferred language", ""),
            Head("Updates"),
            Menu("Software Updates", ""),
            Head("Beta Participation"),
            Head("About"),
            Info("OS Name", "SteamOS"),
            Head("Steam"),
            Info("Steam Version", "\u{2014}"),
            Info("Steam Client Build Date", "\u{2014}"),
            Info("Steam Web Build Date", "\u{2014}"),
            Info("Steam API Version", "SteamClient021"),
            Full("Third-Party Licenses and Source Code"),
        ],
        101 => &[
            Head("Output"),
            Slider("Output", ""),
            Menu("Output Device", ""),
            Head("Voice"),
            Slider("Voice", ""),
            Menu("Input Device", ""),
            Head("General"),
        ],
        103 => &[
            Head("Advanced Settings"),
            Button("Offline Mode", "There is no active Internet connection", "Enter Offline Mode"),
            Button("HTTP Proxy", "", "None"),
            Button("Delete Web Browser Data", "", "Delete"),
        ],
        104 => &[
            Switch("Enable Remote Play", "Stream gameplay between this computer and other devices. To connect, simply log into this same Steam account on another computer, or choose \"Other Computer\" on your Steam Link."),
            Head("Learn More"),
            Button("Learn More about Remote Play", "", "View FAQ"),
        ],
        102 => &[
            Head("Connected Controllers"),
            Button("Add a new controller", "", "Add Controller"),
            Head("Advanced Settings"),
            Button("Advanced Settings", "", "Show Advanced Settings"),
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
        (10, "Sign in to friends when Steam Client starts") => "bSignIntoFriends",
        (10, "Enable Animated Avatars & Animated Avatar Frames in your Friends List and Chat") => "bAnimatedAvatars",
        (10, "Compact friends list & chat view") => "bCompactFriendsList",
        (10, "Compact favorite friends area") => "bCompactQuickAccess",
        (10, "Open a new window for new chats (rather than a tab)") => "bAlwaysNewChatWindow",
        (10, "Don't embed images and other media in-line") => "bDisableEmbedInlining",
        (10, "Remember my open chats") => "bRememberOpenChats",
        (10, "Disable spellcheck in chat message entry") => "bDisableSpellcheck",
        (10, "Disable animated room effects") => "bDisableRoomEffects",
        (10, "Small") => return is("nChatFontSize", "1"),
        (10, "Default") => return is("nChatFontSize", "2"),
        (10, "Large") => return is("nChatFontSize", "3"),
        (11, "Limit download speed") => {
            // kept in kilobits a second: 0 is no limit
            let kbit = get("download_throttle_rate")?.parse::<u64>().ok()?;
            return Some(Now::On(kbit > 0));
        }
        (11, "Display download rates in bits per second") => "download_rate_bits_per_s",
        (11, "Allow downloads during gameplay") => "download_while_app_running",
        (11, "Throttle downloads while streaming") => "download_throttle_while_streaming",
        (12, "Screenshot Management") => "show_screenshot_manager",
        (13, "Enable the Steam Overlay while in-game") => "enable_overlay",
        (13, "Show toolbar as list view") => "overlay_toolbar_list_view",
        (13, "Restore my previous browser tabs when starting a game") => "overlay_restore_browser_tabs",
        (13, "Use the Big Picture Overlay when using a controller") => "always_use_gamepadui_overlay",
        (13, "Scale Steam Overlay text and icons to match monitor settings") => "overlay_scale_interface",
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
        (21, "Scale text and icons to match monitor settings (requires restart)") => "enable_dpi_scaling",
        (21, "Run Steam when my computer starts") => "run_at_startup",
        (21, "Start Steam in Big Picture Mode") => "start_in_big_picture_mode",
        (21, "Ask which account to use each time Steam starts") => "always_show_user_chooser",
        (21, "Notify me about additions or changes to my games, new releases, and upcoming releases") => "enable_marketing_messages",
        (21, "Enable smooth scrolling in web views (requires restart)") => "smooth_scroll_webviews",
        (21, "Enable GPU accelerated rendering in web views (requires restart)") => "enable_gpu_accelerated_webviews",
        (21, "Enable hardware video decoding, if supported (requires restart)") => "enable_hardware_video_decoding",
        _ => return None,
    };
    flag(key)
}

/// A heading takes 48 px; a card 64, or 44 when it is one line with a small control, and 6 under it.
fn tall(row: Item) -> i32 {
    match row {
        Head(_) | Cols(_) => 48,
        Note(t) if t.len() > 110 => 48,
        Note(_) => 28,
        Full(_) => 56,
        Pick(..) => 110,
        Hint(_) => 50,
        Sample(_) => 100,
        Switch(_, "") | Radio(_, "") | Two(_) | Info(..) => 50,
        Bar(_, "", _) => 94,
        Bar(..) => 124,
        Wide(..) => 98,
        Button("", ..) => 70,
        _ => 70,
    }
}

/// How tall the web copy's own rows under a headset page are.
pub(super) fn extra_item(page: u8, i: usize) -> Option<Item> {
    rows(page).get(i).copied()
}
pub(super) fn extra_height(page: u8) -> i32 {
    rows(page).iter().map(|&r| tall(r)).sum::<i32>() + if rows(page).is_empty() { 0 } else { 10 }
}
impl Panel {
    /// The web copy's own rows of a page the headset's controls fill, drawn from `y`.
    pub(super) fn steams_extra(&mut self, p: &Pen, page: u8, mut y: i32, top: i32, bottom: i32) {
        y += 10;
        for &row in rows(page) {
            if y + tall(row) > top && y < bottom {
                self.unread(p, page, row, y);
            }
            y += tall(row);
        }
    }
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
    pub(super) fn unread(&self, p: &Pen, page: u8, row: Item, y: i32) {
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
                if p.width(12, false, text) > WIDE {
                    p.wrap(Rect(X, y + 2, WIDE, 40), 12, 0xdcdedf, 16, 2, text);
                } else {
                    p.label(Rect(X, y + 2, WIDE, 20), 12, 0xdcdedf, text);
                }
                return;
            }
            Full(word) => {
                let r = Rect(X, y + 4, WIDE, 40);
                p.round(r, dim, 2);
                p.put(r, 14, ink, false, Align::Center, word);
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
            Switch(n, w) | Menu(n, w) | Button(n, w, _) | Slider(n, w) | Radio(n, w) | Bar(n, w, _) | Wide(n, w) => (n, w),
            Field(n) | Two(n) | Info(n, _) | Pick(n, _) | Sample(n) => (n, ""),
            Head(_) | Cols(_) | Note(_) | Full(_) | Hint(_) => return,
        };
        let lead = if matches!(row, Radio(..)) { 30 } else { 0 };
        let emailed = EMAILED.contains(&name);
        let name_w = match row {
            _ if emailed => right - X - 12 - 170,
            Switch(..) => right - X - 12 - 60 - lead,
            Button(_, _, word) => (right - X - 12 - (p.width(13, true, word) + 48).max(160) - 20).max(380 - lead),
            _ => 380 - lead,
        };
        let bar_card = matches!(row, Bar(..) | Wide(..) | Pick(..) | Sample(..));
        let name_y = if what.is_empty() && !bar_card { y + (h - 20) / 2 } else { y + 12 };
        if emailed && p.width(13, false, name) > name_w {
            p.wrap(Rect(X + 12, y + 8, name_w, 40), 13, 0xffffff, 18, 2, name);
        } else {
            let size = if p.width(15, false, name) > name_w { 13 } else { 15 };
            p.label(Rect(X + 12 + lead, name_y, name_w, 20), size, 0xffffff, name);
        }
        if !what.is_empty() && !matches!(row, Wide(..)) {
            let long = p.width(11, false, what) > 380 - lead;
            let w = if bar_card || long { WIDE - 24 - 80 - lead } else { 380 - lead };
            if long {
                p.wrap(Rect(X + 12 + lead, y + 34, w, 30), 11, 0xb8bcbf, 14, 2, what);
            } else {
                p.label(Rect(X + 12 + lead, y + if bar_card { 34 } else { 36 }, w, 16), 11, 0xb8bcbf, what);
            }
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
            Sample(_) => {
                p.round(Rect(right - 38, y + 22, 38, 20), dim, 10);
                if value.is_some() {
                    p.circle(right - 28, y + 32, 8, ink);
                }
                let chip = Rect(X + 14, y + 44, 40, 40);
                p.round(chip, 0x2f8f6a, 2);
                p.put(chip, 16, 0xffffff, true, Align::Center, "U");
                p.block(Rect(chip.right(), chip.1, 2, chip.3), 0x4cb4ff);
                p.label(Rect(chip.right() + 10, chip.1 + 2, 200, 16), 12, 0x4cb4ff, "Nickname *");
                p.label(Rect(chip.right() + 10, chip.1 + 20, 200, 14), 10, 0x4cb4ff, "Online");
            }
            Pick(_, word) => {
                let r = Rect(X, y + h - 50, WIDE, 40);
                p.round(r, dim, 2);
                p.put(r, 14, ink, false, Align::Center, word);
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
            Head(_) | Cols(_) | Note(_) | Full(_) | Hint(_) => {}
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
