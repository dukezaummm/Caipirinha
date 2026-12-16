//! Panels of text the layer draws over the frame it presents: the settings
//! menu (`larp_hle::settings`) in the middle, the performance panel
//! ([`perf`]) in a corner, and the pipelines' progress
//! (`crate::pipeline`) in the middle of the top, each shown and hidden on
//! its own.
//! Drawn on the host side, at the output size, after the title's frame is
//! copied into the swap chain's buffer.
//!
//! A panel is opaque. It is drawn into pixels on the processor once per
//! change of its content, into an upload buffer of its own, and each
//! present while it shows copies that buffer into the back buffer
//! (`CopyTextureRegion`), on either path a picture reaches the swap chain
//! by (`Host::present`, and frame generation's own presents). With none
//! shown, the present reads one flag and nothing else is done; nothing runs
//! on the recording threads.

pub mod advisor;
mod font;
pub(crate) mod loading;
mod logo;
pub mod perf;
mod painted;
pub mod panels;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The colour of a span of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Heading,
    Text,
    Dim,
    /// A value as it stands.
    Value,
    /// A value fixed elsewhere (by the environment), or one to look at (the
    /// performance panel's memory near its budget).
    Fixed,
    /// A label before its value (the performance panel's).
    Label,
    /// "Takes effect at once".
    Now,
    /// "Takes effect at the next start".
    Later,
    /// A colour of its own (the performance panel's memory pools).
    Rgb([u8; 3]),
}

/// What a row is, which sets its height and its background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Band {
    Plain,
    /// The panel's title row.
    Title,
    /// The performance panel's heading: its first span in bold, the Caipirinha
    /// symbol at the right ([`logo`]) and a light line across under both.
    Header,
    /// The row the cursor is on.
    Selected,
    /// A thin row with a line across.
    Rule,
    /// A bar graph across the row, oldest bar first, the newest against
    /// the right margin: each bar's height (255 the row's) and colour.
    /// With spans, the graph stands in a box with a line around it and the
    /// spans are its scale, from the top down at its left.
    Bars(Vec<(u8, Tone)>),
    /// A row of two lines' height whose first span is drawn at twice the
    /// size (each of its characters takes two columns); the other spans
    /// stand on its baseline.
    Head,
    /// A thin bar across the row, `thick` pixels high before scaling, a
    /// pixel below the row's top: a dim track, the parts laid on it from
    /// the left (each's length in 65,535ths of the track, and its colour),
    /// and a light mark across the row's height at `mark` (the same
    /// scale). The row is three pixels higher than the bar. Its spans are
    /// not drawn. With `segments` above 0 the track is that many blocks
    /// with a thin gap (the ground) between them, and a block is lit, in
    /// the colour of the part over its middle, only once the parts reach
    /// its end; the others keep the track's colour. 0: one continuous bar.
    /// Without `track` the dim track is left out: only the parts are drawn
    /// (the performance panel's bar under each pool).
    Meter { parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8, segments: u8, track: bool },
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

/// The columns kept clear between a row's left text and a value held
/// against its right edge, by [`Panel::fit`].
const FIT_GAP: u16 = 2;

impl Panel {
    /// Widens the panel to what its rows need, at least `least` columns, and
    /// moves every span held against the right edge (its last column the
    /// edge's) out with it. A row needs a span that ends past the edge, and
    /// a value at the edge [`FIT_GAP`] columns clear of the text before it.
    /// The panels lay their values against a width their English labels fit
    /// in; translated labels run longer ("não nomeada por nenhum pool" is 27
    /// columns of a 30-column panel), and a fixed width drew them under their
    /// values. A head row's first span takes two columns a character.
    pub fn fit(mut self, least: u16) -> Self {
        let edge = self.columns;
        let width = |row: &Row, i: usize| {
            let big = if row.band == Band::Head && i == 0 { 2 } else { 1 };
            row.spans[i].text.chars().count() as u16 * big
        };
        let mut wanted = edge.max(least);
        for row in &self.rows {
            if matches!(row.band, Band::Bars(_) | Band::Meter { .. } | Band::Rule) {
                continue;
            }
            let mut spans: Vec<(u16, u16)> =
                (0..row.spans.len()).map(|i| (row.spans[i].column, row.spans[i].column + width(row, i))).collect();
            spans.sort_unstable();
            let mut reach = 0u16;
            for (start, end) in spans {
                if end == edge && start > 0 && reach > 0 {
                    // Moved out by what it lacks, it ends that far past the edge.
                    wanted = wanted.max(edge + (reach + FIT_GAP).saturating_sub(start));
                } else {
                    wanted = wanted.max(end);
                }
                reach = reach.max(end);
            }
        }
        let moved = wanted - edge;
        if moved > 0 {
            for row in &mut self.rows {
                for i in 0..row.spans.len() {
                    if row.spans[i].column + width(row, i) == edge && row.spans[i].column > 0 {
                        row.spans[i].column += moved;
                    }
                }
            }
        }
        self.columns = wanted;
        self
    }
}

/// A place a panel is drawn at, each with a panel of its own: the middle
/// of the output (unused now: the settings menu is [`crate::textmenu`]'s), its top left corner
/// ([`show_painted_in_corner`]), the middle of its top ([`show_at_top`]), and the
/// loading screen of the start's hold ([`loading`]): its ground over the
/// whole output and, over it, what moves in its middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Middle = 0,
    Corner = 1,
    Top = 2,
    HoldGround = 3,
    Hold = 4,
    /// The performance advisor's alert or limiter bar ([`advisor`]), in the
    /// middle of the top too, below the panel at [`Place::Top`] while that
    /// one shows (the startup progress bar is never covered). Never over
    /// the F9 panel: beside it, or under it; not drawn while the menu shows.
    Alert = 5,
}

/// The places in the order they are drawn: the loading screen first, so
/// that the menu and the panels stand over it.
const PLACES: [Place; 6] = [Place::HoldGround, Place::Hold, Place::Middle, Place::Corner, Place::Top, Place::Alert];

/// A place's panel: whether it shows, and the panel with its number (one
/// more at each show, over all places).
struct Slot {
    shown: AtomicBool,
    panel: Mutex<Option<(u64, Content)>>,
}

/// Paints a picture for an output `width` x `height`: its size and its
/// pixels (RGBA in display values, rows top to bottom; the alpha is how
/// solid each pixel is over the frame), or none if it does not fit.
pub type Painter = std::sync::Arc<dyn Fn(u32, u32) -> Option<(u32, u32, Vec<[u8; 4]>)> + Send + Sync>;

/// What a place shows: a panel of text, a picture painted by its owner, or
/// one painted again at each present whose tick (the second function) is
/// not the one last painted at, while it shows (the loading screen's
/// spinner).
#[derive(Clone)]
enum Content {
    Panel(Panel),
    Painted(Painter),
    Animated(Painter, fn() -> u64),
}

static SLOTS: [Slot; 6] = [const { Slot { shown: AtomicBool::new(false), panel: Mutex::new(None) } }; 6];
/// Whether any panel shows: the one thing the present reads while none does.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Held while a place's flag and [`SHOWN`] change together, so that one
/// place hiding does not clear [`SHOWN`] while the other is being shown.
static CHANGING: Mutex<()> = Mutex::new(());
static NUMBER: AtomicU64 = AtomicU64::new(0);

fn put(place: Place, panel: Panel) {
    put_content(place, Content::Panel(panel));
}

fn put_content(place: Place, panel: Content) {
    let slot = &SLOTS[place as usize];
    let number = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    *slot.panel.lock().unwrap_or_else(|e| e.into_inner()) = Some((number, panel));
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    slot.shown.store(true, Ordering::Release);
    SHOWN.store(true, Ordering::Release);
}

fn take_away(place: Place) {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    SLOTS[place as usize].shown.store(false, Ordering::Release);
    SHOWN.store(SLOTS.iter().any(|s| s.shown.load(Ordering::Acquire)), Ordering::Release);
}

/// Shows in the corner, from the next present on, the picture `painter` paints.
pub(crate) fn show_painted_in_corner(painter: Painter) {
    put_content(Place::Corner, Content::Painted(painter));
}

/// Shows no panel in the corner from the next present on.
pub(crate) fn hide_corner() {
    take_away(Place::Corner);
}

/// Shows `panel` in the middle of the top from the next present on, in
/// place of the one shown there.
pub(crate) fn show_at_top(panel: Panel) {
    put(Place::Top, panel);
}

/// Shows no panel at the top from the next present on.
pub(crate) fn hide_top() {
    take_away(Place::Top);
}

/// Shows the advisor's `panel` under the top's from the next present on.
pub(crate) fn show_alert(panel: Panel) {
    put(Place::Alert, panel);
}

/// Shows no advisor panel from the next present on.
pub(crate) fn hide_alert() {
    take_away(Place::Alert);
}

/// Whether the settings menu shows.
pub(crate) fn menu_shown() -> bool {
    crate::textmenu::shown()
}

/// The colour of a problem the player can fix (the advisor's alerts).
pub(crate) fn danger_rgb() -> [u8; 3] {
    [235, 96, 96]
}

/// The colour of a warning.
pub(crate) fn warn_rgb() -> [u8; 3] {
    THEME.warn
}

/// The colour of what goes well.
pub(crate) fn ok_rgb() -> [u8; 3] {
    THEME.value
}

/// Whether a panel is to be drawn.
pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Acquire) || crate::textmenu::shown()
}

/// A cell of the grid before scaling: the smoothed glyph (10 x 18) and a
/// pixel of space on either side and below it.
const CELL_W: u32 = 12;
const GLYPH_H: u32 = 18;
/// Rows' heights before scaling, and the panel's margin.
const ROW_H: u32 = 26;
const TITLE_H: u32 = 34;
const RULE_H: u32 = 12;
/// The performance panel's heading: its text, the line under it, and room
/// under the line ([`HEADER_GAP`]).
const HEADER_H: u32 = 36;
const HEADER_GAP: u32 = 6;
/// The performance panel's frame rate row in the default look, its figure
/// drawn in Windows' narrow face ([`Look::vector`]).
const VECTOR_HEAD_H: u32 = 52;
/// Reference units of the small panel (`painted::small`, a 941 rows high
/// screen) for one before scaling at the corner's 1080p scale (3/4): the
/// medium panel's heading and figure are drawn at the small one's sizes.
const REF_UNIT: f32 = 1080.0 / 941.0 / 0.75;
const MARGIN: u32 = 20;

/// How a panel is drawn: the scale of its pixels, and its spacing before
/// scaling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// Pixels of the picture for one before scaling; need not be whole.
    scale: f32,
    /// Around the rows, and between the panel's sides and its text.
    margin: u32,
    /// A plain row's height.
    row: u32,
    /// A line around the panel.
    border: bool,
    /// The radius of its corners before scaling (0: square). Past the arcs
    /// the picture is see-through where it is blended over the frame; drawn
    /// solid (no blend pass) it keeps the ground there.
    round: u32,
    /// Its colours.
    palette: &'static Palette,
    /// The ground drawn as brushed metal ([`metal`]) in place of the
    /// palette's flat one.
    metal: bool,
    /// How solid the ground is (255: opaque). Below it, what is drawn on
    /// the ground (text, lines, bars) stays solid and the frame shows
    /// through the rest; it needs round corners (the picture's alpha).
    ground: u8,
    /// The heading and the frame rate row ([`Band::Header`], [`Band::Head`])
    /// drawn in Windows' narrow face (Bahnschrift, `painted::canvas`), as
    /// the small panel's, in place of the grid's font.
    vector: bool,
}

impl Look {
    /// The settings menu's, at a whole scale.
    fn menu(scale: u32) -> Look {
        Look { scale: scale as f32, margin: MARGIN, row: ROW_H, border: true, round: 0, palette: &THEME, metal: false, ground: 255, vector: false }
    }

    /// The corner panel's as it was: closer set, with no line around it
    /// (`LARP_PERF_PANEL_LOOK=classic`).
    fn corner(scale: f32) -> Look {
        Look { scale, margin: 12, row: 22, border: false, round: 0, palette: &PANEL, metal: false, ground: 255, vector: false }
    }

    /// The corner panel's in the default look (the default): a dark box
    /// the frame shows through a little ([`ground_alpha`]), round corners
    /// and a faint line around it, white figures, grey labels.
    fn corner_glass(scale: f32) -> Look {
        Look {
            palette: &GLASS,
            round: GLASS_ROUND,
            border: true,
            margin: 14,
            ground: ground_alpha(),
            vector: true,
            ..Look::corner(scale)
        }
    }

    /// The pipelines' progress at the top: the corner panel's spacing, the menu's colours.
    fn top(scale: f32) -> Look {
        Look { palette: &THEME, round: TOP_ROUND, ..Look::corner(scale) }
    }

    /// A length before scaling, in the picture's pixels.
    fn px(&self, v: u32) -> u32 {
        (v as f32 * self.scale).round() as u32
    }
}

/// A look's colours: the ground, the bands and lines, and the text's main tones.
#[derive(Debug, PartialEq)]
struct Palette {
    background: [u8; 3],
    border: [u8; 3],
    title_band: [u8; 3],
    selected_band: [u8; 3],
    rule: [u8; 3],
    mark: [u8; 3],
    heading: [u8; 3],
    text: [u8; 3],
    dim: [u8; 3],
    value: [u8; 3],
    /// [`Tone::Fixed`]'s.
    warn: [u8; 3],
}

/// The performance panel's (in the corner), as before.
const PANEL: Palette = Palette {
    background: [16, 18, 24],
    border: [58, 74, 102],
    title_band: [26, 32, 46],
    selected_band: [36, 54, 86],
    rule: [46, 54, 70],
    mark: [238, 241, 246],
    heading: [238, 241, 246],
    text: [214, 220, 230],
    dim: [128, 138, 152],
    value: [163, 230, 53],
    warn: [228, 182, 100],
};

/// The corner panel in the default look: a near black ground, white
/// figures and heading, grey labels, a light line under the heading and
/// orange for what needs a look.
const GLASS: Palette = Palette {
    background: [15, 16, 19],
    border: [74, 77, 84],
    rule: [56, 58, 64],
    mark: [214, 216, 220],
    heading: [255, 255, 255],
    text: [236, 236, 234],
    dim: [148, 150, 156],
    value: [236, 236, 234],
    warn: [255, 150, 60],
    ..THEME
};

/// The radius of the corner panel's corners in the default look, before
/// scaling.
const GLASS_ROUND: u32 = 8;

/// How solid the corner panel's ground is in the default look: from 0.62
/// at the menu's lightest shade to 0.98 at its darkest (0.80 by default).
fn ground_alpha() -> u8 {
    ((0.62 + 0.36 * panels::opacity()) * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Whether the corner panel keeps its look from before the default
/// (`LARP_PERF_PANEL_LOOK=classic`); unset or any other value: the default.
fn classic_corner() -> bool {
    static CLASSIC: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CLASSIC.get_or_init(|| classic_corner_asked(std::env::var("LARP_PERF_PANEL_LOOK").ok().as_deref()))
}

fn classic_corner_asked(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().eq_ignore_ascii_case("classic"))
}

/// The ground of a panel `width` x `height` drawn as brushed metal around
/// `base`: a little lighter at the top than at the bottom, and a soft
/// diagonal band of light across it, from the top's left third down to
/// the right. Only the ground: the bands, lines and text go over it.
fn metal(width: u32, height: u32, base: [u8; 3]) -> Vec<[u8; 3]> {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        let fy = (y as f32 + 0.5) / h;
        // From +14 at the top to -2 at the bottom.
        let vertical = 14.0 - 16.0 * fy;
        for x in 0..width {
            // Across the band (0 on its middle line), in the panel's widths.
            let along = ((x as f32 + 0.5) - 0.32 * w - 0.55 * (y as f32 + 0.5)) / w;
            let band = (1.0 - (along / 0.16).abs()).max(0.0);
            let shine = 9.0 * band * band * (3.0 - 2.0 * band);
            pixels.push(base.map(|c| (f32::from(c) + vertical + shine).round().clamp(0.0, 255.0) as u8));
        }
    }
    pixels
}

/// The classic menu's and the pipelines' progress: the default colours (the launcher's theme),
/// a black ground, white text and a blue accent (#A3E635) for the row picked and the values.
const THEME: Palette = Palette {
    background: [11, 11, 11],
    border: [50, 50, 50],
    title_band: [26, 26, 26],
    selected_band: [70, 100, 22],
    rule: [46, 46, 46],
    mark: [237, 237, 235],
    heading: [255, 255, 255],
    text: [237, 237, 235],
    dim: [142, 142, 138],
    value: [163, 230, 53],
    warn: [228, 182, 100],
};

fn tone(palette: &Palette, tone: Tone) -> [u8; 3] {
    match tone {
        Tone::Heading => palette.heading,
        Tone::Text => palette.text,
        Tone::Dim => palette.dim,
        Tone::Value => palette.value,
        Tone::Fixed => palette.warn,
        Tone::Label => palette.dim,
        Tone::Now => [132, 204, 148],
        Tone::Later => [212, 170, 112],
        Tone::Rgb(colour) => colour,
    }
}

fn row_height(band: &Band, spans: usize, look: &Look) -> u32 {
    match band {
        Band::Title => TITLE_H,
        Band::Header => HEADER_H,
        Band::Rule => RULE_H,
        Band::Bars(_) if spans > 0 => 3 * look.row,
        Band::Head if look.vector => VECTOR_HEAD_H,
        Band::Bars(_) | Band::Head => 2 * look.row,
        Band::Meter { thick, track: false, .. } => u32::from(*thick) + 5,
        Band::Meter { thick, .. } => u32::from(*thick) + 3,
        Band::Plain | Band::Selected => look.row,
    }
}

/// Where the first row starts before scaling: a title row against the
/// border, a heading closer than the margin, any other a margin below it.
fn top(panel: &Panel, look: &Look) -> u32 {
    match panel.rows.first().map(|r| &r.band) {
        Some(Band::Title) => 1,
        Some(Band::Header) => look.margin / 2,
        _ => look.margin,
    }
}

/// The panel's size in pixels before scaling.
fn size(panel: &Panel, look: &Look) -> (u32, u32) {
    let width = 2 * look.margin + u32::from(panel.columns) * CELL_W;
    let height = top(panel, look) + look.margin + panel.rows.iter().map(|r| row_height(&r.band, r.spans.len(), look)).sum::<u32>();
    (width, height)
}

/// The largest whole scale at which the menu's panel fits the output, from
/// one for each 1080 rows of it; 0 if it does not fit at 1.
fn scale(panel: &Panel, width: u32, height: u32) -> u32 {
    let (w, h) = size(panel, &Look::menu(1));
    let mut s = (height / 1080).max(1);
    while s > 0 && (w * s > width || h * s > height) {
        s -= 1;
    }
    s
}

/// A panel drawn: `width` x `height` pixels, RGB, rows top to bottom.
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<[u8; 3]>,
    /// A painted picture's own pixels with their alpha: blended over the
    /// frame where the pass for it can be made (`blend`).
    pub(crate) rgba: Option<Vec<[u8; 4]>>,
}

/// Draws `panel` as `look` has it. An edge is its place before scaling
/// times the look's scale, rounded to a pixel. A glyph's pixels are laid
/// over the picture by how much of each of the picture's they cover, so
/// text keeps its shape at a scale that is not whole; at a whole scale
/// every pixel is covered wholly or not at all.
fn raster(panel: &Panel, look: Look) -> Picture {
    let (w, h) = size(panel, &look);
    let px = |v: u32| look.px(v);
    let (width, height) = (px(w).max(1), px(h).max(1));
    let one = px(1).max(1);
    let colours = look.palette;
    let mut pixels =
        if look.metal { metal(width, height, colours.background) } else { vec![colours.background; (width * height) as usize] };
    // How solid each pixel is: the ground's, and whole where something is
    // drawn on it.
    let mut alpha = vec![look.ground; pixels.len()];
    let mut fill = |x0: u32, y0: u32, x1: u32, y1: u32, colour: [u8; 3]| {
        let (x0, x1) = (x0.min(width), x1.min(width));
        for y in y0..y1.min(height) {
            let row = (y * width) as usize;
            if x0 < x1 {
                pixels[row + x0 as usize..row + x1 as usize].fill(colour);
                alpha[row + x0 as usize..row + x1 as usize].fill(255);
            }
        }
    };
    if look.border {
        fill(0, 0, width, one, colours.border);
        fill(0, height - one, width, height, colours.border);
        fill(0, 0, one, height, colours.border);
        fill(width - one, 0, width, height, colours.border);
    }
    let mut y = top(panel, &look);
    // Text, drawn once the bands are down: where its column 0 is before
    // scaling, its column, top before scaling, the glyphs' size (1, or 2
    // for a head row's first span), text, colour and whether it is bold.
    let mut texts: Vec<(u32, u32, u32, u32, &str, [u8; 3], bool)> = Vec::new();
    // The heading's shield: its top and height before scaling.
    let mut shield: Option<(u32, u32)> = None;
    // Text in Windows' narrow face (`look.vector`): its left and top in the
    // picture's pixels, its size in reference units (the small panel's), its
    // colour, and whether the next one follows it on the same line.
    let mut narrow: Vec<(f32, f32, f32, &str, [u8; 3], bool)> = Vec::new();
    let unit = look.scale * REF_UNIT;
    for row in &panel.rows {
        let rh = row_height(&row.band, row.spans.len(), &look);
        let (y0, y1) = (px(y), px(y + rh));
        match &row.band {
            Band::Title => fill(one, y0, width - one, y1, colours.title_band),
            Band::Header => {
                // The text in the middle of the room above the line, the
                // shield at the right as high as the text, and the line
                // across the whole panel, border to border.
                let line = y + rh - HEADER_GAP;
                let text_top = y + (rh - HEADER_GAP).saturating_sub(GLYPH_H) / 2;
                // Two whole pixels at 1080p, as the small panel's.
                let thick = ((look.scale * 8.0 / 3.0).round() as u32).max(2);
                fill(one, px(line), width - one, px(line) + thick, colours.mark);
                for span in &row.spans {
                    if look.vector {
                        // The small panel's heading: 11 reference units, its band's middle.
                        let at = px(y) as f32 + (px(line) - px(y)) as f32 / 2.0 - 8.0 * unit;
                        narrow.push((px(look.margin + u32::from(span.column) * CELL_W) as f32, at, 11.0, span.text.as_str(), tone(colours, span.tone), false));
                    } else {
                        texts.push((look.margin, u32::from(span.column), text_top, 1, span.text.as_str(), tone(colours, span.tone), true));
                    }
                }
                // About the band's height, in its middle.
                let tall = (line - y).saturating_sub(4);
                shield = Some((y + (line - y - tall) / 2, tall));
                y += rh;
                continue;
            }
            Band::Selected => fill(px(look.margin / 2), y0, width - px(look.margin / 2), y1, colours.selected_band),
            Band::Rule => {
                let line = px(y + rh / 2);
                fill(px(look.margin), line, width - px(look.margin), line + one, colours.rule);
            }
            Band::Bars(bars) if !row.spans.is_empty() => {
                // A box with a line around it (its corners cut), the scale
                // at its left from the top down, a faint line at the
                // middle, and the bars standing on the box's floor in slots
                // of three (two of bar, one of gap) before scaling.
                // Room inside the box: above the top of the scale and
                // under its 0, each label's middle on its height; and
                // between the box's side and the labels, and the bars.
                const PAD: u32 = 5;
                const ABOVE: u32 = 12;
                const UNDER: u32 = 8;
                // A label's digits' middle, down from its glyph's top.
                const MID: u32 = 8;
                let (left, right) = (look.margin, w - look.margin);
                let (top_y, bottom_y) = (y + 2, y + rh - 2);
                fill(px(left + 2), px(top_y), px(right - 2), px(top_y) + one, colours.rule);
                fill(px(left + 2), px(bottom_y) - one, px(right - 2), px(bottom_y), colours.rule);
                fill(px(left), px(top_y + 2), px(left) + one, px(bottom_y - 2), colours.rule);
                fill(px(right) - one, px(top_y + 2), px(right), px(bottom_y - 2), colours.rule);
                for (x, yy) in [(left + 1, top_y + 1), (right - 2, top_y + 1), (left + 1, bottom_y - 2), (right - 2, bottom_y - 2)] {
                    fill(px(x), px(yy), px(x) + one, px(yy) + one, colours.rule);
                }
                let labels = row.spans.len() as u32;
                let widest = row.spans.iter().map(|s| s.text.chars().count() as u32).max().unwrap_or(0);
                let (ceiling, floor) = (top_y + ABOVE, bottom_y - UNDER);
                for (n, span) in row.spans.iter().enumerate() {
                    // Each label's middle on its height of the scale.
                    let at = ceiling + (floor - ceiling) * n as u32 / (labels - 1).max(1);
                    let at = at.saturating_sub(MID).clamp(top_y + 1, bottom_y.saturating_sub(MID + 7));
                    let column = widest.saturating_sub(span.text.chars().count() as u32);
                    texts.push((left + PAD - 1, column, at, 1, span.text.as_str(), tone(colours, span.tone), false));
                }
                let bars_left = left + PAD + widest * CELL_W + PAD;
                let bars_right = right - PAD;
                // Faint lines at the top of the scale and its middle.
                let middle = (ceiling + floor) / 2;
                for at in [ceiling, middle] {
                    fill(px(bars_left), px(at), px(bars_right), px(at) + one, colours.rule);
                }
                // Thin bars in slots of four (two of bar, two of gap).
                const SLOT: u32 = 4;
                let tallest = floor - ceiling;
                let shown = bars.len().min((bars_right.saturating_sub(bars_left) / SLOT) as usize);
                let mut x = bars_right - shown as u32 * SLOT;
                for &(tall, tone_of) in &bars[bars.len() - shown..] {
                    let bar = (u32::from(tall) * tallest / 255).max(u32::from(tall > 0));
                    fill(px(x), px(floor - bar), px(x + 2).max(px(x) + 1), px(floor), tone(colours, tone_of));
                    x += SLOT;
                }
                y += rh;
                continue;
            }
            Band::Bars(bars) => {
                // A baseline, and the bars standing on it in slots of three
                // (two of bar, one of gap) before scaling.
                let (left, right) = (look.margin, w - look.margin);
                let base = y + rh - 1;
                fill(px(left), px(base), px(right), y1, colours.rule);
                let shown = bars.len().min(((right - left) / 3) as usize);
                let mut x = right - shown as u32 * 3;
                for &(tall, tone_of) in &bars[bars.len() - shown..] {
                    let bar = (u32::from(tall) * (rh - 2) / 255).max(u32::from(tall > 0));
                    fill(px(x), px(base - bar), px(x + 2), px(base), tone(colours, tone_of));
                    x += 3;
                }
                y += rh;
                continue;
            }
            Band::Meter { parts, mark, thick, segments, track } => {
                let (left, right) = (px(look.margin), px(w - look.margin));
                let (top, bottom) = (px(y + 1), px(y + 1 + u32::from(*thick)));
                let bottom = bottom.max(top + 1);
                let along = |at: u64| left + (at * u64::from(right - left) / u64::from(u16::MAX)) as u32;
                if *segments == 0 {
                    if *track {
                        fill(left, top, right, bottom, colours.rule);
                    }
                    let mut at = 0u64;
                    for &(len, colour) in parts {
                        let next = (at + u64::from(len)).min(u64::from(u16::MAX));
                        fill(along(at), top, along(next), bottom, colour);
                        at = next;
                    }
                } else {
                    let blocks = u64::from(*segments);
                    let full = u64::from(u16::MAX);
                    let reached = parts.iter().map(|p| u64::from(p.0)).sum::<u64>().min(full);
                    // The colour of the part over a point of the track.
                    let colour_at = |point: u64| {
                        let mut at = 0u64;
                        for &(len, colour) in parts {
                            at += u64::from(len);
                            if point < at {
                                return colour;
                            }
                        }
                        parts.last().map_or(colours.rule, |p| p.1)
                    };
                    for block in 0..blocks {
                        let (from, to) = (block * full / blocks, (block + 1) * full / blocks);
                        let (x0, x1) = (along(from), along(to));
                        // A gap of one pixel before scaling after each block
                        // but the last, while the block stays wider than it.
                        let gap = if block + 1 < blocks && x1 > x0 + one { one } else { 0 };
                        let lit = reached >= to;
                        let colour = if lit { colour_at((from + to) / 2) } else { colours.rule };
                        fill(x0, top, x1 - gap, bottom, colour);
                    }
                }
                if let Some(mark) = mark {
                    let x = along(u64::from(*mark)).min(right - one);
                    fill(x, y0, x + one, y1, colours.mark);
                }
                y += rh;
                continue;
            }
            Band::Plain | Band::Head => {}
        }
        // Glyphs sit in the middle of their row. In a head row the first
        // span's are twice the size and the others stand on its baseline (a
        // glyph's is 14 of its 18 rows down).
        let head = row.band == Band::Head;
        if head && look.vector {
            // The small panel's figure: 30 reference units, "FPS" (11) on
            // its baseline, each after the one before. (The face's cell has
            // room above its figures: its top is drawn above the row's.)
            let top = px(y) as f32 - 2.5 * unit;
            for (n, span) in row.spans.iter().enumerate() {
                let (size, at) = if n == 0 { (30.0, top) } else { (11.0, top + 19.0 * unit) };
                let x = px(look.margin + u32::from(span.column) * CELL_W) as f32;
                narrow.push((x, at, size, span.text.as_str(), tone(colours, span.tone), n > 0));
            }
            y += rh;
            continue;
        }
        let first = y + rh.saturating_sub(GLYPH_H * if head { 2 } else { 1 }) / 2;
        for (n, span) in row.spans.iter().enumerate() {
            let (big, at) = match (head, n) {
                (true, 0) => (2, first),
                (true, _) => (1, first + 14),
                (false, _) => (1, first),
            };
            texts.push((look.margin, u32::from(span.column), at, big, span.text.as_str(), tone(colours, span.tone), head && n == 0));
        }
        y += rh;
    }
    // Lays a premultiplied colour (`colour` times `cover`, 0 to 1) over a
    // pixel: on a see-through ground the two are mixed by how solid each is
    // (straight alpha out), so an edge's colour does not lean to the
    // ground's where the frame shows through it.
    let mut over = |at: usize, colour: [f32; 3], cover: f32| {
        let (under, a) = (pixels[at], f32::from(alpha[at]) / 255.0);
        let out = cover + a * (1.0 - cover);
        if out <= 0.0 {
            return;
        }
        pixels[at] = std::array::from_fn(|n| ((colour[n] + f32::from(under[n]) * a * (1.0 - cover)) / out).round().clamp(0.0, 255.0) as u8);
        alpha[at] = (out * 255.0).round() as u8;
    };
    let lit = |colour: [u8; 3], cover: f32| colour.map(|c| f32::from(c) * cover);
    let is_zh_tw = false;
    for (base, column, top, big, text, colour, bold) in texts {
        let mut col = column;
        for c in text.chars() {
            let cw = 1u32 * big;
            if col + cw > u32::from(panel.columns) {
                break;
            }
            if c == ' ' {
                col += cw;
                continue;
            }
            let accent = font::accented(c);
            if c.is_ascii() || accent.is_some() {
                let mut letter = font::glyph(accent.map_or(c, |a| a.0));
                // An accented i has no dot under its mark.
                if c == 'í' {
                    letter[..4].fill([false; 10]);
                }
                // The letter, and its mark: a capital's stands above the cell.
                let layers = [Some((letter, 0)), accent.map(|a| (font::smooth(a.1), if a.2 { 4 } else { 0 }))];
                // A bold glyph is drawn twice, the second a pixel before
                // scaling to the right.
                for ((glyph, up), nudge) in layers.into_iter().flatten().flat_map(|l| (0..=u32::from(bold)).map(move |n| (l, n))) {
                    let top = top.saturating_sub(up * big);
                    let left = base + col * CELL_W + big + nudge;
                    // The picture's pixels for one of the glyph's.
                    let k = look.scale * big as f32;
                    let (x0, y0) = (px(left), px(top));
                    let x1 = px(left + glyph[0].len() as u32 * big).min(width);
                    let y1 = px(top + GLYPH_H * big).min(height);
                    for y in y0..y1 {
                        let (v0, v1) = ((y - y0) as f32 / k, (y + 1 - y0) as f32 / k);
                        for x in x0..x1 {
                            let (u0, u1) = ((x - x0) as f32 / k, (x + 1 - x0) as f32 / k);
                            let mut cover = 0.0f32;
                            for gy in (v0 as usize)..glyph.len().min(v1.ceil() as usize) {
                                let tall = v1.min(gy as f32 + 1.0) - v0.max(gy as f32);
                                for gx in (u0 as usize)..glyph[gy].len().min(u1.ceil() as usize) {
                                    if glyph[gy][gx] {
                                        cover += tall * (u1.min(gx as f32 + 1.0) - u0.max(gx as f32));
                                    }
                                }
                            }
                            let cover = (cover / ((u1 - u0) * (v1 - v0))).clamp(0.0, 1.0);
                            if cover > 0.0 {
                                over((y * width + x) as usize, lit(colour, cover), cover);
                            }
                        }
                    }
                }
            } else {
                let left = base + col * CELL_W;
                let (x0, y0) = (px(left), px(top));
                let cell_w_px = px(cw * CELL_W).max(1);
                let cell_h_px = px(GLYPH_H * big).max(1);
                if let Some(mask) = font::rasterize_unicode(c, cell_w_px, cell_h_px, is_zh_tw) {
                    let x1 = (x0 + cell_w_px).min(width);
                    let y1 = (y0 + cell_h_px).min(height);
                    for y in y0..y1 {
                        let my = (y - y0) as usize;
                        for x in x0..x1 {
                            let mx = (x - x0) as usize;
                            let a = mask[my * cell_w_px as usize + mx];
                            if a > 0 {
                                over((y * width + x) as usize, lit(colour, f32::from(a) / 255.0), f32::from(a) / 255.0);
                            }
                        }
                    }
                }
            }
            col += cw;
        }
    }
    // The narrow face's text, drawn by Windows into a picture of its own
    // (premultiplied) and laid over the panel.
    if !narrow.is_empty() {
        let tall = narrow.iter().map(|t| t.1 + t.2 * 2.0 * unit).fold(0.0f32, f32::max).ceil() as u32;
        let mut c = painted::canvas::Canvas::new(width, tall.min(height));
        c.k = unit;
        let mut x = 0.0f32;
        for &(left, top, size, text, colour, follows) in &narrow {
            let at = if follows { x + 4.0 * unit } else { left };
            x = at + c.text(at, top, size * unit, 600, colour, 1.0, painted::canvas::Align::Left, text);
        }
        for (i, p) in c.px.chunks_exact(4).enumerate() {
            if p[3] > 0 {
                over(i, [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])], f32::from(p[3]) / 255.0);
            }
        }
    }
    // The shield, white and faint as a mark is, its right edge on the
    // margin.
    if let Some((top, tall)) = shield {
        let mask = logo::symbol(px(tall).max(1));
        let (mw, mh, cover) = (mask.0, mask.1, &mask.2);
        let x0 = width.saturating_sub(px(look.margin) + mw);
        let y0 = px(top);
        for my in 0..mh.min(height.saturating_sub(y0)) {
            for mx in 0..mw.min(width.saturating_sub(x0)) {
                let [r, g, b, a] = cover[(my * mw + mx) as usize];
                if a > 0 {
                    let cover = SHIELD_SHOWS * f32::from(a) / 255.0;
                    over(((y0 + my) * width + x0 + mx) as usize, lit([r, g, b], cover), cover);
                }
            }
        }
    }
    let rgba = (look.round > 0)
        .then(|| rounded(&mut pixels, alpha, width, height, look.px(look.round).max(1), look.border.then_some((one, colours.border)), colours.background));
    Picture {
        width,
        height,
        pixels,
        rgba,
    }
}

/// How much of the heading's symbol shows over the ground.
const SHIELD_SHOWS: f32 = 0.92;

/// The radius of the top panel's corners (the pipeline progress), before
/// scaling.
const TOP_ROUND: u32 = 7;

/// The corners of a picture `width` x `height` rounded to `radius` pixels:
/// its pixels with their alpha (`alpha`, each pixel's before the corners),
/// as solid as given inside the arcs, see-through past them and in between
/// at their edge by how much of the pixel lies inside (a simple antialias).
/// Past the arcs the RGB pixels take `ground`; with `border` (its width and
/// colour) the arcs' last `width` pixels inside take the border's colour,
/// solid, so the line around the panel follows them.
fn rounded(
    pixels: &mut [[u8; 3]],
    mut alpha: Vec<u8>,
    width: u32,
    height: u32,
    radius: u32,
    border: Option<(u32, [u8; 3])>,
    ground: [u8; 3],
) -> Vec<[u8; 4]> {
    let radius = radius.min(width / 2).min(height / 2);
    let r = radius as f32;
    for cy in 0..radius {
        for cx in 0..radius {
            // From the pixel's middle to the arc's centre.
            let (dx, dy) = (r - (cx as f32 + 0.5), r - (cy as f32 + 0.5));
            let d = (dx * dx + dy * dy).sqrt();
            let cover = (r - d + 0.5).clamp(0.0, 1.0);
            let line = border.is_some_and(|(w, _)| d > r - w as f32 - 0.5);
            for (x, y) in [(cx, cy), (width - 1 - cx, cy), (cx, height - 1 - cy), (width - 1 - cx, height - 1 - cy)] {
                let i = (y * width + x) as usize;
                if cover == 0.0 {
                    pixels[i] = ground;
                } else if let (true, Some((_, colour))) = (line, border) {
                    pixels[i] = colour;
                    alpha[i] = 255;
                }
                alpha[i] = (cover * f32::from(alpha[i])).round() as u8;
            }
        }
    }
    pixels.iter().zip(alpha).map(|(&[r, g, b], a)| [r, g, b, a]).collect()
}

/// How a back buffer's texel is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Texel {
    Rgba8,
    Bgra8,
    Rgb10a2,
    /// Four half floats; the colours are made linear.
    Rgba16f,
}

impl Texel {
    pub(crate) fn bytes(self) -> usize {
        if self == Texel::Rgba16f { 8 } else { 4 }
    }
}

/// An f32 in [0, 1] as an IEEE half (normal values and zero only).
fn half(v: f32) -> u16 {
    if v <= 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    ((exp as u16) << 10) | ((bits >> 13) & 0x3FF) as u16
}

/// Writes `picture` into `to`, rows `pitch` bytes apart, as `texel`s.
/// The colours are display values: stored as they are in the eight- and
/// ten-bit formats (which the title's frame fills with display values),
/// made linear for the float one.
///
/// # Safety
/// `to` must be writable for `pitch * picture.height` bytes, and `pitch`
/// at least `picture.width * texel.bytes()`.
pub(crate) unsafe fn encode(picture: &Picture, texel: Texel, to: *mut u8, pitch: usize) {
    let pq = (texel == Texel::Rgb10a2 && crate::hdr::hdr_active()).then(crate::hdr::paper_white);
    let mut pq_cache: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    let linear = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    for y in 0..picture.height as usize {
        let row = &picture.pixels[y * picture.width as usize..(y + 1) * picture.width as usize];
        // SAFETY: inside the caller's rows.
        let out = unsafe { to.add(y * pitch) };
        for (x, &[r, g, b]) in row.iter().enumerate() {
            // SAFETY: as above; `x` is below the width.
            unsafe {
                match texel {
                    Texel::Rgba8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([r, g, b, 255]),
                    Texel::Bgra8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([b, g, r, 255]),
                    Texel::Rgb10a2 => {
                        let ten = |v: u8| u32::from(v) * 1023 / 255;
                        let v = match pq {
                            Some(white) => *pq_cache
                                .entry([r, g, b])
                                .or_insert_with(|| crate::hdr::pq_word([r, g, b], white)),
                            None => ten(r) | ten(g) << 10 | ten(b) << 20 | 3 << 30,
                        };
                        out.add(4 * x).cast::<u32>().write_unaligned(v);
                    }
                    Texel::Rgba16f => {
                        let v = [half(linear(r)), half(linear(g)), half(linear(b)), half(1.0)];
                        out.add(8 * x).cast::<[u16; 4]>().write_unaligned(v);
                    }
                }
            }
        }
    }
}

/// The panel to draw at `place`: its number and tick, its picture and how
/// far it stands in (`draw` gives them for a panel of text, or none if it
/// does not fit), unless it is the one numbered and ticked `drawn` (the
/// tick is 0 but for an animated picture). Drawn outside the place's lock,
/// which [`show`] takes.
fn picture(
    place: Place,
    drawn: (u64, u64),
    output: (u32, u32),
    squeeze_by: (f32, f32),
    draw: impl FnOnce(&Panel) -> Option<(Picture, u32)>,
) -> Option<(u64, u64, Picture, u32)> {
    let (number, tick, panel) = {
        let panel = SLOTS[place as usize].panel.lock().unwrap_or_else(|e| e.into_inner());
        let (number, panel) = panel.as_ref()?;
        let tick = match panel {
            Content::Animated(_, tick) => tick(),
            Content::Panel(_) | Content::Painted(_) => 0,
        };
        if (*number, tick) == drawn {
            return None;
        }
        (*number, tick, panel.clone())
    };
    match panel {
        Content::Panel(panel) => {
            let (picture, inset) = draw(&panel)?;
            Some((number, tick, picture, inset))
        }
        Content::Painted(paint) | Content::Animated(paint, _) => {
            let (width, height, pixels) = paint(output.0, output.1)?;
            if width == 0 || height == 0 || pixels.len() != (width * height) as usize {
                return None;
            }
            let rgb = pixels.iter().map(|&[r, g, b, _]| [r, g, b]).collect();
            let picture = Picture { width, height, pixels: rgb, rgba: Some(pixels) };
            Some((number, tick, squeeze(picture, squeeze_by.0, squeeze_by.1), 0))
        }
    }
}

/// `picture` made `fx` as wide and `fy` as high, each pixel the mean of what it covers:
/// the window stretches the swap chain's buffer to another shape (a monitor wider than
/// 16:9), and the title's picture is drawn narrower to make up for it
/// (`planes::aspect_viewport`); so is a panel, or the window would stretch it.
fn squeeze(picture: Picture, fx: f32, fy: f32) -> Picture {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let nw = ((w as f32 * fx).round() as usize).clamp(1, w.max(1));
    let nh = ((h as f32 * fy).round() as usize).clamp(1, h.max(1));
    if nw == w && nh == h {
        return picture;
    }
    // Each of `to` taking the mean of the `from` it covers, along one axis.
    fn weights(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
        let step = from as f32 / to as f32;
        (0..to)
            .map(|i| {
                let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
                (a.floor() as usize..(b.ceil() as usize).min(from))
                    .map(|j| (j, ((j + 1) as f32).min(b) - (j as f32).max(a)))
                    .filter(|&(_, wt)| wt > 0.0)
                    .map(|(j, wt)| (j, wt / step))
                    .collect()
            })
            .collect()
    }
    // The pixels of `N` channels, `w` x `h`, made `nw` x `nh`.
    fn resample<const N: usize>(from: &[[u8; N]], (w, h): (usize, usize), (nw, nh): (usize, usize)) -> Vec<[u8; N]> {
        let (wx, wy) = (weights(w, nw), weights(h, nh));
        let mut across = vec![[0f32; N]; nw * h];
        for y in 0..h {
            for (x, taps) in wx.iter().enumerate() {
                let mut sum = [0f32; N];
                for &(j, wt) in taps {
                    let p = from[y * w + j];
                    for n in 0..N {
                        sum[n] += f32::from(p[n]) * wt;
                    }
                }
                across[y * nw + x] = sum;
            }
        }
        let mut pixels = vec![[0u8; N]; nw * nh];
        for (y, taps) in wy.iter().enumerate() {
            for x in 0..nw {
                let mut sum = [0f32; N];
                for &(j, wt) in taps {
                    let p = across[j * nw + x];
                    for n in 0..N {
                        sum[n] += p[n] * wt;
                    }
                }
                pixels[y * nw + x] = sum.map(|v| v.round().clamp(0.0, 255.0) as u8);
            }
        }
        pixels
    }
    let rgba = picture.rgba.as_deref().map(|p| resample(p, (w, h), (nw, nh)));
    let pixels = match &rgba {
        Some(rgba) => rgba.iter().map(|&[r, g, b, _]| [r, g, b]).collect(),
        None => resample(&picture.pixels, (w, h), (nw, nh)),
    };
    Picture { width: nw as u32, height: nh as u32, pixels, rgba }
}

/// How much narrower (or lower) a panel is drawn on an output `width` x `height`, so that
/// the window's stretch gives it back its shape, in 4096ths: `(4096, 4096)` when the
/// window has the buffer's shape.
fn squeeze_of(width: u32, height: u32) -> (u32, u32) {
    // Our presents keep the title's shape: nothing to make up for.
    let _ = (width, height);
    squeeze_by(1.0, 1.0)
}

/// [`squeeze_of`] for a picture's viewport `fx` as wide and `fy` as high as
/// the buffer: the two over the larger, so that a viewport past the buffer
/// (a cropped picture, `planes::Fit::Crop`) squeezes a panel along the
/// other axis just as the bars' narrower one does.
fn squeeze_by(fx: f32, fy: f32) -> (u32, u32) {
    let most = fx.max(fy);
    if !(most > 0.0) {
        return (4096, 4096);
    }
    let q = |f: f32| ((f / most) * 4096.0).round().clamp(256.0, 4096.0) as u32;
    (q(fx), q(fy))
}

/// Records the copies of every panel shown, the settings menu's
/// ([`crate::textmenu`]) over the others.
pub(crate) fn record(
    host: &crate::host::Host,
    list: &windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList,
    back: &windows::Win32::Graphics::Direct3D12::ID3D12Resource,
    format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT,
    width: u32,
    height: u32,
) -> Option<Vec<windows::Win32::Graphics::Direct3D12::ID3D12Resource>> {
    let mut buffers = copy::record(host, list, back, format, width, height).unwrap_or_default();
    buffers.extend(crate::textmenu::record(host, list, back, format, width, height).unwrap_or_default());
    (!buffers.is_empty()).then_some(buffers)
}

/// A painted picture blended over the back buffer by each pixel's alpha:
/// one triangle whose pixel shader reads the picture from an upload
/// buffer (after Darner's see-through pass, host/overlay.rs).
mod blend {
    use std::sync::{Mutex, OnceLock};

    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::core::s;

    use crate::host::{Host, transition};

    const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=8, b0), SRV(t0)"
cbuffer Set : register(b0) { uint left; uint top; uint pitch; uint linear_light; uint wide; uint high; uint pq; float paper_white; };
ByteAddressBuffer picture : register(t0);
static const float PQ_M1 = 0.1593017578125, PQ_M2 = 78.84375;
static const float PQ_C1 = 0.8359375, PQ_C2 = 18.8515625, PQ_C3 = 18.6875;
static const float3x3 BT709_TO_BT2020 = {
    0.6274039, 0.3292830, 0.0433131,
    0.0690973, 0.9195404, 0.0113623,
    0.0163914, 0.0880133, 0.8955953,
};
[RootSignature(RS)]
float4 corner(uint i : SV_VertexID) : SV_Position {
    return float4(float(i & 1) * 4.0 - 1.0, float(i >> 1) * 4.0 - 1.0, 0.0, 1.0);
}
[RootSignature(RS)]
float4 shade(float4 at : SV_Position) : SV_Target {
    // Kept inside the picture: helper lanes past its edge must not read
    // outside the buffer (a root view has no bounds check).
    uint2 p = uint2(clamp(int2(at.xy) - int2(left, top), int2(0, 0), int2(wide, high) - 1));
    uint word = picture.Load(p.y * pitch + p.x * 4);
    float4 c = float4(word & 255, (word >> 8) & 255, (word >> 16) & 255, word >> 24) / 255.0;
    if (linear_light != 0) {
        float3 lo = c.rgb / 12.92;
        float3 hi = pow((c.rgb + 0.055) / 1.055, 2.4);
        c.rgb = lerp(hi, lo, step(c.rgb, 0.04045));
    }
    if (pq != 0) {
        c.rgb = mul(BT709_TO_BT2020, pow(c.rgb, 2.2)) * (paper_white / 10000.0);
        float3 q = pow(saturate(c.rgb), PQ_M1);
        c.rgb = pow((PQ_C1 + PQ_C2 * q) / (1 + PQ_C3 * q), PQ_M2);
    }
    return c;
}
"#;

    struct Pass {
        root: ID3D12RootSignature,
        vs: Vec<u8>,
        ps: Vec<u8>,
        made: Mutex<Vec<(i32, Option<ID3D12PipelineState>)>>,
    }
    // SAFETY: D3D12 objects are free-threaded.
    unsafe impl Send for Pass {}
    // SAFETY: as above.
    unsafe impl Sync for Pass {}

    fn pass(host: &Host) -> Option<&'static Pass> {
        static PASS: OnceLock<Option<Pass>> = OnceLock::new();
        PASS.get_or_init(|| {
            let made = || -> windows::core::Result<Pass> {
                let vs = crate::host::compile(SOURCE, s!("corner"), s!("vs_5_1"))?;
                let ps = crate::host::compile(SOURCE, s!("shade"), s!("ps_5_1"))?;
                // SAFETY: the root signature is inside the pixel shader.
                let root: ID3D12RootSignature = unsafe { host.device.CreateRootSignature(0, &ps[..])? };
                Ok(Pass { root, vs, ps, made: Mutex::default() })
            };
            made().inspect_err(|e| tracing::warn!(error = %e, "overlay: no blend pass, the menu is drawn solid")).ok()
        })
        .as_ref()
    }

    fn pipeline(host: &Host, pass: &Pass, format: DXGI_FORMAT) -> Option<ID3D12PipelineState> {
        let mut made = pass.made.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, p)) = made.iter().find(|m| m.0 == format.0) {
            return p.clone();
        }
        let code = |bytes: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() };
        let mut blend = D3D12_BLEND_DESC::default();
        blend.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D12_BLEND_SRC_ALPHA,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ZERO,
            DestBlendAlpha: D3D12_BLEND_ONE,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            RenderTargetWriteMask: 0x7,
            ..Default::default()
        };
        let mut formats = [DXGI_FORMAT(0); 8];
        formats[0] = format;
        // SAFETY: the description points at live data and never releases its pointer.
        let p = unsafe {
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&pass.root),
                VS: code(&pass.vs[..]),
                PS: code(&pass.ps[..]),
                BlendState: blend,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: formats,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            host.device.CreateGraphicsPipelineState::<ID3D12PipelineState>(&desc)
        }
        .inspect_err(|e| tracing::warn!(error = %e, format = format.0, "overlay: no blend pipeline for this format"))
        .ok();
        made.push((format.0, p.clone()));
        p
    }

    fn takes(format: DXGI_FORMAT) -> bool {
        [DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT]
            .contains(&format)
    }

    /// Whether a picture can be blended over a back buffer of `format`.
    pub(super) fn ready(host: &Host, format: DXGI_FORMAT) -> bool {
        takes(format) && pass(host).is_some_and(|p| pipeline(host, p, format).is_some())
    }

    /// Records `picture` (RGBA rows `pitch` bytes apart, `size` pixels)
    /// blended over `back` (a copy destination, left so) at `at`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        host: &Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        (width, height): (u32, u32),
        picture: &ID3D12Resource,
        pitch: u32,
        at: (u32, u32),
        size: (u32, u32),
    ) -> bool {
        if !takes(format) || at.0 >= width || at.1 >= height {
            return false;
        }
        let Some(pass) = pass(host) else { return false };
        let Some(pipeline) = pipeline(host, pass, format) else { return false };
        let rtv = host.rtv(0, Some(back), None);
        let linear = u32::from(format == DXGI_FORMAT_R16G16B16A16_FLOAT);
        let pq = u32::from(format == DXGI_FORMAT_R10G10B10A2_UNORM && crate::hdr::hdr_active());
        let words = [at.0, at.1, pitch, linear, size.0.max(1), size.1.max(1), pq, crate::hdr::paper_white().to_bits()];
        let rect = RECT {
            left: at.0 as i32,
            top: at.1 as i32,
            right: (at.0 + size.0).min(width) as i32,
            bottom: (at.1 + size.1).min(height) as i32,
        };
        // SAFETY: an open list; live resources; the pass lives as long as the process.
        unsafe {
            list.ResourceBarrier(&[transition(back, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
            list.SetGraphicsRootSignature(&pass.root);
            list.SetPipelineState(&pipeline);
            list.SetGraphicsRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
            list.SetGraphicsRootShaderResourceView(1, picture.GetGPUVirtualAddress());
            list.OMSetRenderTargets(1, Some(&rtv), false, None);
            list.RSSetViewports(&[D3D12_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: width as f32,
                Height: height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]);
            list.RSSetScissorRects(&[rect]);
            list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4));
            list.DrawInstanced(3, 1, 0, 0);
            list.ResourceBarrier(&[transition(back, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_DEST)]);
        }
        true
    }
}

/// The copy of the drawn panel into the back buffer (D3D12).
mod copy {
    use std::sync::Mutex;

    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    use super::{Look, PLACES, Panel, Place, SLOTS, Texel, encode, picture, raster, scale, size, squeeze, squeeze_of};

    /// A place's drawn panel: an upload buffer laid out as a texture of the
    /// back buffer's format, for one output, and the number of the panel in
    /// it. A changed panel is drawn into a new buffer; the one before lives
    /// on with the lists that copy from it.
    struct Drawn {
        output: (u32, u32, i32, (u32, u32)),
        buffer: Option<(ID3D12Resource, D3D12_PLACED_SUBRESOURCE_FOOTPRINT)>,
        number: u64,
        /// The tick an animated picture was painted at (0 for the others).
        tick: u64,
        /// How far the picture stands in from the output's edges (the
        /// corner's panel).
        inset: u32,
        /// The buffer holds RGBA blended over the frame, not a texture copied.
        blend: bool,
        /// The room the advisor's panel was fitted to ([`Room::default`] for the others).
        room: Room,
    }

    /// What the advisor's panel keeps clear of, in the output's pixels, from
    /// the panels recorded before it in the same present: the F9 panel's
    /// right and bottom edges, and the bottom of the top's panel (0 for a
    /// panel not drawn).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(super) struct Room {
        corner_right: u32,
        corner_bottom: u32,
        top_bottom: u32,
    }

    /// Where the advisor's panel of `w` x `h` pixels goes in a `width` x
    /// `height` output, `pad` from its edges: in the middle under the top's
    /// panel, moved right of the F9 panel it would cover, else under that
    /// panel; `None` if it fits neither way.
    pub(super) fn place_alert(width: u32, height: u32, room: Room, w: u32, h: u32, pad: u32) -> Option<(u32, u32)> {
        let y0 = if room.top_bottom > 0 { room.top_bottom + pad / 2 } else { pad };
        let right = width.checked_sub(pad)?;
        for beside in [true, false] {
            let (mut y, mut left) = (y0, pad);
            if room.corner_bottom > y {
                if beside {
                    left = room.corner_right + pad;
                } else {
                    y = room.corner_bottom + pad / 2;
                }
            } else if !beside {
                continue;
            }
            if left + w > right || y + h + pad / 2 > height {
                continue;
            }
            return Some((((width - w) / 2).clamp(left, right - w), y));
        }
        None
    }

    /// Between the corner's panel and the output's edges, before scaling.
    const CORNER_INSET: u32 = 16;

    /// The scale the corner's panel is drawn at: the monitor's scale for
    /// text (its DPI over 96) times how much the picture is stretched into
    /// the window, so that the panel is as large on the screen as the
    /// system's setting asks of text. At 96 DPI it is 3/4: the font's lines
    /// are 18 pixels, a little above the system's own text. In eighths, so
    /// that the panel's edges fall the same from one drawing to the next.
    pub(super) fn corner_scale(back_height: u32) -> f32 {
        const AT_96_DPI: f32 = 0.75;
        let (dpi, client_height) = crate::host::shown_dpi().unwrap_or((96, back_height));
        let stretch = if client_height > 0 { back_height as f32 / client_height as f32 } else { 1.0 };
        ((dpi as f32 / 96.0 * AT_96_DPI * stretch * 8.0).round() / 8.0).clamp(0.5, 4.0)
    }

    static DRAWN: [Mutex<Option<Drawn>>; 6] = [const { Mutex::new(None) }; 6];

    /// Lets go of what was drawn for `place` (the loading screen's, once hidden: its ground is
    /// the output's size). A list still copying from it keeps its own reference until it has run.
    pub(super) fn forget(place: Place) {
        *DRAWN[place as usize].lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn texel(format: DXGI_FORMAT) -> Option<Texel> {
        Some(match format {
            DXGI_FORMAT_R8G8B8A8_UNORM => Texel::Rgba8,
            DXGI_FORMAT_B8G8R8A8_UNORM => Texel::Bgra8,
            DXGI_FORMAT_R10G10B10A2_UNORM => Texel::Rgb10a2,
            DXGI_FORMAT_R16G16B16A16_FLOAT => Texel::Rgba16f,
            _ => return None,
        })
    }

    /// Records into `list` the copies of the panels shown into `back` (in
    /// the copy-destination state, `width` x `height` of `format`), drawing
    /// a panel first if it changed. Returns the buffers copied from, which
    /// the caller keeps until the list has run; `None` if nothing was
    /// recorded.
    pub(crate) fn record(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Option<Vec<ID3D12Resource>> {
        let texel = texel(format)?;
        // The settings menu has the advisor's `Limitador:` row itself: no
        // alert or bar over the game while it shows.
        let menu = crate::textmenu::shown();
        let mut room = Room::default();
        let mut buffers = Vec::new();
        // In `PLACES`' order: the advisor's panel after those it avoids.
        for &place in PLACES.iter() {
            if !SLOTS[place as usize].shown.load(std::sync::atomic::Ordering::Acquire) || (place == Place::Alert && menu) {
                continue;
            }
            let Some((buffer, [x, y, w, h])) = record_one(host, list, back, format, texel, width, height, place, room) else {
                continue;
            };
            match place {
                Place::Corner => (room.corner_right, room.corner_bottom) = (x + w, y + h),
                Place::Top => room.top_bottom = y + h,
                _ => {}
            }
            buffers.push(buffer);
        }
        (!buffers.is_empty()).then_some(buffers)
    }

    /// [`record`] for the panel at `place`.
    #[allow(clippy::too_many_arguments)]
    fn record_one(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        texel: Texel,
        width: u32,
        height: u32,
        place: Place,
        room: Room,
    ) -> Option<(ID3D12Resource, [u32; 4])> {
        let mut drawn = DRAWN[place as usize].lock().unwrap_or_else(|e| e.into_inner());
        let sq = squeeze_of(width, height);
        let output = (width, height, format.0, sq);
        let room = if place == Place::Alert { room } else { Room::default() };
        if drawn.as_ref().is_some_and(|d| d.output != output || d.room != room) {
            *drawn = None;
        }
        let d = drawn.get_or_insert_with(|| Drawn { output, buffer: None, number: 0, tick: 0, inset: 0, blend: false, room });
        let (fx, fy) = (sq.0 as f32 / 4096.0, sq.1 as f32 / 4096.0);
        // The loading screen's ground covers the whole output, squeezed or not.
        let squeeze_by = if place == Place::HoldGround { (1.0, 1.0) } else { (fx, fy) };
        let draw = |panel: &Panel| {
            let (picture, inset) = match place {
                Place::Middle => {
                    let s = scale(panel, width, height);
                    (s > 0).then_some(())?;
                    (raster(panel, Look::menu(s)), 0)
                }
                Place::Corner | Place::Top => {
                    let look = match place {
                        Place::Top => Look::top(corner_scale(height)),
                        _ if super::classic_corner() => Look::corner(corner_scale(height)),
                        _ => Look::corner_glass(corner_scale(height)),
                    };
                    let (w, h) = size(panel, &look);
                    (look.px(w + 2 * CORNER_INSET) <= width && look.px(h + 2 * CORNER_INSET) <= height).then_some(())?;
                    (raster(panel, look), look.px(CORNER_INSET))
                }
                Place::Alert => {
                    // The top's own size, else smaller down to the glyph floor.
                    let mut scale = corner_scale(height);
                    let look = loop {
                        let look = Look::top(scale);
                        let (w, h) = size(panel, &look);
                        let (pw, ph, pad) = (look.px(w), look.px(h), look.px(CORNER_INSET));
                        if place_alert(width, height, room, pw, ph, pad).is_some() {
                            break look;
                        }
                        if scale <= 0.5 {
                            return None;
                        }
                        scale = (scale - 1.0 / 16.0).max(0.5);
                    };
                    (raster(panel, look), look.px(CORNER_INSET))
                }
                // Painted only.
                Place::HoldGround | Place::Hold => return None,
            };
            Some((squeeze(picture, fx, fy), inset))
        };
        if let Some((number, tick, picture, inset)) = picture(place, (d.number, d.tick), (width, height), squeeze_by, draw) {
            if let Some(rgba) = picture.rgba.as_ref().filter(|_| super::blend::ready(host, format)) {
                let pitch = u64::from(picture.width) * 4;
                let (resource, data) = host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(picture.height))?;
                // SAFETY: the new buffer, mapped, holds the picture's rows; nothing reads it yet.
                unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr().cast::<u8>(), data, rgba.len() * 4) };
                let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        Width: picture.width,
                        Height: picture.height,
                        Depth: 1,
                        RowPitch: pitch as u32,
                    },
                };
                d.buffer = Some((resource, footprint));
                d.number = number;
                d.tick = tick;
                d.inset = inset;
                d.blend = true;
                return blended(host, list, back, format, width, height, d, place, room);
            }
            d.blend = false;
            let pitch = (picture.width as u64 * texel.bytes() as u64)
                .next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
            let (resource, data) = host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(picture.height))?;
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
            // SAFETY: the new buffer, mapped, is `pitch` bytes a row for the
            // picture's rows, and nothing reads it yet.
            unsafe { encode(&picture, texel, data, pitch as usize) };
            d.buffer = Some((resource, footprint));
            d.number = number;
            d.tick = tick;
            d.inset = inset;
        }
        if d.blend {
            return blended(host, list, back, format, width, height, d, place, room);
        }
        let (buffer, footprint) = d.buffer.as_ref()?;
        let f = footprint.Footprint;
        let inset = d.inset;
        if f.Width + inset > width || f.Height + inset > height {
            return None;
        }
        let (x, y) = match place {
            Place::Middle | Place::HoldGround | Place::Hold => ((width - f.Width) / 2, (height - f.Height) / 2),
            Place::Corner => super::panels::place((f.Width, f.Height), (width, height), inset),
            Place::Top => ((width - f.Width) / 2, inset),
            Place::Alert => place_alert(width, height, room, f.Width, f.Height, inset)?,
        };
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(buffer) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *footprint },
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
        Some((buffer.clone(), [x, y, f.Width, f.Height]))
    }

    /// The picture in `d` (painted, or a panel with round corners) blended
    /// over the output where its place has it.
    fn blended(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
        d: &Drawn,
        place: Place,
        room: Room,
    ) -> Option<(ID3D12Resource, [u32; 4])> {
        let (buffer, footprint) = d.buffer.as_ref()?;
        let f = footprint.Footprint;
        if f.Width > width || f.Height > height {
            return None;
        }
        let at = match place {
            // A panel of text (with rounded corners) where it would be copied; a painted one
            // (no inset) as the painted panel stands.
            Place::Corner if d.inset > 0 => super::panels::place((f.Width, f.Height), (width, height), d.inset),
            Place::Corner => super::panels::place((f.Width, f.Height), (width, height), (14 * height).div_ceil(941)),
            // The progress panel (with rounded corners): where it is copied.
            Place::Top => ((width - f.Width) / 2, d.inset.min(height - f.Height)),
            Place::Alert => place_alert(width, height, room, f.Width, f.Height, d.inset)?,
            Place::Middle | Place::HoldGround | Place::Hold => ((width - f.Width) / 2, (height - f.Height) / 2),
        };
        super::blend::draw(host, list, back, format, (width, height), buffer, f.RowPitch, at, (f.Width, f.Height))
            .then(|| (buffer.clone(), [at.0, at.1, f.Width, f.Height]))
    }

}

/// The accent and the colour of what goes well.
pub(crate) fn accent_rgb() -> [u8; 3] {
    THEME.value
}

/// The performance overlay's size in percent of its own.
pub fn ask_panel_scale(percent: u32) {
    panels::set("panel_scale", &percent.clamp(50, 200).to_string());
}

pub fn panel_scale() -> u32 {
    (panels::scale() * 100.0).round() as u32
}

/// `panel` drawn for the corner of an output `width` x `height`: the picture's size and pixels,
/// smaller where it would not fit; none if it cannot fit.
fn render_corner(panel: &Panel, (width, height): (u32, u32)) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    let mut scale = copy::corner_scale(height) * panels::scale();
    while scale >= 0.3 {
        let look = Look::corner_glass(scale);
        let (w, h) = size(panel, &look);
        if look.px(w + 32) <= width && look.px(h + 32) <= height {
            let picture = raster(panel, look);
            let rgba = picture.rgba.unwrap_or_else(|| picture.pixels.iter().map(|&[r, g, b]| [r, g, b, 255]).collect());
            return Some((picture.width, picture.height, rgba));
        }
        scale *= 0.875;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Band, Panel, Row, Span, Tone, render_corner};

    #[test]
    fn a_tall_panel_shrinks_to_fit_the_output() {
        let row = Row { band: Band::Plain, spans: vec![Span { column: 0, text: "x".into(), tone: Tone::Text }] };
        let panel = Panel { columns: 30, rows: vec![row; 60] };
        let (w, h, pixels) = render_corner(&panel, (1280, 720)).unwrap();
        assert!(w <= 1280 && h <= 720);
        assert_eq!(pixels.len(), (w * h) as usize);
    }
}
