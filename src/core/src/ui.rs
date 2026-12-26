//! Earshot's drawing primitive and icons, independent of the game. The voice menu built from
//! them is [`crate::menu`].
//!
//! Everything here produces plain [`Draw`] commands in GUI pixels (or icon units); the game glue
//! only paints them with Horizon's helpers. All icons are Earshot's own, drawn from rectangles
//! and lines.
use crate::wire::Uuid;

/// One thing to paint. Colours are ARGB for shapes, RGB for text.
#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    Fill { rect: [f32; 4], argb: u32 },
    Quad { points: [[f32; 2]; 4], argb: u32 },
    Label { text: String, at: [f32; 2], rgb: u32 },
    /// A player's face, `size` square, from the skin the game has for them.
    Face { id: Uuid, at: [f32; 2], size: f32 },
}

/// The state the HUD microphone icon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicState {
    /// Connected, not sending.
    Idle,
    /// Sending right now.
    Talking,
    /// Sending as a whisper (the whisper key is held).
    Whispering,
    Muted,
    /// Voice chat switched off.
    Off,
}

/// A thick line from `a` to `b` as a quad.
pub fn line_quad(a: [f32; 2], b: [f32; 2], width: f32) -> [[f32; 2]; 4] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    [[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]]
}

/// The microphone icon, 16 x 16 GUI pixels with its top-left at `at`.
pub fn mic_icon(at: [f32; 2], state: MicState) -> Vec<Draw> {
    let argb = match state {
        MicState::Idle => 0xFFDDDDDD,
        MicState::Talking => 0xFF55FF55,
        MicState::Whispering => 0xFF66BBFF,
        MicState::Muted => 0xFFFF5555,
        MicState::Off => 0xFF888888,
    };
    let r = |x: f32, y: f32, w: f32, h: f32| Draw::Fill { rect: [at[0] + x, at[1] + y, w, h], argb };
    let mut out = vec![
        Draw::Fill { rect: [at[0] - 2.0, at[1] - 2.0, 20.0, 20.0], argb: 0x7800_0000 },
        // Capsule, with rounded ends.
        r(6.0, 1.0, 4.0, 1.0),
        r(5.0, 2.0, 6.0, 7.0),
        r(6.0, 9.0, 4.0, 1.0),
        // Holder: a U around the capsule.
        r(3.0, 6.0, 1.0, 4.0),
        r(12.0, 6.0, 1.0, 4.0),
        r(4.0, 10.0, 1.0, 1.0),
        r(11.0, 10.0, 1.0, 1.0),
        r(5.0, 11.0, 6.0, 1.0),
        // Stem and base.
        r(7.5, 12.0, 1.0, 2.0),
        r(5.0, 14.0, 6.0, 1.0),
    ];
    if matches!(state, MicState::Muted | MicState::Off) {
        out.push(Draw::Quad { points: line_quad([at[0] + 2.0, at[1] + 1.0], [at[0] + 14.0, at[1] + 15.0], 1.6), argb: 0xFFFF3030 });
    }
    out
}

/// The speaker icon (deafened indicator on the HUD), 16 x 16 at `at`, crossed out.
pub fn deafened_icon(at: [f32; 2]) -> Vec<Draw> {
    let argb = 0xFFFF5555;
    let p = |x: f32, y: f32| [at[0] + x, at[1] + y];
    let mut out = vec![Draw::Fill { rect: [at[0] - 2.0, at[1] - 2.0, 20.0, 20.0], argb: 0x7800_0000 }];
    out.push(Draw::Fill { rect: [at[0] + 2.0, at[1] + 6.0, 3.0, 4.0], argb });
    out.push(Draw::Quad { points: [p(5.0, 6.0), p(9.0, 2.0), p(9.0, 14.0), p(5.0, 10.0)], argb });
    for (a, b) in speaker_waves() {
        out.push(Draw::Quad { points: line_quad(p(a[0] + 8.0, 8.0 - a[1]), p(b[0] + 8.0, 8.0 - b[1]), 1.0), argb });
    }
    out.push(Draw::Quad { points: line_quad(p(1.0, 1.0), p(15.0, 15.0), 1.6), argb: 0xFFFF3030 });
    out
}

/// A small padlock (password groups), 7 x 9 GUI pixels with its top-left at `at`.
pub fn lock_icon(at: [f32; 2], argb: u32) -> Vec<Draw> {
    let r = |x: f32, y: f32, w: f32, h: f32| Draw::Fill { rect: [at[0] + x, at[1] + y, w, h], argb };
    vec![
        // Shackle.
        r(2.0, 0.0, 3.0, 1.0),
        r(1.0, 1.0, 1.0, 3.0),
        r(5.0, 1.0, 1.0, 3.0),
        // Body, with a keyhole left open.
        r(0.0, 4.0, 7.0, 2.0),
        r(0.0, 6.0, 3.0, 1.0),
        r(4.0, 6.0, 3.0, 1.0),
        r(0.0, 7.0, 7.0, 2.0),
    ]
}

/// One member line of the group panel.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelMember {
    pub name: String,
    /// Talking right now: heard in the last moment, or our own microphone sending.
    pub talking: bool,
    /// The player themselves.
    pub me: bool,
}

/// The most members the group panel lists; the rest are counted on a last line.
pub const PANEL_MAX_MEMBERS: usize = 8;
/// A line's height and the panel's padding, in GUI pixels.
const PANEL_ROW: f32 = 11.0;
const PANEL_PAD: f32 = 3.0;
/// Room for the speaker before each name.
const PANEL_ICON: f32 = 10.0;

/// The panel shown while in a voice group (top left unless the player moved it): the group's name, then its
/// members, those talking now in white with a green speaker beside them, the others grey.
/// `width_of` measures text in GUI pixels. Returns the panel's size and its draws, with its
/// top-left at (0, 0): [`transform`] moves them where the panel goes.
pub fn group_panel(group: &str, members: &[PanelMember], width_of: &dyn Fn(&str) -> f32) -> ([f32; 2], Vec<Draw>) {
    let title = format!("Group: {group}");
    let shown = &members[..members.len().min(PANEL_MAX_MEMBERS)];
    let more = (members.len() > PANEL_MAX_MEMBERS).then(|| format!("+{} more", members.len() - PANEL_MAX_MEMBERS));
    let label = |m: &PanelMember| if m.me { format!("{} (you)", m.name) } else { m.name.clone() };

    let mut width = width_of(&title);
    for m in shown {
        width = width.max(PANEL_ICON + width_of(&label(m)));
    }
    if let Some(t) = &more {
        width = width.max(PANEL_ICON + width_of(t));
    }
    let lines = 1 + shown.len() + usize::from(more.is_some());
    let size = [width + 2.0 * PANEL_PAD, lines as f32 * PANEL_ROW + 2.0 * PANEL_PAD - 2.0];

    let mut out = vec![
        Draw::Fill { rect: [0.0, 0.0, size[0], size[1]], argb: 0x7800_0000 },
        Draw::Label { text: title, at: [PANEL_PAD, PANEL_PAD], rgb: 0x7CE38B },
    ];
    let line_y = |i: usize| PANEL_PAD + (i + 1) as f32 * PANEL_ROW;
    for (i, m) in shown.iter().enumerate() {
        let y = line_y(i);
        if m.talking {
            out.extend(small_speaker([PANEL_PAD, y], 0xFF55FF55));
        }
        let rgb = if m.talking { 0xFFFFFF } else { 0xAAAAAA };
        out.push(Draw::Label { text: label(m), at: [PANEL_PAD + PANEL_ICON, y], rgb });
    }
    if let Some(t) = more {
        out.push(Draw::Label { text: t, at: [PANEL_PAD + PANEL_ICON, line_y(shown.len())], rgb: 0x888888 });
    }
    (size, out)
}

/// A small speaker for the group panel, 7 x 8 GUI pixels with its top-left at `at`.
fn small_speaker(at: [f32; 2], argb: u32) -> Vec<Draw> {
    let r = |x: f32, y: f32, w: f32, h: f32| Draw::Fill { rect: [at[0] + x, at[1] + y, w, h], argb };
    vec![
        // Box and cone.
        r(0.0, 3.0, 2.0, 2.0),
        r(2.0, 2.0, 1.0, 4.0),
        r(3.0, 1.0, 1.0, 6.0),
        // One wave.
        r(5.0, 2.0, 1.0, 1.0),
        r(6.0, 3.0, 1.0, 2.0),
        r(5.0, 5.0, 1.0, 1.0),
    ]
}

/// `draws` made `scale` times as big about (0, 0), then moved by `by` GUI pixels. A label's
/// place moves with the rest; its text has to be painted at `scale` too.
pub fn transform(draws: Vec<Draw>, by: [f32; 2], scale: f32) -> Vec<Draw> {
    let p = |q: [f32; 2]| [q[0] * scale + by[0], q[1] * scale + by[1]];
    draws
        .into_iter()
        .map(|d| match d {
            Draw::Fill { rect, argb } => {
                let [x, y] = p([rect[0], rect[1]]);
                Draw::Fill { rect: [x, y, rect[2] * scale, rect[3] * scale], argb }
            }
            Draw::Quad { points, argb } => Draw::Quad { points: points.map(p), argb },
            Draw::Label { text, at, rgb } => Draw::Label { text, at: p(at), rgb },
            Draw::Face { id, at, size } => Draw::Face { id, at: p(at), size: size * scale },
        })
        .collect()
}

/// The farthest the settings move a part of the HUD from its corner, in GUI pixels.
pub const HUD_OFFSET_MAX: f64 = 400.0;
/// The sizes the settings offer, in percent.
pub const HUD_SIZE: (f64, f64) = (50.0, 200.0);

/// Where the player wants one part of the HUD (the microphone or the group panel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudSpot {
    /// Off: this part isn't drawn.
    pub shown: bool,
    pub right: bool,
    pub bottom: bool,
    /// How far from its corner, towards the middle of the screen, in GUI pixels.
    pub offset: [f32; 2],
    pub scale: f32,
}

impl HudSpot {
    /// From the settings: the position (top left, top right, bottom left, bottom right,
    /// hidden), the two offsets and the size in percent.
    pub fn from_settings(position: u32, offset: [f64; 2], percent: f64) -> Self {
        Self {
            shown: position < 4,
            right: matches!(position, 1 | 3),
            bottom: matches!(position, 2 | 3),
            offset: offset.map(|v| v.clamp(0.0, HUD_OFFSET_MAX) as f32),
            scale: (percent.clamp(HUD_SIZE.0, HUD_SIZE.1) / 100.0) as f32,
        }
    }

    /// Where a box of `size` (already scaled) goes when its corner has room at `at`: moved by
    /// the offset, and kept on a screen of `gui` GUI pixels.
    pub fn moved(&self, at: [f32; 2], size: [f32; 2], gui: [f32; 2]) -> [f32; 2] {
        let inward = |at: f32, by: f32, far: bool, size: f32, gui: f32| {
            (if far { at - by } else { at + by }).min(gui - size).max(0.0)
        };
        [
            inward(at[0], self.offset[0], self.right, size[0], gui[0]),
            inward(at[1], self.offset[1], self.bottom, size[1], gui[1]),
        ]
    }
}

/// The sound waves of the speaker icon: line segments in icon units, around (0, 0), y up.
fn speaker_waves() -> Vec<([f32; 2], [f32; 2])> {
    let mut segs = Vec::new();
    for radius in [2.6f32, 4.8] {
        let steps = 4;
        for i in 0..steps {
            let a0 = (-50.0 + 100.0 * i as f32 / steps as f32).to_radians();
            let a1 = (-50.0 + 100.0 * (i + 1) as f32 / steps as f32).to_radians();
            segs.push(([radius * a0.cos(), radius * a0.sin()], [radius * a1.cos(), radius * a1.sin()]));
        }
    }
    segs
}

/// The speaker icon drawn beside a talking player's name tag: line segments in font pixels,
/// centred on (0, 0), x to the right and y up, about 12 wide and 9 tall.
pub fn speaker_lines() -> Vec<([f32; 2], [f32; 2])> {
    let mut segs = vec![
        // Box.
        ([-6.0, -1.5], [-4.0, -1.5]),
        ([-4.0, -1.5], [-4.0, 1.5]),
        ([-4.0, 1.5], [-6.0, 1.5]),
        ([-6.0, 1.5], [-6.0, -1.5]),
        // Cone.
        ([-4.0, -1.5], [-1.0, -4.0]),
        ([-1.0, -4.0], [-1.0, 4.0]),
        ([-1.0, 4.0], [-4.0, 1.5]),
    ];
    segs.extend(speaker_waves().into_iter().map(|(a, b)| ([a[0] + 0.5, a[1]], [b[0] + 0.5, b[1]])));
    segs
}

/// What a player's name tag shows beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagIcon {
    /// Talking now: the green speaker with its waves.
    Talking,
    /// Turned voice chat off: a red speaker with an X where the waves would be.
    VoiceOff,
    /// Not connected to voice (no voice chat mod, or not connected yet): a grey speaker crossed out.
    NoVoice,
}

/// The icon for a name tag: line segments (as [`speaker_lines`], centred, y up) and their colour.
pub fn tag_icon(icon: TagIcon) -> (Vec<([f32; 2], [f32; 2])>, u32) {
    // The speaker's box and cone, without waves.
    let body: Vec<([f32; 2], [f32; 2])> = speaker_lines().into_iter().take(7).collect();
    match icon {
        TagIcon::Talking => (speaker_lines(), 0xff55_ff55),
        TagIcon::VoiceOff => {
            let mut segs = body;
            segs.push(([1.5, -2.5], [5.5, 2.5]));
            segs.push(([1.5, 2.5], [5.5, -2.5]));
            (segs, 0xffff_5555)
        }
        TagIcon::NoVoice => {
            let mut segs = body;
            segs.push(([-6.0, -4.5], [5.0, 4.5]));
            (segs, 0xffaa_aaaa)
        }
    }
}

/// Which icon a player's name tag gets, if any. `on_voice_server`: this server runs voice chat
/// (without one, nobody is marked as missing it). Talking wins over voice off, which wins over
/// not connected.
pub fn tag_icon_for(talking: bool, voice_off: bool, has_voice: bool, on_voice_server: bool) -> Option<TagIcon> {
    if talking {
        Some(TagIcon::Talking)
    } else if voice_off {
        Some(TagIcon::VoiceOff)
    } else if on_voice_server && !has_voice {
        Some(TagIcon::NoVoice)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(d: &Draw) -> Vec<[f32; 2]> {
        match d {
            Draw::Fill { rect, .. } => vec![[rect[0], rect[1]], [rect[0] + rect[2], rect[1] + rect[3]]],
            Draw::Quad { points, .. } => points.to_vec(),
            Draw::Face { at, size, .. } => vec![*at, [at[0] + size, at[1] + size]],
            Draw::Label { .. } => vec![],
        }
    }

    #[test]
    fn icons_stay_in_their_box() {
        for state in [MicState::Idle, MicState::Talking, MicState::Whispering, MicState::Muted, MicState::Off] {
            for d in mic_icon([100.0, 100.0], state) {
                for p in points(&d) {
                    assert!((97.0..=119.0).contains(&p[0]) && (97.0..=119.0).contains(&p[1]), "{state:?}: {p:?}");
                }
            }
        }
        assert!(mic_icon([0.0, 0.0], MicState::Muted).iter().any(|d| matches!(d, Draw::Quad { .. })), "muted is crossed out");
        assert!(!mic_icon([0.0, 0.0], MicState::Talking).iter().any(|d| matches!(d, Draw::Quad { .. })));
        for d in lock_icon([10.0, 10.0], 0xFFFFFFFF) {
            for p in points(&d) {
                assert!((10.0..=17.0).contains(&p[0]) && (10.0..=19.0).contains(&p[1]), "lock: {p:?}");
            }
        }
        for (a, b) in speaker_lines() {
            for p in [a, b] {
                assert!(p[0].abs() <= 6.5 && p[1].abs() <= 5.0, "{p:?}");
            }
        }
        for icon in [TagIcon::Talking, TagIcon::VoiceOff, TagIcon::NoVoice] {
            for (a, b) in tag_icon(icon).0 {
                for p in [a, b] {
                    assert!(p[0].abs() <= 6.5 && p[1].abs() <= 5.0, "{icon:?}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn tag_icons_are_told_apart() {
        let (talk, off, none) = (tag_icon(TagIcon::Talking), tag_icon(TagIcon::VoiceOff), tag_icon(TagIcon::NoVoice));
        assert!(talk.1 != off.1 && off.1 != none.1 && talk.1 != none.1, "three colours");
        assert_eq!(off.0.len(), 9, "the body and an X");
        assert_eq!(none.0.len(), 8, "the body and one slash");
    }

    #[test]
    fn which_tag_icon() {
        assert_eq!(tag_icon_for(true, true, false, true), Some(TagIcon::Talking), "talking wins");
        assert_eq!(tag_icon_for(false, true, true, true), Some(TagIcon::VoiceOff));
        assert_eq!(tag_icon_for(false, false, false, true), Some(TagIcon::NoVoice));
        assert_eq!(tag_icon_for(false, false, true, true), None, "connected and quiet: nothing");
        assert_eq!(tag_icon_for(false, false, false, false), None, "no voice server: nobody is missing it");
    }

    #[test]
    fn line_quads_have_the_width_asked_for() {
        let q = line_quad([0.0, 0.0], [10.0, 0.0], 2.0);
        assert_eq!(q, [[0.0, 1.0], [10.0, 1.0], [10.0, -1.0], [0.0, -1.0]]);
    }

    fn member(name: &str, talking: bool, me: bool) -> PanelMember {
        PanelMember { name: name.into(), talking, me }
    }

    /// Text widths as 6 GUI pixels a character, like the game's font roughly is.
    fn width(t: &str) -> f32 {
        t.chars().count() as f32 * 6.0
    }

    fn texts(draws: &[Draw]) -> Vec<(String, u32)> {
        draws.iter().filter_map(|d| if let Draw::Label { text, rgb, .. } = d { Some((text.clone(), *rgb)) } else { None }).collect()
    }

    #[test]
    fn the_group_panel_lists_members_and_lights_up_who_talks() {
        let members = [member("AIOMarcus", true, false), member("NullPort404", false, true)];
        let (size, draws) = group_panel("Party", &members, &width);
        assert_eq!(
            texts(&draws),
            [
                ("Group: Party".to_string(), 0x7CE38B),
                ("AIOMarcus".to_string(), 0xFFFFFF),
                ("NullPort404 (you)".to_string(), 0xAAAAAA),
            ]
        );
        // As wide as the longest line plus padding; a title and two members tall.
        assert_eq!(size, [PANEL_ICON + width("NullPort404 (you)") + 2.0 * PANEL_PAD, 3.0 * PANEL_ROW + 2.0 * PANEL_PAD - 2.0]);
        // One green speaker, beside the talking member's line only.
        let green: Vec<&Draw> = draws.iter().filter(|d| matches!(d, Draw::Fill { argb: 0xFF55FF55, .. })).collect();
        assert!(!green.is_empty());
        let first_line = PANEL_PAD + PANEL_ROW;
        for d in green {
            for p in points(d) {
                assert!(p[1] >= first_line && p[1] <= first_line + 8.0 && p[0] <= PANEL_PAD + PANEL_ICON, "{p:?}");
            }
        }
        // Everything inside the panel's background.
        for d in &draws {
            for p in points(d) {
                assert!(p[0] >= 0.0 && p[1] >= 0.0 && p[0] <= size[0] && p[1] <= size[1], "{p:?}");
            }
        }
    }

    #[test]
    fn a_big_group_is_cut_short_and_counted() {
        let members: Vec<PanelMember> = (0..11).map(|i| member(&format!("P{i}"), false, false)).collect();
        let (size, draws) = group_panel("Big", &members, &width);
        let t = texts(&draws);
        assert_eq!(t.len(), 1 + PANEL_MAX_MEMBERS + 1);
        assert_eq!(t.last().unwrap().0, "+3 more");
        assert_eq!(size[1], (2 + PANEL_MAX_MEMBERS) as f32 * PANEL_ROW + 2.0 * PANEL_PAD - 2.0);
    }

    #[test]
    fn transform_moves_and_scales_every_kind_of_draw() {
        let id = Uuid([7; 16]);
        let moved = transform(
            vec![
                Draw::Fill { rect: [1.0, 2.0, 3.0, 4.0], argb: 1 },
                Draw::Quad { points: [[0.0, 0.0]; 4], argb: 2 },
                Draw::Label { text: "a".into(), at: [5.0, 6.0], rgb: 3 },
                Draw::Face { id, at: [1.0, 1.0], size: 8.0 },
            ],
            [10.0, 20.0],
            2.0,
        );
        assert_eq!(moved[0], Draw::Fill { rect: [12.0, 24.0, 6.0, 8.0], argb: 1 });
        assert_eq!(moved[1], Draw::Quad { points: [[10.0, 20.0]; 4], argb: 2 });
        assert_eq!(moved[2], Draw::Label { text: "a".into(), at: [20.0, 32.0], rgb: 3 });
        assert_eq!(moved[3], Draw::Face { id, at: [12.0, 22.0], size: 16.0 });
    }

    #[test]
    fn hud_spots_move_inward_from_their_corner_and_stay_on_screen() {
        let gui = [427.0, 240.0];
        let size = [100.0, 40.0];
        // Each corner, 2 px from the edges, moved by (30, 10) towards the middle.
        let corners = [
            ([2.0, 2.0], [32.0, 12.0]),
            ([325.0, 2.0], [295.0, 12.0]),
            ([2.0, 198.0], [32.0, 188.0]),
            ([325.0, 198.0], [295.0, 188.0]),
        ];
        for (i, (at, want)) in corners.into_iter().enumerate() {
            let spot = HudSpot::from_settings(i as u32, [30.0, 10.0], 100.0);
            assert!(spot.shown);
            assert_eq!(spot.moved(at, size, gui), want, "corner {i}");
            // The default leaves it where the game put it.
            assert_eq!(HudSpot::from_settings(i as u32, [0.0; 2], 100.0).moved(at, size, gui), at);
            // Too far for this window: still whole on the screen.
            let [x, y] = HudSpot::from_settings(i as u32, [400.0, 400.0], 100.0).moved(at, size, gui);
            assert!(x >= 0.0 && y >= 0.0 && x + size[0] <= gui[0] && y + size[1] <= gui[1], "corner {i}: {x} {y}");
        }
        assert!(!HudSpot::from_settings(4, [0.0; 2], 100.0).shown);
        // Values a hand-edited settings file could hold.
        let odd = HudSpot::from_settings(0, [-5.0, 9999.0], 0.0);
        assert_eq!((odd.offset, odd.scale), ([0.0, 400.0], 0.5));
    }
}
