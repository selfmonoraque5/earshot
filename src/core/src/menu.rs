//! The voice menu (opened with V): a small main screen, and separate screens for settings,
//! nearby players, groups (a group's members once you're in one), creating a group and a
//! group's password.
//!
//! Everything here is independent of the game: it lays out widgets in GUI pixels, produces
//! [`Draw`] commands, and turns clicks, drags, keys and typed characters into [`MenuAction`]s.
//! The game glue only paints and forwards input, so layout and behaviour are unit-tested here.
//! The look and wording are Earshot's own.

use crate::plugin::GroupType;
use crate::ui::{Draw, lock_icon};
use crate::engine::GroupEvent;
use crate::wire::Uuid;

/// What a click, drag or key in the menu asks for. Moving between screens is the menu's own
/// business and produces nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuAction {
    ToggleMute,
    ToggleDeafen,
    ToggleVoiceChat,
    ToggleMode,
    ToggleNoiseSuppression,
    /// Push to talk: hold the key, or press it once to start and once to stop.
    TogglePttStyle,
    /// Hear your own microphone.
    ToggleMicTest,
    /// The chime when someone joins or leaves your group.
    ToggleGroupSounds,
    SetThreshold(f32),
    SetMicVolume(f32),
    SetVoiceVolume(f32),
    /// Everyone in your group at once.
    SetGroupVolume(f32),
    NextMicrophone,
    NextSpeakers,
    SetPlayerVolume(Uuid, f32),
    /// Join a group, with its password if it has one.
    JoinGroup(Uuid, Option<String>),
    CreateGroup { name: String, password: Option<String>, kind: GroupType },
    LeaveGroup,
}

/// Keys the menu handles itself while a text box has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Backspace,
    Enter,
    /// Moves between the name and password boxes.
    Tab,
    /// Leaves the text box (the game closes the menu on Escape too).
    Escape,
}

/// What the menu shows. Built fresh each frame from the client's state.
#[derive(Debug, Clone, Default)]
pub struct MenuModel {
    pub status: String,
    pub connected: bool,
    pub muted: bool,
    pub deafened: bool,
    pub disabled: bool,
    pub push_to_talk: bool,
    /// Push to talk switches on and off with each press, instead of while held.
    pub ptt_toggle: bool,
    pub ptt_key: String,
    /// The mic test is on: you hear yourself.
    pub mic_test: bool,
    pub group_volume: f32,
    pub group_sounds: bool,
    pub threshold_db: f32,
    pub level_db: f32,
    pub noise_suppression: bool,
    pub mic_volume: f32,
    pub voice_volume: f32,
    pub microphone: String,
    pub speakers: String,
    /// Nearby players: id, name, volume, talking now.
    pub players: Vec<(Uuid, String, f32, bool)>,
    /// The group we're in, by name.
    pub group: Option<String>,
    /// Its members: id, name, talking now.
    pub group_members: Vec<(Uuid, String, bool)>,
    /// The server's groups.
    pub groups: Vec<MenuGroup>,
    /// Why joining failed (wrong password).
    pub group_problem: Option<String>,
}

/// One of the server's groups, as the list shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuGroup {
    pub id: Uuid,
    pub name: String,
    pub has_password: bool,
    /// Who's in it: id, name.
    pub members: Vec<(Uuid, String)>,
    /// It's the one we're in.
    pub ours: bool,
}

/// The menu's screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
    Players,
    /// The group list, or our group's members when we're in one.
    Groups,
    CreateGroup,
    /// The password for joining this group.
    Password(Uuid),
}

impl Page {
    /// Where Back goes.
    fn parent(self) -> Page {
        match self {
            Page::Main | Page::Settings | Page::Players | Page::Groups => Page::Main,
            Page::CreateGroup | Page::Password(_) => Page::Groups,
        }
    }
}

/// Slider ranges.
pub const DB_MIN: f32 = -60.0;
pub const DB_MAX: f32 = 0.0;
pub const VOLUME_MAX: f32 = 2.0;

/// Longest group name and password the boxes take.
pub const MAX_NAME: usize = 24;
pub const MAX_PASSWORD: usize = 32;

const PANEL_W: f32 = 232.0;
const ROW_H: f32 = 18.0;
const GAP: f32 = 4.0;
const PAD: f32 = 10.0;
const TITLE_H: f32 = 18.0;
const TEXT_H: f32 = 8.0;
/// A member's face on a group's row, the gap after it, and the most a row shows.
const FACE: f32 = 12.0;
const FACE_GAP: f32 = 2.0;
const ROW_FACES: usize = 6;
/// The most names a group's tooltip lists; the rest are counted.
const TOOLTIP_NAMES: usize = 12;

const BG: u32 = 0xF016_161D;
const TITLE_BG: u32 = 0xFF24_2430;
const BUTTON: u32 = 0xFF33_3340;
const BUTTON_HOVER: u32 = 0xFF4A_4A5C;
const ON: u32 = 0xFF2F_7D46;
const ON_HOVER: u32 = 0xFF3C_9A57;
const OFF_RED: u32 = 0xFF8A_2E2E;
const TRACK: u32 = 0xFF22_2229;
const FILL: u32 = 0xFF4A_6FD0;
const KNOB: u32 = 0xFFE6_E6F0;
const LEVEL: u32 = 0xC046_C86A;
const WHITE: u32 = 0xFFFFFF;
const GREY: u32 = 0xA0A0A8;
const TITLE: u32 = 0xFFE7A8;
const GREEN_TEXT: u32 = 0x7CE38B;
const RED_TEXT: u32 = 0xFF7777;

/// Which text box has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    NewName,
    NewPassword,
    JoinPassword,
}

/// What's being typed: kept by the menu between frames.
#[derive(Debug, Clone, Default)]
struct Editing {
    focus: Option<Field>,
    name: String,
    password: String,
    join_password: String,
    /// The type the next group is made with.
    kind: GroupType,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Button,
    /// A slider from `min` to `max` showing `value`.
    Slider { min: f32, max: f32, value: f32 },
    /// A text box: the widget's label is its text, shown as `placeholder` when empty, as
    /// asterisks when `secret`, with a caret when focused.
    Field { field: Field, placeholder: &'static str, secret: bool },
    /// A line that shows something and can't be clicked (a group member).
    Label,
}

#[derive(Debug, Clone, PartialEq)]
enum Id {
    Go(Page),
    ListPage(usize),
    Back,
    Mute,
    Deafen,
    VoiceChat,
    Mode,
    PttStyle,
    MicTest,
    Noise,
    Threshold,
    MicVolume,
    VoiceVolume,
    GroupVolume,
    GroupSounds,
    Microphone,
    Speakers,
    Player(Uuid),
    Group(Uuid),
    Member(Uuid),
    Input(Field),
    Create,
    /// The new group's type: Normal, Open, Isolated in turn.
    Kind,
    Join,
    Leave,
}

#[derive(Debug, Clone)]
struct Widget {
    id: Id,
    rect: [f32; 4],
    kind: Kind,
    label: String,
    /// Drawn in the "on" colour (toggles that are on, ready-to-press buttons).
    on: bool,
    /// Drawn in red (mute/deafen/voice-off when active).
    alert: bool,
    /// A padlock at the right end (password groups).
    lock: bool,
    /// A coloured initial at the left end (group members), from this player's id.
    avatar: Option<Uuid>,
    /// Faces at the right end (a group's members), as many as fit.
    faces: Vec<Uuid>,
}

impl Widget {
    fn new(id: Id, kind: Kind, label: impl Into<String>) -> Self {
        Self { id, rect: [0.0; 4], kind, label: label.into(), on: false, alert: false, lock: false, avatar: None, faces: Vec::new() }
    }

    fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    fn alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }
}

/// One screen, laid out.
struct Layout {
    panel: [f32; 4],
    title: String,
    widgets: Vec<Widget>,
    /// Lines of text between the widgets: text, top-left, colour.
    texts: Vec<(String, [f32; 2], u32)>,
}

/// Lays a screen out top to bottom, then centres it.
struct Builder {
    x: f32,
    w: f32,
    y: f32,
    widgets: Vec<Widget>,
    texts: Vec<(String, [f32; 2], u32)>,
}

impl Builder {
    fn row(&mut self, cells: Vec<Widget>) {
        let n = cells.len() as f32;
        let cw = (self.w - GAP * (n - 1.0)) / n;
        for (i, mut c) in cells.into_iter().enumerate() {
            c.rect = [self.x + i as f32 * (cw + GAP), self.y, cw, ROW_H];
            self.widgets.push(c);
        }
        self.y += ROW_H + GAP;
    }

    fn text(&mut self, text: impl Into<String>, rgb: u32) {
        self.texts.push((text.into(), [self.x, self.y + 1.0], rgb));
        self.y += TEXT_H + 5.0;
    }

    fn space(&mut self, h: f32) {
        self.y += h;
    }

    fn list(&mut self, gui_h: f32, fixed_rows: usize, page: usize, total: usize, mut row: impl FnMut(&mut Self, usize)) {
        let mut room = list_room(gui_h, fixed_rows);
        if total > room {
            room = list_room(gui_h, fixed_rows + 1);
        }
        let last = total.saturating_sub(1) / room;
        let page = page.min(last);
        let start = page * room;
        for i in start..(start + room).min(total) {
            row(self, i);
        }
        if last > 0 {
            let mut buttons = Vec::new();
            if page > 0 {
                buttons.push(Widget::new(Id::ListPage(page - 1), Kind::Button, "Previous page"));
            }
            if page < last {
                buttons.push(Widget::new(Id::ListPage(page + 1), Kind::Button, "Next page"));
            }
            self.row(buttons);
        }
    }
}

fn inside(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

/// How many list rows (players, groups, members) fit on a screen of height `gui_h` next to
/// `other_rows` of fixed rows.
fn list_room(gui_h: f32, other_rows: usize) -> usize {
    let fixed = TITLE_H + 2.0 * PAD + 16.0 + (other_rows as f32 + 1.0) * (ROW_H + GAP);
    (((gui_h - fixed) / (ROW_H + GAP)).floor().max(1.0) as usize).min(8)
}

/// The voice menu: which screen is open, the slider being dragged and what's typed.
#[derive(Debug)]
pub struct Menu {
    page: Page,
    list_page: usize,
    dragging: Option<Id>,
    edit: Editing,
}

impl Default for Menu {
    fn default() -> Self {
        Self { page: Page::Main, list_page: 0, dragging: None, edit: Editing::default() }
    }
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    /// The menu was opened: start on the main screen, nothing focused.
    pub fn open(&mut self) {
        self.go(Page::Main);
    }

    /// The screen shown: a create or password screen gives way to the group once we're in one,
    /// and a password screen to the list once its group is gone.
    pub fn page(&self, m: &MenuModel) -> Page {
        self.group_page(m.group.is_some(), |id| m.groups.iter().any(|g| g.id == id))
    }

    fn group_page(&self, in_group: bool, group_exists: impl FnOnce(Uuid) -> bool) -> Page {
        match self.page {
            Page::CreateGroup | Page::Password(_) if in_group => Page::Groups,
            Page::Password(id) if !group_exists(id) => Page::Groups,
            p => p,
        }
    }

    /// A group change the server confirmed: a create or password form gives way to the group
    /// list once we've joined, and a password form once its own group is removed. Any other page
    /// or group is left alone.
    pub fn on_group_event(&mut self, event: GroupEvent) {
        let leave = match (self.page, event) {
            (Page::CreateGroup | Page::Password(_), GroupEvent::Joined(_)) => true,
            (Page::Password(shown), GroupEvent::Removed(id)) => shown == id,
            _ => false,
        };
        if leave {
            self.go(Page::Groups);
        }
    }

    fn layout(&self, m: &MenuModel, gui: [f32; 2]) -> Layout {
        let w = PANEL_W.min(gui[0] - 8.0);
        let x0 = ((gui[0] - w) / 2.0).floor();
        let mut b = Builder { x: x0 + PAD, w: w - 2.0 * PAD, y: TITLE_H + PAD, widgets: Vec::new(), texts: Vec::new() };
        let page = self.page(m);
        let title = match page {
            Page::Main => "Earshot".to_string(),
            Page::Settings => "Settings".to_string(),
            Page::Players => "Players nearby".to_string(),
            Page::Groups => m.group.clone().map(|g| format!("Group: {g}")).unwrap_or_else(|| "Groups".to_string()),
            Page::CreateGroup => "Create group".to_string(),
            Page::Password(id) => {
                let name = m.groups.iter().find(|g| g.id == id).map(|g| g.name.as_str()).unwrap_or("group");
                format!("Join {name}")
            }
        };

        match page {
            Page::Main => {
                b.text(&m.status, if m.connected { GREEN_TEXT } else { 0xFFAA55 });
                b.row(vec![Widget::new(Id::Go(Page::Settings), Kind::Button, "Settings")]);
                let groups = match &m.group {
                    Some(g) => format!("Group: {g}"),
                    None => "Groups".to_string(),
                };
                b.row(vec![Widget::new(Id::Go(Page::Groups), Kind::Button, groups).on(m.group.is_some())]);
                b.row(vec![Widget::new(Id::Go(Page::Players), Kind::Button, format!("Players ({})", m.players.len()))]);
                b.space(4.0);
                b.row(vec![
                    Widget::new(Id::Mute, Kind::Button, if m.muted { "Muted" } else { "Mic on" }).alert(m.muted),
                    Widget::new(Id::Deafen, Kind::Button, if m.deafened { "Deafened" } else { "Sound on" }).alert(m.deafened),
                    Widget::new(Id::VoiceChat, Kind::Button, if m.disabled { "Voice off" } else { "Voice on" }).alert(m.disabled),
                ]);
            }
            Page::Settings => {
                b.row(vec![Widget::new(
                    Id::VoiceVolume,
                    Kind::Slider { min: 0.0, max: VOLUME_MAX, value: m.voice_volume },
                    format!("Voice volume: {}", pct(m.voice_volume)),
                )]);
                b.row(vec![Widget::new(
                    Id::MicVolume,
                    Kind::Slider { min: 0.0, max: VOLUME_MAX, value: m.mic_volume },
                    format!("Mic volume: {}", pct(m.mic_volume)),
                )]);
                let mode = if m.push_to_talk { format!("Push to talk ({})", m.ptt_key) } else { "Voice activation".to_string() };
                b.row(vec![Widget::new(Id::Mode, Kind::Button, mode)]);
                // Beside each other: how the key works (push to talk only) and the mic test.
                let mut row = Vec::new();
                if m.push_to_talk {
                    row.push(Widget::new(Id::PttStyle, Kind::Button, if m.ptt_toggle { "Press to switch" } else { "Hold to talk" }));
                }
                // Short enough for the half-width button.
                let mic_test = if m.disabled {
                    "Mic test: off"
                } else if m.muted {
                    "Mic test: muted"
                } else if m.mic_test {
                    "Mic test: on"
                } else {
                    "Mic test"
                };
                row.push(Widget::new(Id::MicTest, Kind::Button, mic_test).on(m.mic_test && !m.muted && !m.disabled));
                b.row(row);
                let meter = if m.push_to_talk {
                    format!("Mic level {:.0} dB", m.level_db)
                } else {
                    format!("Threshold {:.0} dB (level {:.0})", m.threshold_db, m.level_db)
                };
                b.row(vec![Widget::new(Id::Threshold, Kind::Slider { min: DB_MIN, max: DB_MAX, value: m.threshold_db }, meter)]);
                b.row(vec![Widget::new(
                    Id::Noise,
                    Kind::Button,
                    format!("Noise reduction: {}", if m.noise_suppression { "on" } else { "off" }),
                )
                .on(m.noise_suppression)]);
                b.row(vec![Widget::new(Id::Microphone, Kind::Button, format!("Input: {}", m.microphone))]);
                b.row(vec![Widget::new(Id::Speakers, Kind::Button, format!("Output: {}", m.speakers))]);
            }
            Page::Players => {
                if m.players.is_empty() {
                    b.text("No players nearby", GREY);
                }
                b.list(gui[1], 1, self.list_page, m.players.len(), |b, i| {
                    let (id, name, volume, talking) = &m.players[i];
                    let label = format!("{}{name}: {}", if *talking { "> " } else { "" }, pct(*volume));
                    b.row(vec![Widget::new(Id::Player(*id), Kind::Slider { min: 0.0, max: VOLUME_MAX, value: *volume }, label)]);
                });
            }
            Page::Groups if m.group.is_some() => {
                b.row(vec![Widget::new(
                    Id::GroupVolume,
                    Kind::Slider { min: 0.0, max: VOLUME_MAX, value: m.group_volume },
                    format!("Group volume: {}", pct(m.group_volume)),
                )]);
                b.row(vec![Widget::new(
                    Id::GroupSounds,
                    Kind::Button,
                    format!("Join and leave sounds: {}", if m.group_sounds { "on" } else { "off" }),
                )
                .on(m.group_sounds)]);
                b.text("Members", GREY);
                b.list(gui[1], 4, self.list_page, m.group_members.len(), |b, i| {
                    let (id, name, talking) = &m.group_members[i];
                    let mut w = Widget::new(Id::Member(*id), Kind::Label, if *talking { format!("{name}  (talking)") } else { name.clone() });
                    w.on = *talking;
                    w.avatar = Some(*id);
                    b.row(vec![w]);
                });
                b.row(vec![Widget::new(Id::Leave, Kind::Button, "Leave group").alert(true)]);
            }
            Page::Groups => {
                if let Some(p) = &m.group_problem {
                    b.text(format!("Couldn't join: {p}"), RED_TEXT);
                }
                let others: Vec<_> = m.groups.iter().filter(|g| !g.ours).collect();
                if others.is_empty() {
                    b.text("No groups yet", GREY);
                }
                b.list(gui[1], 2, self.list_page, others.len(), |b, i| {
                    let g = others[i];
                    // Its members' faces say how many there are; an empty group has none to show.
                    let label = if g.members.is_empty() { format!("{} (0)", g.name) } else { g.name.clone() };
                    let mut w = Widget::new(Id::Group(g.id), Kind::Button, label);
                    w.lock = g.has_password;
                    w.faces = g.members.iter().map(|m| m.0).collect();
                    b.row(vec![w]);
                });
                b.row(vec![Widget::new(Id::Go(Page::CreateGroup), Kind::Button, "Create group")]);
            }
            Page::CreateGroup => {
                b.text("Group name", GREY);
                b.row(vec![Widget::new(
                    Id::Input(Field::NewName),
                    Kind::Field { field: Field::NewName, placeholder: "", secret: false },
                    self.edit.name.clone(),
                )]);
                b.text("Password (optional)", GREY);
                b.row(vec![Widget::new(
                    Id::Input(Field::NewPassword),
                    Kind::Field { field: Field::NewPassword, placeholder: "", secret: true },
                    self.edit.password.clone(),
                )]);
                b.row(vec![Widget::new(Id::Kind, Kind::Button, format!("Type: {}", self.edit.kind.label()))]);
                b.text(kind_hint(self.edit.kind), GREY);
                b.row(vec![Widget::new(Id::Create, Kind::Button, "Create").on(!self.edit.name.trim().is_empty())]);
            }
            Page::Password(_) => {
                b.text("Password", GREY);
                b.row(vec![Widget::new(
                    Id::Input(Field::JoinPassword),
                    Kind::Field { field: Field::JoinPassword, placeholder: "", secret: true },
                    self.edit.join_password.clone(),
                )]);
                if let Some(p) = &m.group_problem {
                    b.text(format!("Couldn't join: {p}"), RED_TEXT);
                }
                b.row(vec![Widget::new(Id::Join, Kind::Button, "Join").on(!self.edit.join_password.is_empty())]);
            }
        }
        if page != Page::Main {
            b.space(2.0);
            b.row(vec![Widget::new(Id::Back, Kind::Button, "Back")]);
        }

        // Centre vertically: everything was laid out from the panel's top.
        let h = b.y - GAP + PAD;
        let y0 = ((gui[1] - h) / 2.0).max(4.0).floor();
        for w in &mut b.widgets {
            w.rect[1] += y0;
        }
        for t in &mut b.texts {
            t.1[1] += y0;
        }
        Layout { panel: [x0, y0, w, h], title, widgets: b.widgets, texts: b.texts }
    }

    /// Everything to paint this frame. `text_width` measures a string in GUI pixels.
    pub fn draw(&self, m: &MenuModel, gui: [f32; 2], mouse: [f32; 2], text_width: &dyn Fn(&str) -> f32) -> Vec<Draw> {
        let l = self.layout(m, gui);
        let p = l.panel;
        let mut out = vec![
            Draw::Fill { rect: p, argb: BG },
            Draw::Fill { rect: [p[0], p[1], p[2], TITLE_H], argb: TITLE_BG },
            Draw::Label {
                text: l.title.clone(),
                at: [p[0] + ((p[2] - text_width(&l.title)) / 2.0).max(4.0), p[1] + (TITLE_H - TEXT_H) / 2.0],
                rgb: TITLE,
            },
        ];
        for (text, at, rgb) in &l.texts {
            out.push(Draw::Label { text: fit(text, p[2] - 2.0 * PAD, text_width), at: *at, rgb: *rgb });
        }
        for w in &l.widgets {
            let hover = inside(w.rect, mouse) || self.dragging.as_ref() == Some(&w.id);
            match w.kind {
                Kind::Field { field, placeholder, secret } => {
                    let focused = self.edit.focus == Some(field);
                    out.push(Draw::Fill { rect: w.rect, argb: if focused { 0xFF70_7088 } else { 0xFF3A_3A44 } });
                    out.push(Draw::Fill {
                        rect: [w.rect[0] + 1.0, w.rect[1] + 1.0, w.rect[2] - 2.0, w.rect[3] - 2.0],
                        argb: 0xFF0E_0E12,
                    });
                    push_field_text(&mut out, w, placeholder, secret, focused, text_width);
                    continue;
                }
                Kind::Label => {
                    out.push(Draw::Fill { rect: w.rect, argb: if w.on { 0xFF24_4A30 } else { 0xFF22_222A } });
                    let mut text_x = w.rect[0] + 5.0;
                    if let Some(id) = w.avatar {
                        out.extend(avatar(id, &w.label, [w.rect[0] + 3.0, w.rect[1] + 3.0], text_width));
                        text_x = w.rect[0] + 3.0 + 12.0 + 5.0;
                    }
                    let text = fit(&w.label, w.rect[0] + w.rect[2] - text_x - 4.0, text_width);
                    out.push(Draw::Label { text, at: [text_x, w.rect[1] + (ROW_H - TEXT_H) / 2.0], rgb: if w.on { GREEN_TEXT } else { WHITE } });
                    continue;
                }
                Kind::Button => {
                    let argb = match (w.alert, w.on, hover) {
                        (true, _, true) => 0xFFA0_3A3A,
                        (true, _, false) => OFF_RED,
                        (_, true, true) => ON_HOVER,
                        (_, true, false) => ON,
                        (_, false, true) => BUTTON_HOVER,
                        _ => BUTTON,
                    };
                    out.push(Draw::Fill { rect: w.rect, argb });
                    if matches!(w.id, Id::Group(_)) {
                        push_group_row(&mut out, w, text_width);
                    }
                    if w.lock {
                        out.extend(lock_icon([w.rect[0] + w.rect[2] - 12.0, w.rect[1] + (ROW_H - 9.0) / 2.0], 0xFFE0C060));
                    }
                }
                Kind::Slider { min, max, value } => {
                    out.push(Draw::Fill { rect: w.rect, argb: TRACK });
                    let t = ((value - min) / (max - min)).clamp(0.0, 1.0);
                    if w.id == Id::Threshold {
                        // The live level meter fills the track; the knob is the threshold.
                        let level_t = ((m.level_db - DB_MIN) / (DB_MAX - DB_MIN)).clamp(0.0, 1.0);
                        out.push(Draw::Fill { rect: [w.rect[0], w.rect[1], w.rect[2] * level_t, w.rect[3]], argb: LEVEL });
                        if m.push_to_talk {
                            // No threshold in push-to-talk: just the meter.
                            push_label(&mut out, w, text_width);
                            continue;
                        }
                    } else {
                        out.push(Draw::Fill { rect: [w.rect[0], w.rect[1], w.rect[2] * t, w.rect[3]], argb: FILL });
                    }
                    let kx = w.rect[0] + (w.rect[2] - 4.0) * t;
                    out.push(Draw::Fill { rect: [kx, w.rect[1], 4.0, w.rect[3]], argb: if hover { 0xFFFFFFFF } else { KNOB } });
                }
            }
            if !matches!(w.id, Id::Group(_)) {
                push_label(&mut out, w, text_width);
            }
        }
        out
    }

    /// The tooltip under the mouse: over a group in the list, its members' names.
    pub fn tooltip(&self, m: &MenuModel, gui: [f32; 2], mouse: [f32; 2]) -> Option<Vec<String>> {
        let l = self.layout(m, gui);
        let id = l.widgets.iter().find(|w| inside(w.rect, mouse)).and_then(|w| match w.id {
            Id::Group(id) => Some(id),
            _ => None,
        })?;
        let members = &m.groups.iter().find(|g| g.id == id)?.members;
        if members.is_empty() {
            return None;
        }
        let mut lines: Vec<String> = members.iter().take(TOOLTIP_NAMES).map(|(_, name)| name.clone()).collect();
        if members.len() > TOOLTIP_NAMES {
            lines.push(format!("+{} more", members.len() - TOOLTIP_NAMES));
        }
        Some(lines)
    }

    /// A mouse button went down at `p` (GUI pixels). Returns what to do, if anything; moving
    /// between screens is handled here. Whether it hit the panel at all is [`Menu::contains`].
    pub fn press(&mut self, m: &MenuModel, gui: [f32; 2], p: [f32; 2]) -> Option<MenuAction> {
        let l = self.layout(m, gui);
        let Some(w) = l.widgets.into_iter().find(|w| inside(w.rect, p)) else {
            self.edit.focus = None;
            return None;
        };
        if let Kind::Field { field, .. } = w.kind {
            self.edit.focus = Some(field);
            return None;
        }
        self.edit.focus = None;
        let page = self.page(m);
        match w.id {
            Id::Go(target) => {
                self.go(target);
                None
            }
            Id::ListPage(page) => {
                self.list_page = page;
                None
            }
            Id::Back => {
                self.go(page.parent());
                None
            }
            Id::Mute => Some(MenuAction::ToggleMute),
            Id::Deafen => Some(MenuAction::ToggleDeafen),
            Id::VoiceChat => Some(MenuAction::ToggleVoiceChat),
            Id::Mode => Some(MenuAction::ToggleMode),
            Id::PttStyle => Some(MenuAction::TogglePttStyle),
            Id::MicTest => (!m.muted && !m.disabled).then_some(MenuAction::ToggleMicTest),
            Id::GroupSounds => Some(MenuAction::ToggleGroupSounds),
            Id::Noise => Some(MenuAction::ToggleNoiseSuppression),
            Id::Microphone => Some(MenuAction::NextMicrophone),
            Id::Speakers => Some(MenuAction::NextSpeakers),
            Id::Leave => Some(MenuAction::LeaveGroup),
            Id::Create => self.create(),
            Id::Kind => {
                self.edit.kind = self.edit.kind.next();
                None
            }
            Id::Join => match page {
                Page::Password(id) => self.join_with_password(id),
                _ => None,
            },
            Id::Group(g) => {
                if m.groups.iter().any(|x| x.id == g && x.has_password) {
                    // A password group: ask for it on its own screen.
                    self.go(Page::Password(g));
                    None
                } else {
                    Some(MenuAction::JoinGroup(g, None))
                }
            }
            Id::Threshold if m.push_to_talk => None,
            Id::Threshold | Id::MicVolume | Id::VoiceVolume | Id::GroupVolume | Id::Player(_) => {
                let Kind::Slider { min, max, .. } = w.kind else { return None };
                self.dragging = Some(w.id.clone());
                slider_action(&w.id, slider_value(w.rect, min, max, p[0]))
            }
            Id::Member(_) | Id::Input(_) => None,
        }
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.list_page = 0;
        self.dragging = None;
        self.edit.join_password.clear();
        self.edit.focus = match page {
            Page::CreateGroup => Some(Field::NewName),
            Page::Password(_) => Some(Field::JoinPassword),
            _ => None,
        };
    }

    /// The pointer moved to `p` with the button held.
    pub fn drag(&mut self, m: &MenuModel, gui: [f32; 2], p: [f32; 2]) -> Option<MenuAction> {
        let id = self.dragging.clone()?;
        let w = self.layout(m, gui).widgets.into_iter().find(|w| w.id == id)?;
        let Kind::Slider { min, max, .. } = w.kind else { return None };
        slider_action(&id, slider_value(w.rect, min, max, p[0]))
    }

    /// The button came up. Returns whether a slider was being dragged (only then was the press
    /// taken from the game, so only then should the release be).
    pub fn release(&mut self) -> bool {
        self.dragging.take().is_some()
    }

    /// Whether `p` is on the panel (clicks there shouldn't reach the game).
    pub fn contains(&self, m: &MenuModel, gui: [f32; 2], p: [f32; 2]) -> bool {
        inside(self.layout(m, gui).panel, p)
    }

    /// Whether a text box has focus: then keys belong to the menu, not to the game.
    pub fn typing(&self) -> bool {
        self.edit.focus.is_some()
    }

    /// A character typed into the focused text box.
    pub fn type_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        let (text, max) = match self.edit.focus {
            Some(Field::NewName) => (&mut self.edit.name, MAX_NAME),
            Some(Field::NewPassword) => (&mut self.edit.password, MAX_PASSWORD),
            Some(Field::JoinPassword) => (&mut self.edit.join_password, MAX_PASSWORD),
            None => return,
        };
        if text.chars().count() < max {
            text.push(c);
        }
    }

    /// A key the focused text box handles.
    pub fn key(&mut self, key: MenuKey) -> Option<MenuAction> {
        let focus = self.edit.focus?;
        match key {
            MenuKey::Backspace => {
                match focus {
                    Field::NewName => self.edit.name.pop(),
                    Field::NewPassword => self.edit.password.pop(),
                    Field::JoinPassword => self.edit.join_password.pop(),
                };
                None
            }
            MenuKey::Enter => match (focus, self.page) {
                (Field::NewName | Field::NewPassword, _) => self.create(),
                (Field::JoinPassword, Page::Password(id)) => self.join_with_password(id),
                _ => None,
            },
            MenuKey::Tab => {
                self.edit.focus = Some(match focus {
                    Field::NewName => Field::NewPassword,
                    Field::NewPassword => Field::NewName,
                    Field::JoinPassword => Field::JoinPassword,
                });
                None
            }
            MenuKey::Escape => {
                self.edit.focus = None;
                None
            }
        }
    }

    /// The Create button, or Enter on the create screen.
    fn create(&mut self) -> Option<MenuAction> {
        let name = self.edit.name.trim().to_string();
        if name.is_empty() {
            self.edit.focus = Some(Field::NewName);
            return None;
        }
        let password = Some(self.edit.password.clone()).filter(|p| !p.is_empty());
        let kind = self.edit.kind;
        self.edit.name.clear();
        self.edit.password.clear();
        self.go(Page::Groups);
        Some(MenuAction::CreateGroup { name, password, kind })
    }

    /// The Join button, or Enter on the password screen. It stays on that screen, so a wrong
    /// password can be typed again; joining moves on to the group's members by itself.
    fn join_with_password(&mut self, id: Uuid) -> Option<MenuAction> {
        if self.edit.join_password.is_empty() {
            self.edit.focus = Some(Field::JoinPassword);
            return None;
        }
        let password = std::mem::take(&mut self.edit.join_password);
        self.edit.focus = Some(Field::JoinPassword);
        Some(MenuAction::JoinGroup(id, Some(password)))
    }
}

/// `text`, shortened with an ellipsis to fit `max` pixels.
fn fit(text: &str, max: f32, text_width: &dyn Fn(&str) -> f32) -> String {
    if text_width(text) <= max {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() && text_width(&(chars.iter().collect::<String>() + "…")) > max {
        chars.pop();
    }
    chars.into_iter().collect::<String>() + "…"
}

/// A group's row: its name at the left, its members' faces at the right (before the padlock),
/// then `+N` for those that don't fit. A long name costs faces, down to one, before it is cut.
fn push_group_row(out: &mut Vec<Draw>, w: &Widget, text_width: &dyn Fn(&str) -> f32) {
    let left = w.rect[0] + 5.0;
    let right = w.rect[0] + w.rect[2] - if w.lock { 16.0 } else { 4.0 };
    let more = |shown: usize| (w.faces.len() > shown).then(|| format!("+{}", w.faces.len() - shown));
    let faces_w = |shown: usize| shown as f32 * (FACE + FACE_GAP) + more(shown).map_or(0.0, |t| text_width(&t) + FACE_GAP);
    let name_w = text_width(&w.label) + 4.0;
    let most = w.faces.len().min(ROW_FACES);
    let shown = (1..=most).rev().find(|n| left + name_w + faces_w(*n) <= right).unwrap_or(most.min(1));

    let mut x = right - faces_w(shown);
    let text_y = w.rect[1] + (w.rect[3] - TEXT_H) / 2.0;
    out.push(Draw::Label { text: fit(&w.label, x - 4.0 - left, text_width), at: [left, text_y], rgb: WHITE });
    for id in &w.faces[..shown] {
        out.push(Draw::Face { id: *id, at: [x, w.rect[1] + (w.rect[3] - FACE) / 2.0], size: FACE });
        x += FACE + FACE_GAP;
    }
    if let Some(text) = more(shown) {
        out.push(Draw::Label { text, at: [x, text_y], rgb: GREY });
    }
}

/// A button's or slider's label, centred and shortened to fit.
fn push_label(out: &mut Vec<Draw>, w: &Widget, text_width: &dyn Fn(&str) -> f32) {
    let room = if w.lock { w.rect[2] - 24.0 } else { w.rect[2] - 8.0 };
    let label = fit(&w.label, room, text_width);
    let tw = text_width(&label);
    let at = [w.rect[0] + (room + 8.0 - tw) / 2.0, w.rect[1] + (w.rect[3] - TEXT_H) / 2.0];
    out.push(Draw::Label { text: label, at, rgb: WHITE });
}

/// A text box's text: left-aligned, its end kept in view, asterisks for a secret, a caret when
/// focused, and the placeholder in grey when empty.
fn push_field_text(
    out: &mut Vec<Draw>,
    w: &Widget,
    placeholder: &str,
    secret: bool,
    focused: bool,
    text_width: &dyn Fn(&str) -> f32,
) {
    let at = [w.rect[0] + 4.0, w.rect[1] + (w.rect[3] - TEXT_H) / 2.0];
    if w.label.is_empty() && !focused {
        if !placeholder.is_empty() {
            out.push(Draw::Label { text: placeholder.into(), at, rgb: 0x777777 });
        }
        return;
    }
    let shown: String = if secret { "*".repeat(w.label.chars().count()) } else { w.label.clone() };
    let mut text = if focused { format!("{shown}_") } else { shown };
    let max = w.rect[2] - 8.0;
    while text_width(&text) > max && !text.is_empty() {
        text.remove(0);
    }
    out.push(Draw::Label { text, at, rgb: WHITE });
}

/// A player's coloured square with their initial (group members): 12 x 12 at `at`.
fn avatar(id: Uuid, name: &str, at: [f32; 2], text_width: &dyn Fn(&str) -> f32) -> Vec<Draw> {
    // A steady colour per player, from their id.
    let h = id.0.iter().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(*b as u32));
    let palette = [0xFF3F_7FBF, 0xFFBF_6F3F, 0xFF4F_9F5F, 0xFF9F_4FAF, 0xFFBF_9F3F, 0xFF3F_AFAF, 0xFFAF_4F6F];
    let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let tw = text_width(&initial);
    vec![
        Draw::Fill { rect: [at[0], at[1], 12.0, 12.0], argb: palette[h as usize % palette.len()] },
        Draw::Label { text: initial, at: [at[0] + (12.0 - tw) / 2.0, at[1] + 2.0], rgb: WHITE },
    ]
}

/// One line on what a group type means, in Earshot's words (what capture 07 showed).
fn kind_hint(kind: GroupType) -> &'static str {
    match kind {
        GroupType::Normal => "Hear each other anywhere, and those near",
        GroupType::Open => "Players near you hear the group too",
        GroupType::Isolated => "Only the group hears each other",
        GroupType::Other(_) => "",
    }
}

/// Where along a slider `x` falls, as a value.
fn slider_value(rect: [f32; 4], min: f32, max: f32, x: f32) -> f32 {
    let t = ((x - rect[0]) / rect[2]).clamp(0.0, 1.0);
    let v = min + (max - min) * t;
    // Snap volumes to 5 % and decibels to 1 dB, so values read cleanly.
    if max - min <= VOLUME_MAX + 0.001 { (v * 20.0).round() / 20.0 } else { v.round() }
}

fn slider_action(id: &Id, v: f32) -> Option<MenuAction> {
    Some(match id {
        Id::Threshold => MenuAction::SetThreshold(v),
        Id::MicVolume => MenuAction::SetMicVolume(v),
        Id::VoiceVolume => MenuAction::SetVoiceVolume(v),
        Id::GroupVolume => MenuAction::SetGroupVolume(v),
        Id::Player(u) => MenuAction::SetPlayerVolume(*u, v),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUI: [f32; 2] = [480.0, 270.0];

    fn width(s: &str) -> f32 {
        s.chars().count() as f32 * 6.0
    }

    fn group(id: u8, name: &str, has_password: bool, members: u8) -> MenuGroup {
        let members = (0..members).map(|i| (Uuid([100 + i; 16]), format!("Member{i}"))).collect();
        MenuGroup { id: Uuid([id; 16]), name: name.into(), has_password, members, ours: false }
    }

    fn model() -> MenuModel {
        MenuModel {
            status: "Connected".into(),
            connected: true,
            push_to_talk: false,
            ptt_key: "Mouse 4".into(),
            threshold_db: -40.0,
            level_db: -30.0,
            mic_volume: 1.0,
            voice_volume: 1.0,
            microphone: "system default".into(),
            speakers: "system default".into(),
            players: vec![(Uuid([1; 16]), "Alice".into(), 1.0, true), (Uuid([2; 16]), "Bob".into(), 0.5, false)],
            groups: vec![group(8, "Open", false, 1), group(9, "Secret", true, 3)],
            ..MenuModel::default()
        }
    }

    fn in_group() -> MenuModel {
        let mut m = model();
        m.group = Some("Open".into());
        m.groups[0].ours = true;
        m.group_members = vec![(Uuid([1; 16]), "Alice".into(), true), (Uuid([3; 16]), "Carol".into(), false)];
        m
    }

    /// The centre of the widget with this id on the current screen.
    fn at(menu: &Menu, m: &MenuModel, id: &Id) -> [f32; 2] {
        let w = menu.layout(m, GUI).widgets.into_iter().find(|w| &w.id == id).unwrap_or_else(|| panic!("no {id:?} on {:?}", menu.page(m)));
        [w.rect[0] + w.rect[2] / 2.0, w.rect[1] + w.rect[3] / 2.0]
    }

    fn click(menu: &mut Menu, m: &MenuModel, id: Id) -> Option<MenuAction> {
        let p = at(menu, m, &id);
        menu.press(m, GUI, p)
    }

    fn texts(d: &[Draw]) -> Vec<String> {
        d.iter().filter_map(|x| if let Draw::Label { text, .. } = x { Some(text.clone()) } else { None }).collect()
    }

    #[test]
    fn opens_on_the_main_screen_and_navigates() {
        let m = model();
        let mut menu = Menu::new();
        assert_eq!(menu.page(&m), Page::Main);
        for (target, title) in [(Page::Settings, "Settings"), (Page::Players, "Players nearby"), (Page::Groups, "Groups")] {
            assert_eq!(click(&mut menu, &m, Id::Go(target)), None);
            assert_eq!(menu.page(&m), target);
            assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).contains(&title.to_string()));
            click(&mut menu, &m, Id::Back);
            assert_eq!(menu.page(&m), Page::Main);
        }
        // The main screen has no Back; reopening starts on it.
        assert!(menu.layout(&m, GUI).widgets.iter().all(|w| w.id != Id::Back));
        click(&mut menu, &m, Id::Go(Page::Settings));
        menu.open();
        assert_eq!(menu.page(&m), Page::Main);
    }

    #[test]
    fn the_main_screen_toggles() {
        let mut m = model();
        let mut menu = Menu::new();
        assert_eq!(click(&mut menu, &m, Id::Mute), Some(MenuAction::ToggleMute));
        assert_eq!(click(&mut menu, &m, Id::Deafen), Some(MenuAction::ToggleDeafen));
        assert_eq!(click(&mut menu, &m, Id::VoiceChat), Some(MenuAction::ToggleVoiceChat));
        m.muted = true;
        let d = menu.draw(&m, GUI, [0.0; 2], &width);
        assert!(texts(&d).contains(&"Muted".to_string()));
    }

    #[test]
    fn settings_buttons_and_sliders() {
        let m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Settings));
        assert_eq!(click(&mut menu, &m, Id::Mode), Some(MenuAction::ToggleMode));
        assert_eq!(click(&mut menu, &m, Id::Noise), Some(MenuAction::ToggleNoiseSuppression));
        assert_eq!(click(&mut menu, &m, Id::Microphone), Some(MenuAction::NextMicrophone));
        assert_eq!(click(&mut menu, &m, Id::Speakers), Some(MenuAction::NextSpeakers));
        // The middle of a 0-200 % slider is 100 %; dragging past the end clamps.
        assert_eq!(click(&mut menu, &m, Id::MicVolume), Some(MenuAction::SetMicVolume(1.0)));
        assert_eq!(menu.drag(&m, GUI, [9999.0, 0.0]), Some(MenuAction::SetMicVolume(2.0)));
        assert!(menu.release());
        assert!(!menu.release());
        assert_eq!(click(&mut menu, &m, Id::Threshold), Some(MenuAction::SetThreshold(-30.0)));
        menu.release();
        let mut ptt = m.clone();
        ptt.push_to_talk = true;
        assert_eq!(click(&mut menu, &ptt, Id::Threshold), None, "no threshold in push to talk");
    }

    #[test]
    fn push_to_talk_style_and_mic_test() {
        let mut m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Settings));
        assert!(menu.layout(&m, GUI).widgets.iter().all(|w| w.id != Id::PttStyle), "no key style in voice activation");
        assert_eq!(click(&mut menu, &m, Id::MicTest), Some(MenuAction::ToggleMicTest));
        m.push_to_talk = true;
        assert_eq!(click(&mut menu, &m, Id::PttStyle), Some(MenuAction::TogglePttStyle));
        let shown = texts(&menu.draw(&m, GUI, [0.0; 2], &width));
        assert!(shown.contains(&"Hold to talk".to_string()) && shown.contains(&"Mic test".to_string()));
        m.ptt_toggle = true;
        m.mic_test = true;
        let shown = texts(&menu.draw(&m, GUI, [0.0; 2], &width));
        assert!(shown.contains(&"Press to switch".to_string()) && shown.contains(&"Mic test: on".to_string()));
    }

    #[test]
    fn a_group_has_its_volume_and_sounds() {
        let mut m = in_group();
        m.group_volume = 1.0;
        m.group_sounds = true;
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Groups));
        assert_eq!(click(&mut menu, &m, Id::GroupVolume), Some(MenuAction::SetGroupVolume(1.0)));
        assert_eq!(menu.drag(&m, GUI, [-9999.0, 0.0]), Some(MenuAction::SetGroupVolume(0.0)));
        menu.release();
        assert_eq!(click(&mut menu, &m, Id::GroupSounds), Some(MenuAction::ToggleGroupSounds));
        assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).contains(&"Join and leave sounds: on".to_string()));
        // Not in a group: the group list has neither.
        let mut menu = Menu::new();
        let out = model();
        click(&mut menu, &out, Id::Go(Page::Groups));
        assert!(menu.layout(&out, GUI).widgets.iter().all(|w| w.id != Id::GroupVolume && w.id != Id::GroupSounds));
    }

    #[test]
    fn the_threshold_slider_shows_the_live_level() {
        let m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Settings));
        let r = menu.layout(&m, GUI).widgets.into_iter().find(|w| w.id == Id::Threshold).unwrap().rect;
        let d = menu.draw(&m, GUI, [0.0; 2], &width);
        // -30 dB of -60..0 fills half the track.
        assert!(d.contains(&Draw::Fill { rect: [r[0], r[1], r[2] * 0.5, r[3]], argb: LEVEL }));
    }

    #[test]
    fn players_have_volume_sliders() {
        let m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Players));
        let r = menu.layout(&m, GUI).widgets.into_iter().find(|w| w.id == Id::Player(Uuid([2; 16]))).unwrap().rect;
        assert_eq!(
            menu.press(&m, GUI, [r[0] + r[2] / 4.0, r[1] + 1.0]),
            Some(MenuAction::SetPlayerVolume(Uuid([2; 16]), 0.5))
        );
        assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).iter().any(|t| t.starts_with("> Alice")));
        let mut none = model();
        none.players.clear();
        assert!(texts(&menu.draw(&none, GUI, [0.0; 2], &width)).contains(&"No players nearby".to_string()));
    }

    #[test]
    fn an_open_group_joins_with_a_click() {
        let m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Groups));
        assert_eq!(click(&mut menu, &m, Id::Group(Uuid([8; 16]))), Some(MenuAction::JoinGroup(Uuid([8; 16]), None)));
    }

    #[test]
    fn only_a_confirmed_change_of_the_shown_group_moves_a_form() {
        let (shown, other) = (Uuid([3; 16]), Uuid([4; 16]));
        let mut menu = Menu::new();
        menu.on_group_event(GroupEvent::Joined(shown));
        assert_eq!(menu.page, Page::Main, "the main page ignores group changes");
        menu.go(Page::Password(shown));
        menu.on_group_event(GroupEvent::Removed(other));
        assert_eq!(menu.page, Page::Password(shown), "another group's removal leaves the form");
        menu.on_group_event(GroupEvent::Removed(shown));
        assert_eq!(menu.page, Page::Groups);
        menu.go(Page::CreateGroup);
        menu.on_group_event(GroupEvent::Removed(other));
        assert_eq!(menu.page, Page::CreateGroup);
        menu.on_group_event(GroupEvent::Joined(other));
        assert_eq!(menu.page, Page::Groups);
    }

    #[test]
    fn later_groups_and_players_are_selectable() {
        let mut m = model();
        m.groups = (1..=9).map(|i| group(i, &format!("Group {i}"), false, 1)).collect();
        m.players = (1..=9).map(|i| (Uuid([i; 16]), format!("Player {i}"), 1.0, false)).collect();
        let last = Uuid([9; 16]);
        let mut menu = Menu::new();

        click(&mut menu, &m, Id::Go(Page::Groups));
        click(&mut menu, &m, Id::ListPage(1));
        assert_eq!(click(&mut menu, &m, Id::Group(last)), Some(MenuAction::JoinGroup(last, None)));
        click(&mut menu, &m, Id::ListPage(0));
        assert!(menu.layout(&m, GUI).widgets.iter().any(|w| w.id == Id::Group(Uuid([1; 16]))));

        click(&mut menu, &m, Id::Back);
        click(&mut menu, &m, Id::Go(Page::Players));
        click(&mut menu, &m, Id::ListPage(1));
        assert!(matches!(click(&mut menu, &m, Id::Player(last)), Some(MenuAction::SetPlayerVolume(id, _)) if id == last));
    }

    #[test]
    fn a_password_group_has_a_padlock_and_its_own_screen() {
        let m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Groups));
        let l = menu.layout(&m, GUI);
        assert!(l.widgets.iter().any(|w| w.id == Id::Group(Uuid([9; 16])) && w.lock));
        assert!(l.widgets.iter().any(|w| w.id == Id::Group(Uuid([8; 16])) && !w.lock));

        assert_eq!(click(&mut menu, &m, Id::Group(Uuid([9; 16]))), None);
        assert_eq!(menu.page(&m), Page::Password(Uuid([9; 16])));
        assert!(menu.typing(), "the password box has focus");
        assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).contains(&"Join Secret".to_string()));
        assert_eq!(click(&mut menu, &m, Id::Join), None, "nothing typed yet");
        for c in "1221".chars() {
            menu.type_char(c);
        }
        assert_eq!(menu.key(MenuKey::Enter), Some(MenuAction::JoinGroup(Uuid([9; 16]), Some("1221".into()))));
        // A wrong password is shown on the same screen, to try again.
        let mut wrong = m.clone();
        wrong.group_problem = Some("wrong password".into());
        assert!(texts(&menu.draw(&wrong, GUI, [0.0; 2], &width)).iter().any(|t| t.contains("wrong password")));
        // A rejected password joins nothing: no event, and the field stays editable.
        assert!(menu.typing(), "a rejected password can still be edited");
        menu.on_group_event(GroupEvent::Joined(Uuid([9; 16])));
        assert_eq!(menu.page(&in_group()), Page::Groups);
        assert!(!menu.typing(), "the hidden password field must release keyboard focus");
        assert_eq!(menu.key(MenuKey::Enter), None);
        assert_eq!(menu.page(&m), Page::Groups, "leaving the group stays on the group list");
    }

    #[test]
    fn create_a_group_by_typing() {
        let m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Groups));
        click(&mut menu, &m, Id::Go(Page::CreateGroup));
        assert_eq!(menu.page(&m), Page::CreateGroup);
        assert!(menu.typing(), "the name box has focus");
        assert_eq!(click(&mut menu, &m, Id::Create), None, "no name yet");
        for c in "Raid team".chars() {
            menu.type_char(c);
        }
        menu.type_char('\u{8}'); // control characters are ignored
        menu.key(MenuKey::Tab);
        for c in "pw12".chars() {
            menu.type_char(c);
        }
        menu.key(MenuKey::Backspace);
        assert_eq!(
            menu.key(MenuKey::Enter),
            Some(MenuAction::CreateGroup { name: "Raid team".into(), password: Some("pw1".into()), kind: GroupType::Normal })
        );
        assert_eq!(menu.page(&m), Page::Groups, "back to the groups screen");
        assert!(!menu.typing());
        // And with the button, without a password, as an open group.
        click(&mut menu, &m, Id::Go(Page::CreateGroup));
        for c in "Open2".chars() {
            menu.type_char(c);
        }
        assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).contains(&"Type: Normal".to_string()));
        assert_eq!(click(&mut menu, &m, Id::Kind), None, "the type button only changes the type");
        assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).contains(&"Type: Open".to_string()));
        assert_eq!(
            click(&mut menu, &m, Id::Create),
            Some(MenuAction::CreateGroup { name: "Open2".into(), password: None, kind: GroupType::Open })
        );
        // The type stays chosen for the next group; it goes round to normal again.
        click(&mut menu, &m, Id::Go(Page::CreateGroup));
        click(&mut menu, &m, Id::Kind);
        click(&mut menu, &m, Id::Kind);
        assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).contains(&"Type: Normal".to_string()));
    }

    #[test]
    fn text_boxes_limit_length_mask_passwords_and_lose_focus() {
        let m = model();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Groups));
        click(&mut menu, &m, Id::Go(Page::CreateGroup));
        for _ in 0..100 {
            menu.type_char('a');
        }
        assert_eq!(menu.edit.name.chars().count(), MAX_NAME);
        menu.key(MenuKey::Tab);
        for c in "secret".chars() {
            menu.type_char(c);
        }
        let shown = texts(&menu.draw(&m, GUI, [0.0; 2], &width));
        assert!(shown.contains(&"******_".to_string()), "masked, with a caret: {shown:?}");
        assert!(!shown.iter().any(|t| t.contains("secret")));
        menu.key(MenuKey::Escape);
        assert!(!menu.typing());
        click(&mut menu, &m, Id::Input(Field::NewName));
        assert!(menu.typing());
        menu.press(&m, GUI, [1.0, 1.0]);
        assert!(!menu.typing(), "a click outside the boxes unfocuses");
    }

    #[test]
    fn in_a_group_shows_members_and_leave() {
        let m = in_group();
        let mut menu = Menu::new();
        assert!(texts(&menu.draw(&m, GUI, [0.0; 2], &width)).contains(&"Group: Open".to_string()), "named on the main screen");
        click(&mut menu, &m, Id::Go(Page::Groups));
        let d = menu.draw(&m, GUI, [0.0; 2], &width);
        let shown = texts(&d);
        assert!(shown.contains(&"Group: Open".to_string()));
        assert!(shown.iter().any(|t| t.starts_with("Alice") && t.contains("talking")));
        assert!(shown.contains(&"Carol".to_string()));
        assert!(shown.contains(&"C".to_string()), "Carol's initial");
        assert_eq!(click(&mut menu, &m, Id::Member(Uuid([3; 16]))), None, "members aren't buttons");
        assert_eq!(click(&mut menu, &m, Id::Leave), Some(MenuAction::LeaveGroup));
    }

    /// A group's row on the Groups screen: its rectangle and what is drawn on it.
    fn group_row(g: MenuGroup) -> ([f32; 4], Vec<Draw>) {
        let mut m = model();
        let id = Id::Group(g.id);
        m.groups = vec![g];
        let mut menu = Menu::new();
        menu.go(Page::Groups);
        let r = menu.layout(&m, GUI).widgets.into_iter().find(|w| w.id == id).unwrap().rect;
        let draws = menu.draw(&m, GUI, [0.0; 2], &width);
        let on_row = |d: &Draw| match d {
            Draw::Label { at, .. } | Draw::Face { at, .. } => inside(r, *at),
            _ => false,
        };
        (r, draws.into_iter().filter(on_row).collect())
    }

    fn faces(d: &[Draw]) -> Vec<Uuid> {
        d.iter().filter_map(|x| if let Draw::Face { id, .. } = x { Some(*id) } else { None }).collect()
    }

    #[test]
    fn a_group_shows_its_members_faces_and_counts_the_rest() {
        let (_, d) = group_row(group(8, "Raid", false, 3));
        assert_eq!(faces(&d), [Uuid([100; 16]), Uuid([101; 16]), Uuid([102; 16])]);
        assert_eq!(texts(&d), ["Raid"], "nobody left to count");

        let (_, d) = group_row(group(8, "Raid", false, 10));
        assert_eq!(faces(&d).len(), ROW_FACES);
        assert_eq!(texts(&d), ["Raid", "+4"]);

        // An empty group (a permanent one) has no faces.
        let (_, d) = group_row(group(8, "Raid", false, 0));
        assert!(faces(&d).is_empty());
        assert_eq!(texts(&d), ["Raid (0)"]);
        // Its name starts where the others' do.
        let (r, d) = group_row(group(8, "Raid", false, 0));
        assert!(matches!(&d[0], Draw::Label { at, .. } if at[0] == r[0] + 5.0), "{:?}", d[0]);
    }

    #[test]
    fn a_group_row_never_overlaps_whatever_its_name_and_size() {
        for len in [1, 8, 16, 24, 40] {
            for members in [1, 2, 6, 7, 60] {
                for lock in [false, true] {
                    let (r, d) = group_row(group(8, &"W".repeat(len), lock, members));
                    let mut end = r[0];
                    for x in &d {
                        let (at, w) = match x {
                            Draw::Label { text, at, .. } => (at, width(text)),
                            Draw::Face { at, size, .. } => (at, *size),
                            _ => continue,
                        };
                        assert!(at[0] >= end, "{len} {members} {lock}: {x:?} starts before {end}");
                        end = at[0] + w;
                    }
                    let limit = r[0] + r[2] - if lock { 12.0 } else { 0.0 };
                    assert!(end <= limit, "{len} {members} {lock}: ends at {end}, past {limit}");
                    let shown = faces(&d).len();
                    assert!(shown >= 1);
                    // Everyone is a face or counted.
                    let counted = texts(&d).iter().find_map(|t| t.strip_prefix('+')?.parse::<usize>().ok()).unwrap_or(0);
                    assert_eq!(shown + counted, members as usize);
                }
            }
        }
    }

    #[test]
    fn hovering_a_group_names_its_members() {
        let mut m = model();
        m.groups = vec![group(8, "Raid", false, 2), group(9, "Big", true, 15), group(10, "Empty", false, 0)];
        let mut menu = Menu::new();
        menu.go(Page::Groups);
        let tip = |id: u8| menu.tooltip(&m, GUI, at(&menu, &m, &Id::Group(Uuid([id; 16]))));
        assert_eq!(tip(8).unwrap(), ["Member0", "Member1"]);
        let big = tip(9).unwrap();
        assert_eq!((big.len(), big.last().unwrap().as_str()), (TOOLTIP_NAMES + 1, "+3 more"));
        assert_eq!(tip(10), None);
        assert_eq!(menu.tooltip(&m, GUI, [0.0; 2]), None, "beside the menu");
        assert_eq!(menu.tooltip(&m, GUI, at(&menu, &m, &Id::Go(Page::CreateGroup))), None, "another button");
    }

    #[test]
    fn every_screen_fits_with_long_lists_and_small_windows() {
        let mut m = model();
        m.players = (0..30).map(|i| (Uuid([i; 16]), format!("Player{i}"), 1.0, false)).collect();
        m.groups = (0..30).map(|i| group(i, &format!("Group{i}"), i % 2 == 0, 2)).collect();
        let mut g = in_group();
        g.group_members = (0..30).map(|i| (Uuid([i; 16]), format!("M{i}"), false)).collect();
        // 427 x 240 is the smallest GUI Minecraft gives (its minimum window at GUI scale 2).
        for gui in [GUI, [427.0, 240.0], [640.0, 360.0]] {
            for page in [Page::Main, Page::Settings, Page::Players, Page::Groups, Page::CreateGroup, Page::Password(Uuid([0; 16]))] {
                for model in [&m, &g] {
                    let mut menu = Menu::new();
                    menu.page = page;
                    let l = menu.layout(model, gui);
                    assert!(l.panel[0] >= 0.0 && l.panel[0] + l.panel[2] <= gui[0], "{page:?} {gui:?} too wide");
                    assert!(
                        l.panel[1] >= 0.0 && l.panel[1] + l.panel[3] <= gui[1] + 0.01,
                        "{page:?} {gui:?}: panel {:?} doesn't fit",
                        l.panel
                    );
                    for w in &l.widgets {
                        assert!(inside(l.panel, [w.rect[0], w.rect[1]]), "{page:?}: {:?} outside", w.id);
                    }
                }
            }
        }
    }

    #[test]
    fn long_names_are_shortened() {
        let mut m = model();
        m.microphone = "A very long ALSA device name that goes on and on and on".into();
        let mut menu = Menu::new();
        click(&mut menu, &m, Id::Go(Page::Settings));
        let r = menu.layout(&m, GUI).widgets.into_iter().find(|w| w.id == Id::Microphone).unwrap().rect;
        let label = texts(&menu.draw(&m, GUI, [0.0; 2], &width)).into_iter().find(|t| t.starts_with("Input:")).unwrap();
        assert!(width(&label) <= r[2] - 8.0, "{label}");
        assert!(label.ends_with('…'));
    }

    #[test]
    fn clicks_on_the_panel_are_contained() {
        let m = model();
        let menu = Menu::new();
        let p = menu.layout(&m, GUI).panel;
        assert!(menu.contains(&m, GUI, [p[0] + 1.0, p[1] + 1.0]));
        assert!(!menu.contains(&m, GUI, [1.0, 1.0]));
    }
}
