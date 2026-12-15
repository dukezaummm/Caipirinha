//! The small performance panel. In the default look (the default) a compact dark box: a
//! "PERFORMANCE" heading with the Caipirinha symbol at its right and a light line under both; under
//! it the frame rate, large, in its colour, and beside it, past a thin bar, the frame time and the
//! 1 % low (unless hidden) and, with frame generation, the rate shown. With
//! `LARP_PERF_PANEL_LOOK=classic`, one line in the style of the others.

use super::super::panels::{self, Part};
use super::canvas::{Align, Canvas};
use super::paint::{Snapshot, tones};

/// The reference's height: layouts are drawn for a screen of this many pixels and scaled to the
/// screen's own.
const REF_H: f32 = 941.0;

/// Reference units to pixels for a screen `height` high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5)
}

/// The small panel, painted for a screen `height` high, its ground included.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    if super::super::classic_corner() { paint_classic(s, height) } else { paint_box(s, height) }
}

/// The box's colours: its ground (with how solid it is), the line around it, the heading's line,
/// the bar between the rate and the figures, the labels and the figures.
const GROUND: [u8; 3] = [15, 16, 19];
const EDGE: [u8; 3] = [92, 95, 102];
const LINE: [u8; 3] = [214, 216, 220];
const LABEL: [u8; 3] = [150, 152, 158];
const FIGURE: [u8; 3] = [236, 236, 234];

/// How much of the heading's shield shows: a faint mark, not a figure (the medium panel's too).
const SHIELD_SHOWS: f32 = 0.92;
/// The shield's height (reference units): about the heading's band.
const SHIELD: f32 = 18.0;

/// The box (reference units): its sides' room, the heading's text and line, the rate's size and
/// the figures' beside it.
const PAD: f32 = 10.0;
const HEAD: f32 = 11.0;
const HEAD_LINE: f32 = 24.0;
const BODY: f32 = 30.0;
const RATE: f32 = 30.0;
const SMALL: f32 = 11.0;
const BOTTOM: f32 = 70.0;
const ROUND: f32 = 7.0;

/// The default box: the heading and the shield, a line, the rate and the figures beside it.
fn paint_box(s: &Snapshot, height: u32) -> Canvas {
    let k = scale(height) * panels::scale();
    let accent = tones(false).2;
    // The figures beside the rate, a line each: its label and its value.
    let mut lines: Vec<(&str, String, [u8; 3])> = Vec::new();
    if panels::shows(Part::SmallDetail) {
        lines.push(("MS", format!("{:.1}", s.frame_ms), FIGURE));
        if s.counted {
            lines.push(("1%", format!("{:.0}", s.low1_fps), FIGURE));
        }
    }
    if s.generation.0 > 1 {
        lines.push(("FG", format!("{:.0}", s.screen_fps), accent));
    }
    // Drawn on a wide picture first, then cut to what it took.
    let mut c = Canvas::new((600.0 * k).ceil() as u32, (BOTTOM * k).ceil() as u32);
    c.k = k;
    let head = c.text(PAD * k, 4.0 * k, HEAD * k, 600, [255, 255, 255], 1.0, Align::Left, "DESEMPENHO") / k;
    let shield = crate::overlay::logo::symbol((SHIELD * k).round().max(1.0) as u32);
    let shield_w = shield.0 as f32 / k;
    // The rate, large, and "FPS" on its baseline.
    let colour = super::super::perf::rate_colour(s.fps);
    let rate = if s.fps > 0.0 { format!("{:.0}", s.fps) } else { "--".to_owned() };
    let mut x = PAD;
    x += c.text(x * k, (BODY - 4.0) * k, RATE * k, 600, colour, 1.0, Align::Left, &rate) / k;
    x += 4.0;
    x += c.text(x * k, (BODY + 15.0) * k, SMALL * k, 600, LABEL, 1.0, Align::Left, "FPS") / k;
    if !lines.is_empty() {
        // The bar between, and the figures a line each in the middle of the rate's height.
        x += 9.0;
        let bar = x;
        x += 9.0;
        let step = if lines.len() > 2 { 12.5 } else { 15.0 };
        let first = BODY + 17.5 - step * lines.len() as f32 / 2.0;
        // The labels in a column, the values in another after the widest.
        let mut labels = 0.0f32;
        for (n, (label, _, _)) in lines.iter().enumerate() {
            let y = (first + step * n as f32) * k;
            labels = labels.max(c.text(x * k, y, SMALL * k, 600, LABEL, 1.0, Align::Left, label) / k);
        }
        let values = x + labels + 5.0;
        let mut widest = 0.0f32;
        for (n, (_, value, tone)) in lines.iter().enumerate() {
            let y = (first + step * n as f32) * k;
            widest = widest.max(c.text(values * k, y, SMALL * k, 600, *tone, 1.0, Align::Left, value) / k);
        }
        c.rect(bar * k, (BODY + 3.0) * k, (bar + 1.0) * k, (BODY + 33.0) * k, LINE, 0.28);
        x = values + widest;
    }
    let w = (x.max(head + 12.0 + shield_w) + PAD).ceil();
    let (pw, ph) = ((w * k).ceil() as u32, (BOTTOM * k).ceil() as u32);
    let mut out = Canvas::new(pw.min(c.w), ph);
    out.k = k;
    for row in 0..ph {
        let from = (row * c.w * 4) as usize;
        let to = (row * out.w * 4) as usize;
        out.px[to..to + (out.w * 4) as usize].copy_from_slice(&c.px[from..from + (out.w * 4) as usize]);
    }
    // The shield at the heading's right, in the middle of the band above the line, and the line
    // under the heading across the box: two whole pixels at 1080p, as the medium panel's.
    let (sx, sy) = (((w - PAD) * k - shield.0 as f32).round() as i32, ((HEAD_LINE * k - shield.1 as f32) / 2.0).round() as i32);
    out.image(sx, sy, shield.0, shield.1, &shield.2, SHIELD_SHOWS);
    let line = (HEAD_LINE * k).round();
    out.rect(1.0 * k, line, (w - 1.0) * k, line + rule_px(k), LINE, 0.85);
    glass(&mut out, ROUND * k, k);
    out
}

/// The heading's line, in whole pixels: two at 1080p, more on a larger screen.
fn rule_px(k: f32) -> f32 {
    (1.75 * k).round().max(2.0)
}

/// How solid the box's ground is: from 0.62 at the menu's lightest shade to 0.98 at its darkest
/// (0.80 by default), as the medium panel's.
fn ground_alpha() -> f32 {
    0.62 + 0.36 * panels::opacity()
}

/// The box's ground under what is painted (premultiplied): [`GROUND`], a little lighter at the
/// top, see-through by [`ground_alpha`], corners rounded to `radius` pixels, and a faint line
/// around it a reference unit (`k` pixels) wide.
fn glass(c: &mut Canvas, radius: f32, k: f32) {
    let (w, h) = (c.w, c.h);
    let (fw, fh) = (w as f32, h as f32);
    let r = radius.min(fw / 2.0).min(fh / 2.0).max(0.0);
    let solid = ground_alpha();
    let edge = k.max(1.0);
    for y in 0..h {
        let fy = (y as f32 + 0.5) / fh;
        let lift = 8.0 * (1.0 - fy);
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (cx, cy) = (px.clamp(r, fw - r), py.clamp(r, fh - r));
            // How far in from the box's outline: past the corners' arcs, and from the sides.
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let inside = (r - d).min(px).min(py).min(fw - px).min(fh - py);
            let cover = (r - d + 0.5).clamp(0.0, 1.0).min((inside + 0.5).clamp(0.0, 1.0));
            if cover <= 0.0 {
                continue;
            }
            let on_edge = (edge - inside + 0.5).clamp(0.0, 1.0);
            let g = GROUND.map(|v| f32::from(v) + lift);
            let colour: [f32; 3] = std::array::from_fn(|n| g[n] + (f32::from(EDGE[n]) - g[n]) * on_edge);
            let a = cover * (solid + (0.9 - solid).max(0.0) * on_edge);
            let i = ((y * w + x) * 4) as usize;
            let over = f32::from(c.px[i + 3]) / 255.0;
            let under = a * (1.0 - over);
            for n in 0..3 {
                c.px[i + n] = (f32::from(c.px[i + n]) + under * colour[n]).round().min(255.0) as u8;
            }
            c.px[i + 3] = ((over + under) * 255.0).round().min(255.0) as u8;
        }
    }
}

/// The classic small panel: one line in the medium panel's style, the frame rate (and with frame
/// generation the rate shown), then unless hidden the frame time and the 1 % low. Its ground is
/// `painted`'s.
fn paint_classic(s: &Snapshot, height: u32) -> Canvas {
    let k = scale(height) * panels::scale();
    let (white, label, accent) = tones(true);
    let mut parts: Vec<(String, i32, [u8; 3])> = vec![
        (format!("{:.0}", s.fps), 600, white),
        ("FPS".into(), 400, label),
    ];
    if s.generation.0 > 1 {
        parts.push(("FG".into(), 400, label));
        parts.push((format!("{:.0}", s.screen_fps), 600, accent));
    }
    if panels::shows(Part::SmallDetail) {
        parts.push((format!("{:.1}", s.frame_ms), 600, white));
        parts.push(("ms".into(), 400, label));
        if s.counted {
            parts.push(("1%".into(), 400, label));
            parts.push((format!("{:.0}", s.low1_fps), 600, white));
        }
    }
    let size = 18.0;
    let pad = 14.0;
    let gaps: Vec<f32> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                0.0
            } else if p.1 == 600
                && parts[i - 1].1 == 400
                && parts[i - 1].0 != "FG"
                && parts[i - 1].0 != "1%"
            {
                14.0
            } else {
                6.0
            }
        })
        .collect();
    // Drawn on a wide picture first, then cut to what it took: the same room at both ends.
    let h = ((16.0 + 18.0) * k).ceil() as u32;
    let mut c = Canvas::new((1400.0 * k).ceil() as u32, h);
    c.k = k;
    let mut x = pad;
    for (i, (t, weight, colour)) in parts.iter().enumerate() {
        x += gaps[i];
        // (Each text's middle on the box's: the figures are drawn larger than the size asked,
        // `canvas::FIGURES`, and Bahnschrift sits a little lower in its cell.)
        let (drawn, lift) = if *weight >= 600 {
            (size * super::canvas::FIGURES, 1.5)
        } else {
            (size, 0.0)
        };
        let mid = (8.0 + 9.0) - lift;
        x += c.text(
            x * k,
            (mid - drawn * 0.62) * k,
            size * k,
            *weight,
            *colour,
            1.0,
            Align::Left,
            t,
        ) / k;
    }
    let w = (((x + pad) * k).ceil() as u32).min(c.w);
    let mut out = Canvas::new(w, h);
    out.k = k;
    for row in 0..h {
        let from = (row * c.w * 4) as usize;
        let to = (row * w * 4) as usize;
        out.px[to..to + (w * 4) as usize].copy_from_slice(&c.px[from..from + (w * 4) as usize]);
    }
    out
}
