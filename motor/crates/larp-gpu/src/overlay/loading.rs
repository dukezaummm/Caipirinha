//! The loading screen of the start's hold (`LARP_LOADING_SCREEN`, on by default since 0.4.3; `0`, `off`, `false` or `no` turn it off): while the
//! title is held at its menu for its pipelines, a dark ground with a soft lime glow over the
//! whole output and, in its middle, a spinner turning once every two seconds around the share
//! made, "Loading cached pipelines" under it and the count made out of the whole. The count and
//! the share are the progress thread's own (`pipeline::make`), nothing is made up; it shows and
//! hides when the bar at the top would.
//!
//! The texts are drawn by the progress thread (GDI, Windows' own fonts) when the count or the
//! output changes; at each present the spinner is laid over them ([`Content::Animated`]), at
//! most 60 times a second. The ground is painted once for an output.
//!
//! [`Content::Animated`]: super::Content::Animated

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use super::painted::canvas::{Align, Canvas, Face};

/// The accent (lime).
const CYAN: [u8; 3] = [163, 230, 53];
/// The share's figure.
const LIGHT: [u8; 3] = [237, 237, 235];
/// The line of text and the whole's count.
const DIM: [u8; 3] = [142, 142, 138];
/// The spinner's track, dark and discreet.
const TRACK: [u8; 3] = [34, 42, 28];
/// The ground away from the glow, and what the glow adds at its middle.
const GROUND: [f32; 3] = [3.0, 4.0, 2.0];
const GLOW: [f32; 3] = [13.0, 20.0, 3.0];

/// The output's height the layout is drawn for; it scales with the output's own.
const REF_H: f32 = 1080.0;
/// The spinner's diameter and stroke at [`REF_H`].
const DIAMETER: f32 = 104.0;
const STROKE: f32 = 4.5;
/// The arc's length, in turns.
const ARC: f32 = 0.2;
/// One turn every this many ticks, 60 ticks a second: once every two seconds.
const TICKS_A_TURN: u64 = 120;
const TICKS_A_SECOND: u64 = 60;

/// Whether the loading screen is on (`LARP_LOADING_SCREEN`; on unless turned off).
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked(std::env::var("LARP_LOADING_SCREEN").ok().as_deref()))
}

fn asked(value: Option<&str>) -> bool {
    !value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// The share of `of` that `made` is, as a whole percent: rounded, 100 only once all are made
/// (the bar at the top's figure); 0 while there is nothing to make yet.
pub(crate) fn percent(made: u64, of: u64) -> u64 {
    if of == 0 {
        return 0;
    }
    let full = u64::from(u16::MAX);
    let filled = made.min(of) * full / of;
    ((filled * 100 + full / 2) / full).min(if filled < full { 99 } else { 100 })
}

/// `n` with its thousands set apart as the language `tag` writes them.
fn grouped(n: u64, tag: &str) -> String {
    let mark = match tag {
        "en" | "zh-CN" | "zh-TW" => ',',
        "fr" | "ru" | "pl" => ' ',
        _ => '.',
    };
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(mark);
        }
        out.push(c);
    }
    out
}

/// The texts drawn for one output and count, and where the spinner goes on them.
struct Layer {
    output: (u32, u32),
    made: u64,
    of: u64,
    language: &'static str,
    width: u32,
    height: u32,
    /// Straight-alpha pixels, see-through but for the texts.
    pixels: Vec<[u8; 4]>,
    ring: Ring,
}

/// The spinner: its middle, the radius of its stroke's middle line and the stroke's width, in
/// the layer's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ring {
    x: f32,
    y: f32,
    radius: f32,
    stroke: f32,
}

static SHOWING: AtomicBool = AtomicBool::new(false);
/// The output the screen was last painted for, as `width << 32 | height` (0: none yet).
static OUTPUT: AtomicU64 = AtomicU64::new(0);
static LAYER: Mutex<Option<Arc<Layer>>> = Mutex::new(None);

fn output() -> (u32, u32) {
    match OUTPUT.load(Ordering::Relaxed) {
        0 => (1920, 1080),
        v => ((v >> 32) as u32, v as u32),
    }
}

fn note_output(width: u32, height: u32) {
    OUTPUT.store((u64::from(width) << 32) | u64::from(height), Ordering::Relaxed);
}

/// Shows the screen (from the next present) with `made` out of `of`, or keeps it with them: the
/// texts are drawn again only when the count, the output or the language changed. Called by
/// the progress thread at each of its looks while the start is held.
pub(crate) fn show(made: u64, of: u64) {
    let output = output();
    let language = "pt-BR";
    let stale = LAYER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_none_or(|l| {
        (l.output, l.made, l.of, l.language) != (output, made, of, language)
    });
    if stale {
        let layer = Arc::new(layer(made, of, output, language));
        *LAYER.lock().unwrap_or_else(|e| e.into_inner()) = Some(layer);
    }
    if !SHOWING.swap(true, Ordering::AcqRel) {
        super::put_content(super::Place::HoldGround, super::Content::Painted(Arc::new(ground_painter)));
        super::put_content(super::Place::Hold, super::Content::Animated(Arc::new(spinner_painter), tick));
    }
}

/// Hides the screen from the next present, and lets go of what drew it.
pub(crate) fn hide() {
    if SHOWING.swap(false, Ordering::AcqRel) {
        super::take_away(super::Place::HoldGround);
        super::take_away(super::Place::Hold);
        super::copy::forget(super::Place::HoldGround);
        super::copy::forget(super::Place::Hold);
        *LAYER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        super::painted::canvas::release();
    }
}

/// The ticks since the screen was first shown, 60 a second.
fn tick() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    (START.get_or_init(Instant::now).elapsed().as_millis() as u64) * TICKS_A_SECOND / 1000
}

/// The spinner's angle at `tick`, in turns from the top, clockwise.
fn turn(tick: u64) -> f32 {
    (tick % TICKS_A_TURN) as f32 / TICKS_A_TURN as f32
}

/// The layout's pixels for one at [`REF_H`], for an output `height` high.
fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).clamp(0.5, 4.0)
}

/// Draws `parts` (text, size, weight, colour, how far below the line's top) side by side, the
/// whole centred on `middle` with its top at `top`: drawn on a picture of their own first, so
/// that their width is known.
fn line(canvas: &mut Canvas, middle: f32, top: f32, parts: &[(&str, f32, i32, [u8; 3], f32)]) {
    let tall = parts.iter().map(|p| p.1 * 2.0 + p.4).fold(0.0f32, f32::max).ceil() as u32 + 2;
    let wide = parts.iter().map(|p| p.0.chars().count() as f32 * p.1 * 1.4 + 8.0).sum::<f32>().ceil() as u32 + 8;
    let mut own = Canvas::new(wide, tall);
    own.face = canvas.face;
    own.k = canvas.k;
    let mut x = 0.0f32;
    for &(text, size, weight, colour, below) in parts {
        // (A text's picture keeps four pixels of room on its right.)
        x += (own.text(x, below, size, weight, colour, 1.0, Align::Left, text) - 4.0).max(0.0);
    }
    let left = (middle - x / 2.0).round() as i32;
    let top = top.round() as i32;
    for yy in 0..own.h {
        for xx in 0..own.w {
            let i = ((yy * own.w + xx) * 4) as usize;
            let p = &own.px[i..i + 4];
            if p[3] == 0 {
                continue;
            }
            let (dx, dy) = (left + xx as i32, top + yy as i32);
            if dx < 0 || dy < 0 || dx >= canvas.w as i32 || dy >= canvas.h as i32 {
                continue;
            }
            // Premultiplied, over what is there.
            let j = ((dy as u32 * canvas.w + dx as u32) * 4) as usize;
            let keep = 255 - u32::from(p[3]);
            for n in 0..4 {
                let under = u32::from(canvas.px[j + n]);
                canvas.px[j + n] = (u32::from(p[n]) + (under * keep + 127) / 255).min(255) as u8;
            }
        }
    }
}

/// The texts for `made` out of `of` on an output `(width, height)`: the share in the middle of
/// the spinner (its "%" smaller, in the accent), the line under it, and the count (the made in
/// the accent).
fn layer(made: u64, of: u64, (width, height): (u32, u32), language: &'static str) -> Layer {
    let k = scale(height);
    let diameter = DIAMETER * k;
    let stroke = STROKE * k;
    let label = "Carregando cache de pipelines";
    let w = ((460.0 * k).ceil() as u32).min(width.max(1));
    let pad = 8.0 * k;
    let ring_y = pad + diameter / 2.0 + stroke;
    let label_top = ring_y + diameter / 2.0 + stroke + 26.0 * k;
    let count_top = label_top + 26.0 * k;
    let h = ((count_top + 22.0 * k + pad).ceil() as u32).min(height.max(1));
    let mut canvas = Canvas::new(w, h);
    canvas.k = k;
    let middle = w as f32 / 2.0;
    let figure = 30.0 * k;
    let sign = 14.0 * k;
    let shown = percent(made, of).to_string();
    // The figure's cell is about 1.25 its size tall; the "%" stands on its baseline.
    line(
        &mut canvas,
        middle,
        ring_y - figure * 0.62,
        &[(&shown, figure, 400, LIGHT, 0.0), ("%", sign, 400, CYAN, (figure - sign) * 0.92)],
    );
    canvas.face = match language {
        "zh-CN" => Face::Han,
        "zh-TW" => Face::HanTraditional,
        _ => Face::Plain,
    };
    line(&mut canvas, middle, label_top, &[(label, 15.0 * k, 400, DIM, 0.0)]);
    canvas.face = Face::Plain;
    let count = 12.0 * k;
    let (made_text, of_text) = (grouped(made, language), grouped(of, language));
    line(
        &mut canvas,
        middle,
        count_top,
        &[(&made_text, count, 400, CYAN, 0.0), (" / ", count, 400, DIM, 0.0), (&of_text, count, 400, DIM, 0.0)],
    );
    Layer {
        output: (width, height),
        made,
        of,
        language,
        width: w,
        height: h,
        pixels: super::painted::straight(&canvas.px),
        ring: Ring { x: middle, y: ring_y, radius: diameter / 2.0, stroke },
    }
}

/// `colour` at `alpha` over the straight-alpha pixel `p`.
fn over(p: &mut [u8; 4], colour: [u8; 3], alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let a = alpha.min(1.0);
    let under = f32::from(p[3]) / 255.0 * (1.0 - a);
    let out = a + under;
    for n in 0..3 {
        p[n] = ((f32::from(colour[n]) * a + f32::from(p[n]) * under) / out).round().clamp(0.0, 255.0) as u8;
    }
    p[3] = (out * 255.0).round() as u8;
}

/// The spinner on `pixels` (`width` wide): the track round the whole ring, and the arc over it
/// from `turn` (turns from the top, clockwise) on for [`ARC`], both with round ends and
/// antialiased by how much of each pixel the stroke covers.
fn spin(pixels: &mut [[u8; 4]], width: u32, ring: Ring, turn: f32) {
    use std::f32::consts::TAU;
    let half = ring.stroke / 2.0;
    let reach = ring.radius + half + 1.0;
    let height = pixels.len() as u32 / width.max(1);
    let (x0, x1) = ((ring.x - reach).floor().max(0.0) as u32, ((ring.x + reach).ceil() as u32).min(width));
    let (y0, y1) = ((ring.y - reach).floor().max(0.0) as u32, ((ring.y + reach).ceil() as u32).min(height));
    // The arc's ends, as points on the ring.
    let end = |t: f32| {
        let a = t * TAU;
        (ring.x + ring.radius * a.sin(), ring.y - ring.radius * a.cos())
    };
    let (start, stop) = (end(turn), end(turn + ARC));
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (px - ring.x, py - ring.y);
            let d = (dx * dx + dy * dy).sqrt();
            let off_ring = (d - ring.radius).abs();
            let track = (half - off_ring + 0.5).clamp(0.0, 1.0);
            if track <= 0.0 && off_ring > half + 1.0 {
                continue;
            }
            // How far along from the arc's start, in turns, clockwise from the top.
            let along = ((dx.atan2(-dy) / TAU) - turn).rem_euclid(1.0);
            let from_arc = if along <= ARC {
                off_ring
            } else {
                let to = |(ex, ey): (f32, f32)| ((px - ex).powi(2) + (py - ey).powi(2)).sqrt();
                to(start).min(to(stop))
            };
            let arc = (half - from_arc + 0.5).clamp(0.0, 1.0);
            let p = &mut pixels[(y * width + x) as usize];
            over(p, TRACK, track);
            over(p, CYAN, arc);
        }
    }
}

/// The middle of the screen for an output `width` x `height`: the texts drawn for it with the
/// spinner at this tick, or none until the progress thread has drawn them for this output.
fn spinner_painter(width: u32, height: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    note_output(width, height);
    let layer = LAYER.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    if layer.output != (width, height) {
        return None;
    }
    let mut pixels = layer.pixels.clone();
    spin(&mut pixels, layer.width, layer.ring, turn(tick()));
    Some((layer.width, layer.height, pixels))
}

/// The ground for an output `width` x `height`: dark, with a soft cyan glow in its middle
/// that fades out (a gaussian, figured by rows and columns apart), opaque, with a little
/// ordered dither so that the fade shows no bands.
fn ground_painter(width: u32, height: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if width == 0 || height == 0 {
        return None;
    }
    let reach = 0.25 * height as f32;
    let fade = |n: u32, of: u32| {
        let d = (n as f32 + 0.5 - of as f32 / 2.0) / reach;
        (-d * d).exp()
    };
    let across: Vec<f32> = (0..width).map(|x| fade(x, width)).collect();
    const BAYER: [[f32; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        let down = fade(y, height);
        let bayer = &BAYER[(y % 4) as usize];
        for (x, &a) in across.iter().enumerate() {
            let glow = a * down;
            let dither = (bayer[x % 4] + 0.5) / 16.0;
            let c = |n: usize| (GROUND[n] + GLOW[n] * glow + dither).floor().clamp(0.0, 255.0) as u8;
            pixels.push([c(0), c(1), c(2), 255]);
        }
    }
    Some((width, height, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_is_on_unless_turned_off() {
        assert!(asked(None));
        assert!(asked(Some("")));
        assert!(asked(Some(" ON ")));
        assert!(asked(Some("1")));
        assert!(!asked(Some("0")));
        assert!(!asked(Some("off")));
        assert!(!asked(Some(" False ")));
        assert!(!asked(Some("no")));
    }

    /// The share is the bar's: rounded, 99 until the last is made, 0 with nothing to make.
    #[test]
    fn the_share_is_rounded_and_full_only_at_the_end() {
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(0, 100), 0);
        assert_eq!(percent(5715, 83669), 7);
        assert_eq!(percent(999, 1000), 99);
        assert_eq!(percent(1000, 1000), 100);
        assert_eq!(percent(2000, 1000), 100);
    }

    #[test]
    fn counts_are_grouped_as_the_language_writes_them() {
        assert_eq!(grouped(5715, "pt-BR"), "5.715");
        assert_eq!(grouped(83669, "en"), "83,669");
        assert_eq!(grouped(1234567, "fr"), "1 234 567");
        assert_eq!(grouped(999, "de"), "999");
        assert_eq!(grouped(0, "ru"), "0");
    }

    /// One turn every two seconds, at 60 ticks a second.
    #[test]
    fn the_spinner_turns_once_every_two_seconds() {
        assert_eq!(turn(0), 0.0);
        assert_eq!(turn(60), 0.5);
        assert_eq!(turn(120), 0.0);
        assert_eq!(TICKS_A_TURN / TICKS_A_SECOND, 2);
    }

    /// The ring: the track all round, the arc in the accent from the turn on, nothing in the
    /// middle or past the stroke, and the arc moves with the turn.
    #[test]
    fn the_spinner_draws_its_track_and_arc_where_the_turn_puts_them() {
        let (w, h) = (140u32, 140u32);
        let ring = Ring { x: 70.0, y: 70.0, radius: 52.0, stroke: 4.5 };
        let at = |turn: f32, x: u32, y: u32| {
            let mut pixels = vec![[0u8; 4]; (w * h) as usize];
            spin(&mut pixels, w, ring, turn);
            pixels[(y * w + x) as usize]
        };
        // The top of the ring (turn 0's start, a little along it): the accent, opaque.
        let top = at(0.0, 80, 18);
        assert_eq!(top[3], 255);
        assert_eq!([top[0], top[1], top[2]], CYAN);
        // The bottom (half a turn away): the track.
        let bottom = at(0.0, 70, 121);
        assert_eq!([bottom[0], bottom[1], bottom[2], bottom[3]], [TRACK[0], TRACK[1], TRACK[2], 255]);
        // Half a turn on, they swap.
        assert_eq!(&at(0.5, 60, 121)[..3], &CYAN);
        assert_eq!(&at(0.5, 70, 18)[..3], &TRACK);
        // The middle and the corners are left see-through.
        assert_eq!(at(0.0, 70, 70)[3], 0);
        assert_eq!(at(0.0, 0, 0)[3], 0);
        // The stroke's edge is antialiased.
        let mut pixels = vec![[0u8; 4]; (w * h) as usize];
        spin(&mut pixels, w, ring, 0.0);
        assert!(pixels.iter().any(|p| p[3] > 0 && p[3] < 255));
    }

    /// The ground is opaque and dark, brightest (in lime) at its middle and fading out.
    #[test]
    fn the_ground_glows_in_its_middle_and_is_dark_at_the_edges() {
        let (w, h) = (320u32, 180u32);
        let (pw, ph, pixels) = ground_painter(w, h).expect("painted");
        assert_eq!((pw, ph), (w, h));
        assert!(pixels.iter().all(|p| p[3] == 255));
        let middle = pixels[((h / 2) * w + w / 2) as usize];
        let corner = pixels[0];
        assert!(middle[1] >= 20 && middle[0] >= 13 && middle[2] <= 6, "{middle:?}");
        assert!(corner.iter().take(3).all(|&c| c <= 8), "{corner:?}");
        assert!(middle[1] > corner[1] + 15);
    }

    /// Nothing is shown in the middle until the texts were drawn for the output asked; then the
    /// picture is the layer's size with the spinner on it.
    #[test]
    fn the_middle_waits_for_texts_drawn_for_its_output() {
        let ring = Ring { x: 50.0, y: 50.0, radius: 40.0, stroke: 4.0 };
        let layer = Layer {
            output: (1280, 720),
            made: 1,
            of: 2,
            language: "en",
            width: 100,
            height: 140,
            pixels: vec![[0; 4]; 100 * 140],
            ring,
        };
        *LAYER.lock().unwrap() = Some(Arc::new(layer));
        assert!(spinner_painter(1920, 1080).is_none());
        assert_eq!(output(), (1920, 1080));
        let (w, h, pixels) = spinner_painter(1280, 720).expect("painted");
        assert_eq!((w, h), (100, 140));
        assert!(pixels.iter().any(|p| p[3] == 255));
        assert_eq!(output(), (1280, 720));
        *LAYER.lock().unwrap() = None;
    }

    /// The whole screen at several outputs' sizes, written where `LARP_PANEL_PICTURES` says
    /// (nothing is written without it).
    #[test]
    fn pictures() {
        let Some(dir) = std::env::var_os("LARP_PANEL_PICTURES") else {
            return;
        };
        for (w, h, made, of, language) in [
            (1920u32, 1080u32, 5715u64, 83669u64, "pt-BR"),
            (1280, 720, 41000, 83669, "en"),
            (2560, 1440, 83000, 83669, "zh-CN"),
            (3840, 2160, 120, 900, "pl"),
        ] {
            let (_, _, mut px) = ground_painter(w, h).expect("ground");
            let layer = layer(made, of, (w, h), language);
            let mut front = layer.pixels.clone();
            spin(&mut front, layer.width, layer.ring, 0.95);
            let (x0, y0) = ((w - layer.width) / 2, (h - layer.height) / 2);
            for y in 0..layer.height {
                for x in 0..layer.width {
                    let [r, g, b, a] = front[(y * layer.width + x) as usize];
                    let d = &mut px[((y0 + y) * w + x0 + x) as usize];
                    let mix = |o: u8, c: u8| ((u32::from(c) * u32::from(a) + u32::from(o) * (255 - u32::from(a))) / 255) as u8;
                    *d = [mix(d[0], r), mix(d[1], g), mix(d[2], b), 255];
                }
            }
            let mut out = format!("P6 {w} {h} 255\n").into_bytes();
            out.extend(px.iter().flat_map(|p| [p[0], p[1], p[2]]));
            std::fs::write(std::path::Path::new(&dir).join(format!("loading-{w}x{h}.ppm")), out).expect("written");
        }
        // The line in Chinese, in the face drawn for it.
        let mut canvas = Canvas::new(400, 60);
        canvas.face = Face::Han;
        line(&mut canvas, 200.0, 10.0, &[("正在加载管线缓存", 15.0, 400, DIM, 0.0)]);
        let px = super::super::painted::straight(&canvas.px);
        let mut out = b"P6 400 60 255\n".to_vec();
        out.extend(px.iter().flat_map(|p| [p[0], p[1], p[2]].map(|c| (u32::from(c) * u32::from(p[3]) / 255) as u8)));
        std::fs::write(std::path::Path::new(&dir).join("loading-han.ppm"), out).expect("written");
    }
}
