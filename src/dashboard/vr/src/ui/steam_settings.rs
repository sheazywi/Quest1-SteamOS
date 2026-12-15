//! Steam's own settings pages the panel cannot read or change yet: their sections and rows, in Steam's words (read
//! from its web dashboard, 2026-12-14), each control drawn dim and empty. Steam's client API will fill them.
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
            this.setting(p, y, "These settings are in Steam's own dashboard", "The panel cannot read or change them yet");
            if this.steam {
                let r = Rect(RIGHT - 154, y + 12, 142, 40);
                this.button(p, r, Look::Plain, Some(Icon::Steam), "Open", Steam);
            }
            y += lead;
            for &row in rows {
                if y + tall(row) > area.1 && y < area.bottom() {
                    this.unread(p, row, y);
                }
                y += tall(row);
            }
        });
        p.scrollbar(Rect(RIGHT + 5, area.1, 4, area.3 - 12), self.scroll, self.scroll_max);
    }
    /// One row, its control empty: nothing here is known, and nothing can be pressed.
    fn unread(&self, p: &Pen, row: Item, y: i32) {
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
        match row {
            Switch(..) => p.round(Rect(right - 38, mid - 10, 38, 20), dim, 10),
            Radio(..) => {
                p.circle(X + 22, mid, 9, ink);
                p.circle(X + 22, mid, 7, RAISED);
            }
            Slider(..) => p.round(Rect(right - 250, mid - 3, 250, 6), dim, 3),
            Menu(..) | Field(_) => {
                let r = Rect(right - 250, mid - 20, 250, 40);
                p.round(r, dim, 2);
                p.label(Rect(r.0 + 16, r.1, 190, r.3), 15, ink, "—");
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
fn every_one_of_steams_pages_but_storage_has_its_rows() {
    for page in [5, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21] {
        assert!(!rows(page).is_empty(), "page {page}");
    }
}
