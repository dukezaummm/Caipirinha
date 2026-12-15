// Ported from the author's own panels for VIctory and Darner (their `hud.rs`): the palette.
//! What a painted panel is drawn from: the figures of the moment ([`Snapshot`]) and the palette.

/// The figures a painted panel is drawn from, taken every half second.
#[derive(Clone)]
pub(super) struct Snapshot {
    /// The title's frame rate, its frame time and the 1 % low's rate.
    pub(super) fps: f64,
    pub(super) frame_ms: f64,
    pub(super) low1_fps: f64,
    /// Frame generation: frames shown for each of the title's (0: off), and whether it is AMD's.
    pub(super) generation: (u32, bool),
    /// The frames a second the screen shows (generated ones included).
    pub(super) screen_fps: f64,
    /// Whether any frame counts yet (until then the figures show "--").
    pub(super) counted: bool,
    pub(super) height: u32,
}

// Palette (sRGB 0..255), the settings menu's.
pub(super) const O_WHITE: [u8; 3] = [255, 255, 255];
pub(super) const O_LABEL: [u8; 3] = [190, 214, 150];
pub(super) const O_CYAN: [u8; 3] = [163, 230, 53];

// The default palette: figures in the panel's white, labels and
// the frame generation's rate in the accent (#A3E635). `LARP_PERF_PANEL_LOOK=classic` keeps the
// menu's colours above.
pub(super) const S_WHITE: [u8; 3] = [237, 237, 235];
pub(super) const S_ACCENT: [u8; 3] = [163, 230, 53];

/// The small panel's three tones (figures, labels, the rate shown with frame generation).
pub(super) fn tones(classic: bool) -> ([u8; 3], [u8; 3], [u8; 3]) {
    if classic { (O_WHITE, O_LABEL, O_CYAN) } else { (S_WHITE, S_ACCENT, S_ACCENT) }
}
