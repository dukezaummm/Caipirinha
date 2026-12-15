//! The settings menu (F10) the layer draws over the frame it presents: a grid
//! of text, drawn on the host side at the output size after the title's frame
//! is copied into the swap chain's buffer. (The performance panel, the pipelines'
//! progress and the loading screen are [`crate::overlay`]'s.)
//!
//! The panel is opaque. It is drawn into pixels on the processor once per
//! change of its content, into an upload buffer of its own, and each present
//! while it shows copies that buffer into the back buffer
//! (`CopyTextureRegion`). With it hidden, the present reads one flag and
//! nothing else is done.

mod font;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// The colour of a span of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Heading,
    Text,
    Dim,
    /// A value as it stands.
    Value,
    /// A value fixed elsewhere (by the environment).
    Fixed,
    /// "Takes effect at once".
    Now,
    /// "Takes effect at the next start".
    Later,
}

/// What a row is, which sets its height and its background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Band {
    Plain,
    /// The panel's title row.
    Title,
    /// The row the cursor is on.
    Selected,
    /// A menu row with an inline track between two grid columns. The mark
    /// is in 65,535ths of the track.
    Slider { selected: bool, start: u16, end: u16, mark: u16 },
    /// A thin row with a line across.
    Rule,
}

/// Text at a column of the panel's grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub column: u16,
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub band: Band,
    pub spans: Vec<Span>,
}

/// A panel: rows of spans on a grid `columns` characters wide (what is
/// past the edge is cut).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub columns: u16,
    pub rows: Vec<Row>,
}

static SHOWN: AtomicBool = AtomicBool::new(false);
static NUMBER: AtomicU64 = AtomicU64::new(0);
static PANEL: Mutex<Option<(u64, Panel)>> = Mutex::new(None);

/// Shows `panel` in the middle from the next present on, in place of the
/// one shown there.
pub fn show(panel: Panel) {
    let number = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    *PANEL.lock().unwrap_or_else(|e| e.into_inner()) = Some((number, panel));
    SHOWN.store(true, Ordering::Release);
}

/// Shows no panel from the next present on.
pub fn hide() {
    SHOWN.store(false, Ordering::Release);
}

/// The panel as last shown (for tests and previews).
pub fn current() -> Option<Panel> {
    PANEL.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|p| p.1.clone())
}

/// Whether the font draws `c` (a plain letter, or one the Portuguese accents make).
pub fn drawable(c: char) -> bool {
    (' '..='~').contains(&c) || font::accented(c).is_some()
}

/// Whether the panel is to be drawn.
pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Acquire)
}

/// A cell of the grid before scaling: the smoothed glyph (10 x 18) and a
/// pixel of space on either side and below it.
const CELL_W: u32 = 12;
const GLYPH_H: u32 = 18;
/// Rows' heights before scaling, and the panel's margin.
const ROW_H: u32 = 26;
const TITLE_H: u32 = 34;
const RULE_H: u32 = 12;
const MARGIN: u32 = 20;

/// The menu's palette: Caipirinha's lime on near black.
struct Palette {
    bg: [u8; 3],
    bg_elevated: [u8; 3],
    surface: [u8; 3],
    border: [u8; 3],
    border_strong: [u8; 3],
    fg: [u8; 3],
    fg_muted: [u8; 3],
    accent: [u8; 3],
    ok: [u8; 3],
    warn: [u8; 3],
}

const PALETTE: Palette = Palette {
    bg: [0x0b, 0x0b, 0x0b],
    bg_elevated: [0x12, 0x14, 0x12],
    surface: [0x18, 0x1c, 0x14],
    border: [0x2f, 0x3a, 0x1e],
    border_strong: [0x4f, 0x64, 0x28],
    fg: [0xf2, 0xf2, 0xec],
    fg_muted: [0xc0, 0xc5, 0xb3],
    accent: [0xa3, 0xe6, 0x35],
    ok: [0xa3, 0xe6, 0x35],
    warn: [0xf2, 0xc9, 0x4c],
};

fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round().clamp(0.0, 255.0) as u8)
}

fn tone(t: Tone) -> [u8; 3] {
    let p = &PALETTE;
    match t {
        Tone::Heading => p.fg,
        Tone::Text => blend(p.fg, p.fg_muted, 0.12),
        Tone::Dim => p.fg_muted,
        Tone::Value => p.accent,
        Tone::Fixed => p.warn,
        Tone::Now => p.ok,
        Tone::Later => p.warn,
    }
}

/// The selected row's background.
fn selected_band() -> [u8; 3] {
    blend(PALETTE.surface, PALETTE.accent, 0.20)
}

fn row_height(band: &Band) -> u32 {
    match band {
        Band::Title => TITLE_H,
        Band::Rule => RULE_H,
        Band::Plain | Band::Selected | Band::Slider { .. } => ROW_H,
    }
}

/// Where the first row starts before scaling: a title row against the
/// border, any other a margin below it.
fn top(panel: &Panel) -> u32 {
    if panel.rows.first().is_some_and(|r| r.band == Band::Title) { 1 } else { MARGIN }
}

/// The panel's size in pixels before scaling.
fn size(panel: &Panel) -> (u32, u32) {
    let width = 2 * MARGIN + u32::from(panel.columns) * CELL_W;
    let height = top(panel) + MARGIN + panel.rows.iter().map(|r| row_height(&r.band)).sum::<u32>();
    (width, height)
}

/// The largest whole scale at which the panel fits the output, from one for
/// each 1080 rows of it; 0 if it does not fit at 1.
fn scale(panel: &Panel, width: u32, height: u32) -> u32 {
    let (w, h) = size(panel);
    let mut s = (height / 1080).max(1);
    while s > 0 && (w * s > width || h * s > height) {
        s -= 1;
    }
    s
}

/// The pointer's fractional column on the settings slider row. During a
/// drag keep tracking horizontally even if the pointer leaves the row.
/// The cursor is normalized to the client area, which may stretch the output.
pub fn menu_slider_column(output: (u32, u32), cursor: [f32; 2], dragging: bool) -> Option<f32> {
    if !shown() {
        return None;
    }
    let guard = PANEL.lock().unwrap_or_else(|e| e.into_inner());
    slider_column(&guard.as_ref()?.1, output, cursor, dragging)
}

fn slider_column(panel: &Panel, (width, height): (u32, u32), [x, y]: [f32; 2], dragging: bool) -> Option<f32> {
    let s = scale(panel, width, height);
    if s == 0 {
        return None;
    }
    let (w, h) = size(panel);
    let local = |v: f32, output, extent| (v * output as f32 - ((output - extent * s) / 2) as f32) / s as f32;
    let y = local(y, height, h);
    let mut at = top(panel);
    for row in &panel.rows {
        let bottom = at + row_height(&row.band);
        if matches!(row.band, Band::Slider { .. }) && (dragging || (at as f32..bottom as f32).contains(&y)) {
            return Some((local(x, width, w) - MARGIN as f32) / CELL_W as f32);
        }
        at = bottom;
    }
    None
}

/// A panel drawn: `width` x `height` pixels, RGB, rows top to bottom.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 3]>,
}

/// The panel drawn for an output `width` x `height`, as it is over the frame
/// (for a preview): none if it does not fit.
pub fn render(panel: &Panel, width: u32, height: u32) -> Option<Picture> {
    let s = scale(panel, width, height);
    (s > 0).then(|| raster(panel, s))
}

/// Draws `panel` at a whole scale `k`: every pixel is covered wholly or not
/// at all.
fn raster(panel: &Panel, k: u32) -> Picture {
    let p = &PALETTE;
    let (w, h) = size(panel);
    let (width, height) = ((w * k).max(1), (h * k).max(1));
    let one = k;
    let mut pixels = vec![p.bg; (width * height) as usize];
    let mut fill = |x0: u32, y0: u32, x1: u32, y1: u32, colour: [u8; 3]| {
        let (x0, x1) = (x0.min(width), x1.min(width));
        for y in y0..y1.min(height) {
            let row = (y * width) as usize;
            if x0 < x1 {
                pixels[row + x0 as usize..row + x1 as usize].fill(colour);
            }
        }
    };
    fill(0, 0, width, one, p.border_strong);
    fill(0, height - one, width, height, p.border_strong);
    fill(0, 0, one, height, p.border_strong);
    fill(width - one, 0, width, height, p.border_strong);
    let mut y = top(panel);
    // Text, drawn once the bands are down: column, top before scaling, text, colour.
    let mut texts: Vec<(u32, u32, &str, [u8; 3])> = Vec::new();
    for row in &panel.rows {
        let rh = row_height(&row.band);
        let (y0, y1) = (y * k, (y + rh) * k);
        match &row.band {
            Band::Title => {
                fill(one, y0, width - one, y1, p.bg_elevated);
                fill(one, y1.saturating_sub(one), width - one, y1, p.border);
            }
            Band::Selected | Band::Slider { selected: true, .. } => {
                let left = MARGIN / 2 * k;
                let right = width.saturating_sub(left);
                fill(left, y0, right, y1, selected_band());
                fill(left, y0, left + 3 * k, y1, p.accent);
            }
            Band::Rule => {
                let line = (y + rh / 2) * k;
                fill(MARGIN * k, line, width - MARGIN * k, line + one, p.border);
            }
            Band::Plain | Band::Slider { selected: false, .. } => {}
        }
        if let Band::Slider { start, end, mark, .. } = row.band {
            let edge = |col| (MARGIN + u32::from(col) * CELL_W) * k;
            let (left, right) = (edge(start), edge(end));
            let mid = y + rh / 2;
            fill(left, (mid - 2) * k, right, (mid + 2) * k, p.border_strong);
            let x = left + (u64::from(right.saturating_sub(left)) * u64::from(mark) / u64::from(u16::MAX)) as u32;
            fill(left, (mid - 2) * k, x, (mid + 2) * k, p.accent);
            fill(x.saturating_sub(3 * k), (mid - 8) * k, x + 3 * k, (mid + 8) * k, p.fg);
        }
        // Glyphs sit in the middle of their row.
        let first = y + rh.saturating_sub(GLYPH_H) / 2;
        for span in &row.spans {
            texts.push((u32::from(span.column), first, span.text.as_str(), tone(span.tone)));
        }
        y += rh;
    }
    // The stripe along the top, in the accent.
    fill(one, one, width.saturating_sub(one), (one + 2 * k).min(height), p.accent);
    for (column, top, text, colour) in texts {
        for (i, c) in text.chars().enumerate() {
            let column = column + i as u32;
            if column + 1 > u32::from(panel.columns) {
                break;
            }
            if c == ' ' {
                continue;
            }
            for (glyph, up) in font::pieces(c) {
                let left = MARGIN + column * CELL_W + 1;
                let (x0, y0) = (left * k, top.saturating_sub(up) * k);
                for (gy, line) in glyph.iter().enumerate() {
                    for (gx, &set) in line.iter().enumerate() {
                        if !set {
                            continue;
                        }
                        let (px, py) = (x0 + gx as u32 * k, y0 + gy as u32 * k);
                        for yy in py..(py + k).min(height) {
                            for xx in px..(px + k).min(width) {
                                pixels[(yy * width + xx) as usize] = colour;
                            }
                        }
                    }
                }
            }
        }
    }
    Picture { width, height, pixels }
}

pub(crate) use copy::record;

/// The copy of the drawn panel into the back buffer (D3D12).
mod copy {
    use std::sync::Mutex;

    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    use super::{PANEL, raster, scale};
    use crate::overlay::{Picture as Overlaid, Texel, encode};

    /// The drawn panel: an upload buffer laid out as a texture of the back
    /// buffer's format, for one output, and the number of the panel in it. A
    /// changed panel is drawn into a new buffer; the one before lives on with
    /// the lists that copy from it.
    struct Drawn {
        output: (u32, u32, i32),
        buffer: ID3D12Resource,
        footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
        number: u64,
    }

    static DRAWN: Mutex<Option<Drawn>> = Mutex::new(None);

    fn texel(format: DXGI_FORMAT) -> Option<Texel> {
        Some(match format {
            DXGI_FORMAT_R8G8B8A8_UNORM => Texel::Rgba8,
            DXGI_FORMAT_B8G8R8A8_UNORM => Texel::Bgra8,
            DXGI_FORMAT_R10G10B10A2_UNORM => Texel::Rgb10a2,
            DXGI_FORMAT_R16G16B16A16_FLOAT => Texel::Rgba16f,
            _ => return None,
        })
    }

    /// Records into `list` the copy of the panel, if it shows, into `back` (in
    /// the copy-destination state, `width` x `height` of `format`), drawing it
    /// first if it changed. Returns the buffers copied from, which the caller
    /// keeps until the list has run.
    pub(crate) fn record(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Option<Vec<ID3D12Resource>> {
        if !super::shown() {
            return None;
        }
        let texel = texel(format)?;
        let output = (width, height, format.0);
        let mut drawn = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
        if drawn.as_ref().is_some_and(|d| d.output != output) {
            *drawn = None;
        }
        let changed = {
            let panel = PANEL.lock().unwrap_or_else(|e| e.into_inner());
            let (number, panel) = panel.as_ref()?;
            drawn.as_ref().is_none_or(|d| d.number != *number).then(|| (*number, panel.clone()))
        };
        if let Some((number, panel)) = changed {
            // An unrenderable replacement must not freeze the old panel.
            *drawn = None;
            let s = scale(&panel, width, height);
            if s == 0 {
                return None;
            }
            let picture = raster(&panel, s);
            let picture = Overlaid { width: picture.width, height: picture.height, pixels: picture.pixels, rgba: None };
            let pitch = (u64::from(picture.width) * texel.bytes() as u64)
                .next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
            let (buffer, data) =
                host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(picture.height))?;
            let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: format,
                    Width: picture.width,
                    Height: picture.height,
                    Depth: 1,
                    RowPitch: pitch as u32,
                },
            };
            // SAFETY: the new mapped buffer holds pitch bytes for each row.
            unsafe { encode(&picture, texel, data, pitch as usize) };
            *drawn = Some(Drawn { output, buffer, footprint, number });
        }
        let d = drawn.as_ref()?;
        let f = d.footprint.Footprint;
        if f.Width > width || f.Height > height {
            return None;
        }
        let (x, y) = ((width - f.Width) / 2, (height - f.Height) / 2);
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(&d.buffer) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: d.footprint },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(back) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        // SAFETY: an open list; the back buffer is a copy destination and
        // holds the footprint at (x, y); the caller keeps the buffer until
        // the list has run.
        unsafe { list.CopyTextureRegion(&to, x, y, 0, &from, None) };
        Some(vec![d.buffer.clone()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_hit_testing_follows_the_rendered_grid() {
        let panel = Panel {
            columns: 76,
            rows: vec![
                Row { band: Band::Title, spans: vec![] },
                Row { band: Band::Rule, spans: vec![] },
                Row { band: Band::Slider { selected: true, start: 34, end: 57, mark: u16::MAX }, spans: vec![] },
            ],
        };
        for (width, height) in [(1280, 720), (1920, 1080), (3840, 2160), (3440, 1440)] {
            let s = scale(&panel, width, height);
            let image = raster(&panel, s);
            let x = (MARGIN + 57 * CELL_W) * s;
            let y = (1 + TITLE_H + RULE_H + ROW_H / 2) * s;
            assert_eq!(image.pixels[(y * image.width + x) as usize], PALETTE.fg);
            let u = ((width - image.width) / 2 + x) as f32 / width as f32;
            let v = ((height - image.height) / 2 + y) as f32 / height as f32;
            let column = slider_column(&panel, (width, height), [u, v], false).unwrap();
            assert!((column - 57.0).abs() < 0.001);
            assert_eq!(slider_column(&panel, (width, height), [u, 0.0], false), None);
            assert_eq!(slider_column(&panel, (width, height), [u, 0.0], true), Some(column));
        }
        assert_eq!(slider_column(&panel, (800, 600), [0.5; 2], true), None);
    }

    #[test]
    fn accented_letters_are_drawn_from_a_letter_and_a_mark() {
        for c in "\u{e1}\u{e9}\u{ed}\u{f3}\u{fa}\u{e2}\u{ea}\u{f4}\u{e3}\u{f5}\u{e0}\u{e7}\u{c1}\u{c9}\u{d3}\u{c3}\u{d5}\u{c7}".chars() {
            assert_eq!(font::pieces(c).len(), 2, "{c}");
        }
        assert_eq!(font::pieces('a').len(), 1);
    }
}
