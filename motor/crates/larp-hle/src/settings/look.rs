//! Ported from ShieldSix's menu (GPL-3.0-or-later), itself drawn as Darner's
//! F1 menu; the look and the painting are theirs.
//!
//! The settings menu: the whole picture in a near-black gradient, the tabs
//! along the top, the rows of the tab on the left and what the row picked
//! does on the right. The rows' values and what changing them does are the
//! menu's (`super::menu`); this file says which tab and section a row is in
//! and how it all looks.
//!
//! Painted on the processor with GDI (Bahnschrift and Verdana) into a
//! picture the size of the output only when something changes, and blended
//! over the game by each pixel's alpha (`larp_gpu::overlay`): the
//! background see-through, the text and the controls solid. The layout is
//! that of a 1920 x 1080 reference, scaled and kept in a 16:9 area in the
//! middle. The stored values stay as the files have them; they are put into
//! Portuguese here ([`super::ptbr`]).

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;

use larp_game::settings::{Page, Target, When};
use larp_gpu::overlay::{panels, perf};

use crate::modules::gameinput::mnk;

use super::menu::{
    self, BACK, CONFIRM, ControlRow, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, Rebind, UP,
};
use super::{Opt, State, file, ptbr};

/// Where the cursor is in the menu.
#[derive(Default)]
pub(super) struct Place {
    pub(super) tab: usize,
    /// Per tab: the row picked (an index into the tab's rows).
    pub(super) row: Vec<usize>,
    /// Per tab, the list's vertical offset in the 1920 x 1080 reference layout.
    scroll: Vec<f32>,
    /// Asking whether to reset the tab's options to their defaults.
    ask_reset: bool,
    /// Choosing a value of the row from its list (Enter opened it): the
    /// value the cursor is on.
    pub(super) choosing: Option<usize>,
    /// The last input came from a pad: its buttons are shown at the foot.
    pub(super) pad: bool,
}

/// A row of a tab.
#[derive(Clone, Copy, Debug)]
pub(super) enum Item {
    /// An option of the settings table (an index into the state's).
    Opt(usize),
    /// A row of the mouse, keyboard and pad settings (`bindings.ini`).
    Control(ControlRow),
    /// The performance panel's size now (F9).
    PanelShown,
    /// One of [`EXTRAS`].
    Extra(usize),
}

/// A choice of the menu's own, kept in `settings.ini`: how the menu and the
/// performance panels look.
pub(super) struct Extra {
    pub(super) key: &'static str,
    label: &'static str,
    about: &'static str,
    /// Each choice: the value kept and its name shown.
    values: &'static [(&'static str, &'static str)],
    default: usize,
}

pub(super) const EXTRAS: &[Extra] = &[
    Extra {
        key: "menu_see",
        label: "Transparência do fundo do menu",
        about: "Quanto do jogo aparece através do fundo do menu. O texto e os controles continuam sólidos.",
        values: &[("0", "0 %"), ("10", "10 %"), ("20", "20 %"), ("30", "30 %"), ("40", "40 %"), ("60", "60 %")],
        default: 2,
    },
    Extra {
        key: "menu_text",
        label: "Tamanho do texto da interface",
        about: "O tamanho do texto e dos botões deste menu.",
        values: &[("small", "Pequeno"), ("medium", "Médio"), ("large", "Grande"), ("xlarge", "Muito grande")],
        default: 0,
    },
    Extra {
        key: "panel_corner",
        label: "Canto do painel",
        about: "O canto onde fica o painel de desempenho (F9). Aplicado na hora.",
        values: &[
            ("top-left", "Superior esquerdo"),
            ("top-right", "Superior direito"),
            ("bottom-left", "Inferior esquerdo"),
            ("bottom-right", "Inferior direito"),
        ],
        default: 0,
    },
    Extra {
        key: "panel_opacity",
        label: "Fundo do painel",
        about: "O quanto é opaco o fundo atrás dos painéis de desempenho. Aplicado na hora.",
        values: &[("0", "0 %"), ("25", "25 %"), ("50", "50 %"), ("75", "75 %"), ("100", "100 %")],
        default: 2,
    },
    Extra {
        key: "panel_small_detail",
        label: "Tempo de quadro e 1% mínimo",
        about: "O tempo de quadro e o 1% mínimo ao lado da taxa de quadros (painel pequeno). Aplicado na hora.",
        values: &[("off", "Desligado"), ("on", "Ligado")],
        default: 1,
    },
];

const SEE: usize = 0;
const TEXT: usize = 1;
/// The sizes of the menu's text, as [`EXTRAS`]' choices are in order.
const TEXT_SCALES: [f32; 4] = [1.0, 1.12, 1.25, 1.4];

const PANEL_SIZES: [(&str, perf::Size); 3] =
    [("Desligado", perf::Size::Off), ("Pequeno", perf::Size::Small), ("Médio", perf::Size::Medium)];

/// The index of the choice `file` keeps for `extra`.
fn extra_at(file: &file::File, extra: &Extra) -> usize {
    file.entries()
        .filter(|e| e.key == extra.key)
        .last()
        .and_then(|e| extra.values.iter().position(|v| v.0.eq_ignore_ascii_case(e.value)))
        .unwrap_or(extra.default)
}

/// Gives the panels what the file keeps for them (at the start).
pub(super) fn apply_extras(file: &file::File) {
    for extra in EXTRAS {
        if file.entries().any(|e| e.key == extra.key) {
            panels::set(extra.key, extra.values[extra_at(file, extra)].0);
        }
    }
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// A row as [`LAYOUT`] names it.
#[derive(Clone, Copy)]
enum Named {
    Key(&'static str),
    Control(ControlRow),
    Binds,
    PanelShown,
    Extra(usize),
}

use Named::{Control as C, Key as K};

type Layout = &'static [(&'static str, &'static [(&'static str, &'static [Named])])];

/// The tested options' places: tab, then its sections and their rows.
const LAYOUT: Layout = &[
    (
        "Tela",
        &[
            ("Saída", &[K("display_mode"), K("hdr"), K("frame_rate"), K("sync_interval")]),
            ("Imagem", &[K("gamma")]),
            ("Efeitos de tela", &[K("vignette"), K("aim_vignette"), K("depth_of_field"), K("dark_edges"), K("heat_haze")]),
            ("Menu", &[Named::Extra(SEE), Named::Extra(TEXT)]),
        ],
    ),
    (
        "Controles",
        &[
            ("Mouse", &[C(ControlRow::AimSensitivity), C(ControlRow::StickSensitivity), C(ControlRow::InvertY)]),
            ("Câmera", &[K("first_person"), K("first_person_fov"), C(ControlRow::VehicleAutoCenter)]),
            ("Veículo", &[C(ControlRow::KeyboardDriving)]),
            (
                "Controle",
                &[
                    C(ControlRow::SprintMode),
                    C(ControlRow::NativeActions),
                    C(ControlRow::WheelWeaponSwitch),
                    C(ControlRow::AutoPadLayout),
                    C(ControlRow::PromptStyle),
                ],
            ),
            ("Teclas", &[Named::Binds]),
            ("Padrões", &[C(ControlRow::ResetDefaults)]),
        ],
    ),
    (
        "HUD e estatísticas",
        &[
            (
                "Painéis de desempenho",
                &[Named::PanelShown, K("panel_scale"), Named::Extra(2), Named::Extra(3)],
            ),
            ("Painel pequeno", &[Named::Extra(4)]),
        ],
    ),
    ("Memória", &[("Limites de memória", &[K("texture_detail")])]),
    (
        "Upscaling",
        &[
            (
                "Upscaler",
                &[
                    K("upscaler"),
                    K("scaling_mode"),
                    K("upscaler_mode"),
                    K("upscaler_sharpening"),
                    K("upscaler_sharpener"),
                    K("ray_reconstruction"),
                ],
            ),
            ("Neural Rendering", &[K("neural_rendering"), K("neural_rendering_scale")]),
            ("Detalhe", &[K("taa")]),
        ],
    ),
    (
        "Quadros",
        &[
            ("Geração de quadros", &[K("frame_generation"), K("frame_generator")]),
            ("Latência", &[K("reflex")]),
            ("Desfoque de movimento", &[K("motion_blur"), K("motion_blur_limit"), K("motion_blur_scale")]),
        ],
    ),
    ("Desempenho", &[("Densidade do mundo e desenhos", &[K("draw_scale"), K("crowd_density"), K("traffic_density")])]),
];

/// The untested options' tabs.
const UNTESTED_TABS: [&str; 4] = ["Qualidade", "Sombras", "Texturas", "Água e volumétricos"];
const UNTESTED_SECTION: &str = "Não testadas: lidas pelo jogo, o efeito aqui é desconhecido";

fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("water") || key.starts_with("volumetrics") {
        3
    } else if key.starts_with("tex_")
        || key.contains("lod")
        || key.contains("texture")
        || key.contains("mip")
        || key.contains("cull")
        || key.contains("decoration")
    {
        2
    } else {
        0
    }
}

/// Whether the menu lists the option.
fn listed(opt: &Opt) -> bool {
    !opt.def.at_launch() && !opt.def.ini_only()
}

/// The tabs with the rows there are, every listed option in one of them.
fn tabs(s: &State) -> Vec<Tab> {
    let mut placed = vec![false; s.opts.len()];
    let mut tabs: Vec<Tab> = LAYOUT
        .iter()
        .map(|&(name, sections)| Tab {
            name,
            sections: sections
                .iter()
                .map(|&(title, named)| {
                    let mut items = Vec::new();
                    for &n in named {
                        match n {
                            Named::Key(key) => {
                                if let Some(o) = s.opts.iter().position(|o| o.def.key == key && listed(o)) {
                                    placed[o] = true;
                                    items.push(Item::Opt(o));
                                }
                            }
                            Named::Control(row) => items.push(Item::Control(row)),
                            Named::Binds => items.extend((0..mnk::CONTROLS.len()).map(|i| Item::Control(ControlRow::Bind(i)))),
                            Named::PanelShown => items.push(Item::PanelShown),
                            Named::Extra(i) => items.push(Item::Extra(i)),
                        }
                    }
                    Section { title, items }
                })
                .collect(),
        })
        .collect();
    // Tested options the layout does not name: under "Outros" in the first tab.
    let other = (0..s.opts.len())
        .filter(|&o| !placed[o] && s.opts[o].def.page == Page::Picture && listed(&s.opts[o]))
        .map(Item::Opt)
        .collect();
    tabs[0].sections.push(Section { title: "Outros", items: other });
    let mut untested: Vec<Vec<Item>> = vec![Vec::new(); UNTESTED_TABS.len()];
    for (o, opt) in s.opts.iter().enumerate() {
        if opt.def.page == Page::Untested && !placed[o] && listed(opt) {
            untested[untested_tab(opt.def.key)].push(Item::Opt(o));
        }
    }
    for (name, items) in UNTESTED_TABS.iter().zip(untested) {
        tabs.push(Tab { name, sections: vec![Section { title: UNTESTED_SECTION, items }] });
    }
    for t in &mut tabs {
        t.sections.retain(|s| !s.items.is_empty());
    }
    tabs.retain(|t| !t.sections.is_empty());
    tabs
}

fn rows(tab: &Tab) -> Vec<Item> {
    tab.sections.iter().flat_map(|s| s.items.iter().copied()).collect()
}

/// Puts the cursor on the row `wanted` picks.
#[cfg(test)]
pub(super) fn focus(s: &mut State, wanted: impl Fn(&State, Item) -> bool) {
    let tabs = tabs(s);
    for (t, tab) in tabs.iter().enumerate() {
        if let Some(r) = rows(tab).into_iter().position(|item| wanted(s, item)) {
            s.menu.place.row.resize(tabs.len(), 0);
            s.menu.place.tab = t;
            s.menu.place.row[t] = r;
            return;
        }
    }
    panic!("no such row");
}

/// How many values a row has and the index of the one it has; none for a row
/// whose value is not chosen from a list.
fn values_of(s: &State, item: Item) -> Option<(usize, usize)> {
    match item {
        Item::Opt(o) if s.opts[o].env.is_none() => Some((s.opts[o].def.choices.len() + 1, menu::index(s.opts[o].wanted))),
        Item::Opt(_) => None,
        Item::Control(row) => {
            let n = menu::control_choice_count(row);
            (n > 0 && mnk::enabled()).then(|| (n, menu::control_current_idx(row)))
        }
        Item::PanelShown => Some((PANEL_SIZES.len(), perf::size() as usize)),
        Item::Extra(i) => Some((EXTRAS[i].values.len(), extra_at(&s.file, &EXTRAS[i]))),
    }
}

/// The row given its value `to`, an index as [`values_of`] counts.
fn set_to(s: &mut State, item: Item, to: usize) {
    match item {
        Item::Opt(o) => {
            if menu::index(s.opts[o].wanted) != to && !menu::hidden(s.opts[o].def, to) {
                menu::change(s, o, menu::pick(to));
            }
        }
        Item::Control(row) => menu::apply_control_choice(s, row, to),
        Item::PanelShown => perf::set_size(PANEL_SIZES[to].1),
        Item::Extra(i) => {
            let extra = &EXTRAS[i];
            let value = extra.values[to].0;
            panels::set(extra.key, value);
            if super::save_menu_value(&s.path, &mut s.file, extra.key, value).is_err() {
                s.menu.note = Some("Não foi possível salvar o settings.ini. Verifique o acesso ao arquivo.".to_owned());
            }
        }
    }
}

/// The menu's share of a press: `act`, the actions pressed or repeating.
pub(super) fn act_on(s: &mut State, act: u32) {
    let tabs = tabs(s);
    let n = tabs.len();
    s.menu.place.row.resize(n, 0);
    s.menu.place.tab = s.menu.place.tab.min(n - 1);
    let tab = s.menu.place.tab;
    let list = rows(&tabs[tab]);
    let at = s.menu.place.row[tab].min(list.len().saturating_sub(1));
    s.menu.note = None;
    // Reset the tab? Yes or no, nothing else.
    if s.menu.place.ask_reset {
        if act & CONFIRM != 0 {
            for &item in &list {
                match item {
                    Item::Opt(o) if s.opts[o].env.is_none() => menu::change(s, o, None),
                    Item::Extra(i) => set_to(s, item, EXTRAS[i].default),
                    _ => {}
                }
            }
            s.menu.place.ask_reset = false;
        } else if act & BACK != 0 {
            s.menu.place.ask_reset = false;
        }
        return;
    }
    // Choosing from the row's list: up and down move, Enter takes, back leaves.
    if let Some(k) = s.menu.place.choosing {
        let Some((n, _)) = list.get(at).and_then(|&i| values_of(s, i)) else {
            s.menu.place.choosing = None;
            return;
        };
        let hidden = |k: usize| matches!(list[at], Item::Opt(o) if menu::hidden(s.opts[o].def, k));
        let step = |by: usize| {
            let mut k = k;
            for _ in 0..n {
                k = (k + by) % n;
                if !hidden(k) {
                    break;
                }
            }
            k
        };
        if act & UP != 0 {
            s.menu.place.choosing = Some(step(n - 1));
        } else if act & DOWN != 0 {
            s.menu.place.choosing = Some(step(1));
        } else if act & CONFIRM != 0 {
            s.menu.place.choosing = None;
            set_to(s, list[at], k);
        } else if act & BACK != 0 {
            s.menu.place.choosing = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.place.row[tab] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.place.row[tab] = (at + 1) % list.len();
    } else if act & PREV_PAGE != 0 {
        s.menu.place.tab = (tab + n - 1) % n;
    } else if act & NEXT_PAGE != 0 {
        s.menu.place.tab = (tab + 1) % n;
    } else if act & RESET_ALL != 0 {
        s.menu.place.ask_reset = true;
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        let Some(&item) = list.get(at) else { return };
        if let Item::Control(row) = item {
            if !mnk::enabled() {
                s.menu.note = Some("Mouse e teclado inativos (confira Enabled=1 ou a sintaxe do bindings.ini).".to_owned());
                return;
            }
            match row {
                ControlRow::Bind(i) => {
                    if act & CONFIRM != 0 {
                        s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true, ignored: Vec::new() });
                    }
                    return;
                }
                ControlRow::ResetDefaults => {
                    if act & CONFIRM != 0 {
                        menu::reset_controls(s);
                    }
                    return;
                }
                _ if act & RESET != 0 => return,
                _ => {}
            }
        }
        if let Item::Opt(o) = item {
            if let Some(var) = s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                s.menu.note = Some(format!("Definido por {var} no ambiente: não é alterado aqui."));
                return;
            }
            if act & RESET != 0 {
                menu::change(s, o, None);
                return;
            }
        }
        let Some((count, now)) = values_of(s, item) else { return };
        if act & RESET != 0 {
            if let Item::Extra(i) = item {
                set_to(s, item, EXTRAS[i].default);
            }
        } else if act & CONFIRM != 0 && count > 2 {
            // Open on the effective choice without overwriting the file: a
            // saved Native may have come from a different profile.
            s.menu.place.choosing = Some(match item {
                Item::Opt(o) if menu::hidden(s.opts[o].def, now) => {
                    menu::index(s.opts[o].def.choices.iter().position(|c| c.text == "quality"))
                }
                _ => now,
            });
        } else {
            let step = if act & LEFT != 0 { count - 1 } else { 1 };
            let to = match item {
                Item::Opt(o) => menu::step_choice(s.opts[o].def, now, step, count),
                _ => (now + step) % count,
            };
            set_to(s, item, to);
        }
    } else if act & BACK != 0 {
        menu::close(s);
    }
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value, its place ("2 / 5") and both arrows.
    Choice,
    /// A key being listened for, or one to change.
    Plain,
}

/// A line of the list as it is laid out.
#[derive(Clone)]
enum Line {
    Heading(String),
    Row { label: String, value: String, values: Vec<String>, control: Control, dim: bool, pending: bool },
}

const LIST_TOP: f32 = 171.0;
const LIST_BOTTOM: f32 = 850.0;

#[derive(Clone)]
struct ListLayout {
    bounds: Vec<(f32, f32)>,
    scroll: f32,
}

impl ListLayout {
    fn new(lines: &[Line], picked: usize, previous: f32) -> Self {
        let mut y = LIST_TOP;
        let mut bounds = Vec::with_capacity(lines.len());
        for (i, line) in lines.iter().enumerate() {
            if i > 0 && matches!(line, Line::Heading(_)) {
                y += 30.0;
            }
            bounds.push((y, y + 68.0));
            y += 68.0;
        }
        let mut scroll = previous.clamp(0.0, (y - LIST_BOTTOM).max(0.0));
        if let Some(&(start, end)) = bounds.get(picked) {
            // Keep a section heading with its first row when scrolling back up.
            let start = if picked > 0 && matches!(lines[picked - 1], Line::Heading(_)) {
                bounds[picked - 1].0
            } else {
                start
            };
            scroll = scroll.clamp(end - LIST_BOTTOM, start - LIST_TOP);
        }
        Self { bounds, scroll }
    }
}

/// What the picture shows, read from the state under its lock, so that the
/// painting (at the present) needs nothing of it.
#[derive(Clone)]
struct View {
    tabs: Vec<String>,
    tab: usize,
    lines: Vec<Line>,
    layout: ListLayout,
    picked: usize,
    help_title: String,
    help_text: String,
    options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    choosing: Option<usize>,
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    see: u8,
    /// The text's own scale (letters and button prompts, not the layout).
    text: f32,
}

/// The value of an option as shown: its stored form put into Portuguese.
fn display(opt: &Opt, pick: Option<usize>) -> String {
    match pick {
        None if opt.def.target == Target::FirstPersonFov => "Padrão do jogo".to_owned(),
        Some(i) if opt.def.target == Target::FirstPersonFov => format!("{} graus", opt.def.choices[i].text),
        Some(i) if opt.def.target == Target::Upscaler && opt.def.choices[i].text == "off" => {
            "Do jogo (TAAU)".to_owned()
        }
        Some(i) => ptbr::value(opt.def.choices[i].text),
        None if let Some(ours) = opt.def.target.layer_default() => format!("padrão ({})", ptbr::value(ours)),
        None => match opt.title {
            Some(v) => format!("jogo ({})", ptbr::value(&opt.number(v))),
            None => "jogo".to_owned(),
        },
    }
}

/// The output size chosen (at the next start), else 4K's.
fn output_size(s: &State) -> (u32, u32) {
    let chosen = s.opts.iter().find(|o| matches!(o.def.target, Target::OutputSize { .. })).and_then(Opt::written);
    chosen.map_or((3840, 2160), larp_game::settings::size_of)
}

/// Shows the menu as it stands, from the next present on.
pub(super) fn show(s: &mut State) {
    let v = view(s);
    larp_gpu::overlay::show_painted(Arc::new(move |w, h| paint(&v, w, h)));
}

fn view(s: &mut State) -> View {
    let tabs = tabs(s);
    let tab = s.menu.place.tab.min(tabs.len() - 1);
    let list = rows(&tabs[tab]);
    let at = s.menu.place.row.get(tab).copied().unwrap_or(0).min(list.len().saturating_sub(1));
    let listening = s.menu.rebind.is_some();
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0;
    let mut pending_any = false;
    let mut help = (String::new(), String::new(), Vec::new(), Vec::new());
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(section.title.to_uppercase()));
        for &item in &section.items {
            let selected = n == at;
            n += 1;
            if selected {
                picked = lines.len();
            }
            let (label, about, value, values, current, control, dim, pending) = match item {
                Item::Opt(o) => {
                    let opt = &s.opts[o];
                    let (label, about) = ptbr::setting(opt.def);
                    match &opt.env {
                        Some((text, _)) => {
                            let v = ptbr::value(text);
                            (label, about, v.clone(), vec![v], Some(0), Control::Choice, true, false)
                        }
                        None => {
                            let values: Vec<String> = std::iter::once(display(opt, None))
                                .chain((0..opt.def.choices.len()).map(|i| display(opt, Some(i))))
                                .collect();
                            let switch = opt.def.choices.iter().map(|c| c.text).eq(["off", "on"]);
                            let control = match opt.wanted {
                                Some(i) if switch => Control::Switch(i == 1),
                                _ => Control::Choice,
                            };
                            let pending = opt.wanted != opt.running && matches!(opt.when(s.live), When::Start(_));
                            let current = menu::index(opt.wanted);
                            (label, about, values[current].clone(), values, Some(current), control, false, pending)
                        }
                    }
                }
                Item::Control(row) => {
                    let (label, value, about) = ptbr::control_row(row);
                    let count = menu::control_choice_count(row);
                    let values: Vec<String> =
                        (0..count).map(|i| ptbr::value(&menu::control_choice_text(row, i))).collect();
                    let current = (count > 0).then(|| menu::control_current_idx(row));
                    let control = match row {
                        ControlRow::Bind(_) | ControlRow::ResetDefaults => Control::Plain,
                        _ if menu::control_is_switch(row) => Control::Switch(current == Some(1)),
                        _ => Control::Choice,
                    };
                    let value = if selected && listening { "[ Pressione uma tecla ]".to_owned() } else { value };
                    (label, about, value, values, current, control, !mnk::enabled(), false)
                }
                Item::PanelShown => {
                    let values: Vec<String> = PANEL_SIZES.iter().map(|p| p.0.to_owned()).collect();
                    let current = perf::size() as usize;
                    (
                        "Painel exibido".to_owned(),
                        "O painel de desempenho mostrado agora: desligado, pequeno ou médio. F9 também o muda.".to_owned(),
                        values[current].clone(),
                        values,
                        Some(current),
                        Control::Choice,
                        false,
                        false,
                    )
                }
                Item::Extra(i) => {
                    let extra = &EXTRAS[i];
                    let values: Vec<String> = extra.values.iter().map(|v| v.1.to_owned()).collect();
                    let current = extra_at(&s.file, extra);
                    let control = if extra.key == "panel_small_detail" {
                        Control::Switch(current == 1)
                    } else {
                        Control::Choice
                    };
                    (extra.label.to_owned(), extra.about.to_owned(), values[current].clone(), values, Some(current), control, false, false)
                }
            };
            pending_any |= pending;
            if selected {
                let chosen = current;
                let options: Vec<(String, bool)> =
                    values.iter().enumerate().map(|(j, v)| (v.clone(), Some(j) == chosen)).collect();
                help = (label.to_uppercase(), about, options, notes(s, item));
            }
            lines.push(Line::Row { label, value, values, control, dim, pending });
        }
    }
    let (help_title, help_text, options, mut notes) = help;
    if tabs[tab].sections.iter().any(|s| s.title == UNTESTED_SECTION) {
        notes.push("\tO jogo as lê; o efeito delas neste computador é desconhecido.".to_owned());
    }
    let foot_note = match &s.menu.note {
        Some(note) => Some(note.clone()),
        None if listening => {
            Some("Pressione uma tecla ou Mouse1 a Mouse5 para atribuir. Esc cancela; Delete limpa.".to_owned())
        }
        None if pending_any => Some("Algumas mudanças valem quando o jogo reiniciar.".to_owned()),
        None => None,
    };
    s.menu.place.scroll.resize(tabs.len(), 0.0);
    let layout = ListLayout::new(&lines, picked, s.menu.place.scroll[tab]);
    s.menu.place.scroll[tab] = layout.scroll;
    View {
        tabs: tabs.iter().map(|t| t.name.to_uppercase()).collect(),
        tab,
        lines,
        layout,
        picked,
        help_title,
        help_text,
        options,
        choosing: s.menu.place.choosing,
        notes,
        foot_note,
        pad: s.menu.place.pad,
        ask_reset: s.menu.place.ask_reset,
        see: EXTRAS[SEE].values[extra_at(&s.file, &EXTRAS[SEE])].0.parse().unwrap_or(20),
        text: TEXT_SCALES[extra_at(&s.file, &EXTRAS[TEXT])],
    }
}

/// The lines under the options of the help: when a change takes effect and
/// how the thing stands. A part after a tab is drawn in white.
fn notes(s: &State, item: Item) -> Vec<String> {
    let mut notes = Vec::new();
    match item {
        Item::Opt(o) => {
            let opt = &s.opts[o];
            if matches!(opt.def.key, "scaling_mode" | "upscaler_mode") {
                let (w, h) = output_size(s);
                notes.push(format!("Saída: {w} x {h}."));
            }
            match (&opt.env, opt.def.env) {
                (Some((text, _)), Some(var)) => {
                    notes.push(format!("Definido por {var}={text} no ambiente; o valor do arquivo não é usado."));
                    if opt.def.target == Target::UpscalerScale {
                        notes.push(format!("\t{}", super::ours_status(opt.def.target)));
                    }
                }
                _ => {
                    let when = opt.when(s.live);
                    let running = if opt.wanted != opt.running && !matches!(when, When::Now | When::Reset) {
                        format!("Nesta execução: {}.", display(opt, opt.running))
                    } else {
                        super::ours_status(opt.def.target)
                    };
                    notes.push(format!("{}\t{running}", ptbr::when(when)));
                }
            }
            if opt.env.is_none() {
                notes.push(
                    if opt.def.target.layer_default().is_some() {
                        "\tPadrão: o valor que o Caipirinha escolhe (entre parênteses)."
                    } else {
                        "\tPadrão: o valor que o jogo usa por conta própria."
                    }
                    .to_owned(),
                );
            }
            if s.manager.is_none() && opt.def.target.in_block() {
                notes.push("Versão do jogo sem suporte: as opções do jogo não são alteradas.".to_owned());
            }
        }
        Item::Control(row) => {
            let next_start = matches!(row, ControlRow::PromptStyle)
                || (matches!(row, ControlRow::VehicleAutoCenter) && !crate::vehicle::auto_center_hook_active());
            notes.push(
                if next_start {
                    "Salvo em bindings.ini. Passa a valer na próxima inicialização."
                } else {
                    "Aplica na hora e salva em bindings.ini."
                }
                .to_owned(),
            );
            if let ControlRow::Bind(i) = row {
                notes.push(format!("\tTecla padrão: {}.", ptbr::keys(mnk::CONTROLS[i].default_text)));
            }
            match mnk::bindings_path() {
                Some(p) => notes.push(format!("\tArquivo: {}", p.display())),
                None => notes.push(
                    "\tInativo: mouse e teclado desligados (LARP_MNK=0, Enabled=0 ou bindings.ini inválido).".to_owned(),
                ),
            }
        }
        Item::PanelShown | Item::Extra(_) => notes.push("Passa a valer imediatamente.".to_owned()),
    }
    notes
}

// ---------------------------------------------------------------- painting

type Rgb = (u8, u8, u8);

// Caipirinha colours: black ground, white text, one lime accent (#A3E635).
const BACK_TL: Rgb = (0x11, 0x11, 0x11);
const BACK_BL: Rgb = (0x0B, 0x0B, 0x0B);
const BACK_TR: Rgb = (0x1A, 0x1A, 0x1A);
const BACK_BR: Rgb = (0x11, 0x11, 0x11);
const WHITE: Rgb = (0xED, 0xED, 0xEB);
const LIME: Rgb = (0xA3, 0xE6, 0x35);
const LIME_DEEP: Rgb = (0x7A, 0xB4, 0x1E);
const INK: Rgb = (0x0B, 0x0B, 0x10);
const DIM: Rgb = (0xA9, 0xA9, 0xA5);
/// The reset question's cover, solid.
const COVER: Rgb = (0x14, 0x14, 0x18);

const TITLE_FACE: &str = "Bahnschrift SemiBold Condensed";
const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";
const BODY_FACE: &str = "Verdana";

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, count: i32, size: *mut GdiSize) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
}

impl Canvas {
    fn new(w: u32, h: u32) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        // SAFETY: a DC and a DIB section of our own, released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas { dc, bitmap, old, bits: bits.cast(), w: w as i32, h: h as i32, fonts: HashMap::new() })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        // SAFETY: the DIB section's pixels, 4 bytes each, ours while the canvas lives; GDI's
        // drawing so far is finished first.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, (face, px, weight): Font) -> *mut c_void {
        *self.fonts.entry((face, px, weight)).or_insert_with(|| {
            let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
            // SAFETY: a font of our own, deleted in `drop`.
            unsafe { CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, ANTIALIASED_QUALITY, 0, name.as_ptr()) }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        size.cx as f32
    }

    /// Text at `x` with its middle at `mid`.
    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let top = mid - font.1 as f32 * if font.0 == BODY_FACE { 0.70 } else { 0.62 };
        // SAFETY: our DC and font; the text is ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextColor(self.dc, u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16);
            TextOutW(self.dc, x.round() as i32, top.round() as i32, wide.as_ptr(), wide.len() as i32);
        }
    }

    fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    /// `text` cut with "…" to fit `room`.
    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    /// `text` broken into lines no wider than `room`.
    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let pieces = text.split_whitespace().map(|w| format!("{w} "));
        for p in pieces {
            let next = format!("{line}{p}");
            if !line.is_empty() && self.width(next.trim_end(), font) > room {
                lines.push(line.trim_end().to_owned());
                line = p;
            } else {
                line = next;
            }
        }
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// `rgb` over pixel `(x, y)` by `a`; `solid`: the pixel becomes as solid as that much of it.
    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32, solid: bool) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        if a == 1.0 {
            // What the mixing below gives at 1, without it.
            Self::fill(p, (r, g, b), solid);
            return;
        }
        p[0] = mix(p[0], b, a);
        p[1] = mix(p[1], g, a);
        p[2] = mix(p[2], r, a);
        if solid {
            let old = if p[3] == 0 { 255.0 } else { f32::from(p[3]) };
            p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
        }
    }

    /// The pixels of `px` (4 bytes each) become `rgb`, and solid with `solid`: what
    /// [`Canvas::put`] makes of a pixel covered wholly by an opaque colour.
    fn fill(px: &mut [u8], (r, g, b): Rgb, solid: bool) {
        for p in px.chunks_exact_mut(4) {
            p[..3].copy_from_slice(&[b, g, r]);
            if solid {
                p[3] = 255;
            }
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let (left, right) = ((x0.floor() as i32).max(0), (x1.ceil() as i32).min(w));
        // The columns each row covers wholly (`cx` 1 below).
        let (inner_left, inner_right) = ((x0.ceil() as i32).max(left), (x1.floor() as i32).min(right));
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            let mut x = left;
            while x < right {
                if x == inner_left && inner_left < inner_right && a * cy >= 1.0 {
                    // Wholly covered by an opaque colour: filled at once (#5116; the
                    // reset question covers the screen so).
                    let at = (y * w) as usize * 4;
                    Self::fill(&mut px[at + inner_left as usize * 4..at + inner_right as usize * 4], rgb, solid);
                    x = inner_right;
                    continue;
                }
                let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, rgb, a * cx * cy, solid);
                x += 1;
            }
        }
    }

    fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, left: Rgb, right: Rgb) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let span = (x1 - x0).max(1.0);
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
            let t = ((x as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
            let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
            let c = mix_rgb(left, right, t);
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
                let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, c, cx * cy, true);
            }
        }
    }

    fn outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: Rgb, a: f32) {
        self.rect(x0, y0, x1, y0 + t, rgb, a, true);
        self.rect(x0, y1 - t, x1, y1, rgb, a, true);
        self.rect(x0, y0 + t, x0 + t, y1 - t, rgb, a, true);
        self.rect(x1 - t, y0 + t, x1, y1 - t, rgb, a, true);
    }

    /// A shape by its signed distance (negative inside) over its box, smoothed at the edge.
    fn shape(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), rgb: Rgb, a: f32, solid: bool, d: impl Fn(f32, f32) -> f32) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
        let r = h / 2.0;
        let (ax, bx, cy) = (x + r, x + w - r, y + r);
        self.shape((x, y, x + w, y + h), rgb, 1.0, true, |px, py| {
            let qx = px.clamp(ax, bx);
            ((px - qx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: Rgb) {
        self.shape((cx - r, cy - r, cx + r, cy + r), rgb, 1.0, true, |px, py| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r);
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, rgb: Rgb) {
        self.shape((cx - r - t, cy - r - t, cx + r + t, cy + r + t), rgb, 1.0, true, |px, py| {
            (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - t / 2.0
        });
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t / 2.0;
        let b = (ax.min(bx) - r, ay.min(by) - r, ax.max(bx) + r, ay.max(by) + r);
        self.shape(b, rgb, 1.0, true, |px, py| {
            let s = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
            ((px - ax - s * dx).powi(2) + (py - ay - s * dy).powi(2)).sqrt() - r
        });
    }

    /// A chevron pointing left or right, its middle at `(x, y)`, `h` high.
    fn chevron(&mut self, x: f32, y: f32, h: f32, right: bool, rgb: Rgb) {
        let w = h * 0.45 * if right { 1.0 } else { -1.0 };
        let t = (h * 0.13).max(1.4);
        self.line((x - w / 2.0, y - h / 2.0), (x + w / 2.0, y), t, rgb);
        self.line((x + w / 2.0, y), (x - w / 2.0, y + h / 2.0), t, rgb);
    }

    /// The picture as RGBA: GDI's letters (alpha left at 0) made solid.
    fn finish(mut self) -> Vec<[u8; 4]> {
        to_rgba(self.px())
    }
}

/// BGRA pixels to RGBA, an alpha GDI left at 0 made 255 ([`Canvas::finish`]): a word at a
/// time, with no branch, so the compiler does several at once (#5116: at 4K this was a fifth
/// of the painting). Pixels that do not start on a word (never a DIB section's, which start on
/// a page) take the same conversion from their bytes.
fn to_rgba(px: &[u8]) -> Vec<[u8; 4]> {
    fn rgba(bgra: u32) -> [u8; 4] {
        let rgba = (bgra & 0xFF00_FF00) | (bgra >> 16 & 0xFF) | (bgra & 0xFF) << 16;
        (rgba | (u32::from(rgba >> 24 == 0) * 0xFF00_0000)).to_le_bytes()
    }
    // SAFETY: `align_to` is an unsafe fn; any 4 initialised bytes are a valid `u32`.
    let (head, words, tail) = unsafe { px.align_to::<u32>() };
    if head.is_empty() && tail.is_empty() {
        words.iter().map(|&w| rgba(u32::from_le(w))).collect()
    } else {
        px.chunks_exact(4).map(|p| rgba(u32::from_le_bytes([p[0], p[1], p[2], p[3]]))).collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created by `new` and `font`, deselected before deletion.
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

/// The reference's measures scaled into the picture: `k` reference pixels to one, and the
/// 16:9 area's corner.
#[derive(Clone, Copy)]
struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale ([`TEXTS`]).
    text: f32,
}

impl Geo {
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    fn px(&self, v: f32) -> u32 {
        (v * self.k * self.text).round().max(8.0) as u32
    }
}

/// A row's control at the right of the list, its middle at `mid`.
#[allow(clippy::too_many_arguments)]
fn draw_control(
    c: &mut Canvas,
    geo: Geo,
    control: Control,
    value: &str,
    values: &[String],
    mid: f32,
    arrow_right: f32,
    picked: bool,
    dim: bool,
    font: Font,
    label_end: f32,
    yes_no: (&str, &str),
) {
    let ink = if picked { INK } else if dim { DIM } else { WHITE };
    let chevron_h = geo.s(17.0);
    match control {
        Control::Switch(on) => {
            // The word, then the switch at the right.
            let (x, wd, ht) = (geo.x(875.0), geo.s(61.0), geo.s(28.0));
            let track = if on { LIME } else if picked { (0xB9, 0xB9, 0xB5) } else { (0x8E, 0x8E, 0x8A) };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(3.0);
            let cx = if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, WHITE);
            c.text_right(geo.x(855.0), mid, if on { yes_no.0 } else { yes_no.1 }, font, ink);
        }
        Control::Plain => {
            let room = (geo.x(855.0) - label_end - geo.s(40.0)).max(geo.s(200.0));
            let shown = c.fitted(value, font, room);
            c.text_right(geo.x(arrow_right), mid, &shown, font, ink);
        }
        Control::Choice => {
            // As Darner's: the value, its place in the list ("1 / 4"), then both arrows at the right.
            let left = geo.x(arrow_right - 36.0);
            let right = geo.x(arrow_right);
            let at = values.iter().position(|v| v == value);
            let mut end = geo.x(855.0);
            if let (Some(i), true) = (at, values.len() > 1) {
                let count = format!("{}  /  {}", i + 1, values.len());
                c.text_right(end, mid, &count, font, ink);
                end -= c.width(&count, font) + geo.s(26.0);
            }
            let room = (end - label_end - geo.s(40.0)).max(geo.s(200.0));
            let shown = c.fitted(value, font, room);
            c.text_right(end, mid, &shown, font, ink);
            if values.len() > 1 {
                c.chevron(left, mid, chevron_h, false, ink);
                c.chevron(right, mid, chevron_h, true, ink);
            }
        }
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
fn foot_button(c: &mut Canvas, geo: Geo, right: f32, mid: f32, word: &str, key: char, pad: bool, px: u32) -> f32 {
    let r = geo.s(17.0) * geo.text;
    let gap = geo.s(14.0) * geo.text;
    let key_font = (HEAD_FACE, geo.px(19.0), 400);
    let boxed = |c: &mut Canvas, k: &str| {
        let kw = c.width(k, key_font);
        let key_w = kw + geo.s(22.0);
        c.outline(right - key_w, mid - r, right, mid + r, geo.s(2.0).max(1.0), WHITE, 1.0);
        c.text(right - key_w + geo.s(11.0), mid, k, key_font, WHITE);
        key_w
    };
    let key_w = if key == 'T' {
        boxed(c, if pad { "LB / RB" } else { "Q / E" })
    } else if pad {
        let cx = right - r;
        c.ring(cx, mid, r - geo.s(1.0), geo.s(2.2), WHITE);
        let k = key.to_string();
        let kf = (HEAD_FACE, geo.px(22.0), 400);
        let kw = c.width(&k, kf);
        c.text(cx - kw / 2.0, mid, &k, kf, WHITE);
        2.0 * r
    } else {
        boxed(
            c,
            match key {
                'A' => "ENTER",
                'X' => "ESPAÇO",
                'Y' => "F",
                _ => "ESC",
            },
        )
    };
    let font = (HEAD_FACE, px, 400);
    let ww = c.width(word, font);
    let x = right - key_w - gap - ww;
    c.text(x, mid, word, font, WHITE);
    x
}

/// The picture of `v` for an output `w` x `h`.
/// The menu's background into `px` (BGRA, `w` by `h`): the near-black gradient, darkest bottom
/// left, lightest top right, `alpha` solid.
fn background(px: &mut [u8], w: u32, h: u32, alpha: u8) {
    let (fw, fh) = ((w.max(2) - 1) as f32, (h.max(2) - 1) as f32);
    let row = w as usize * 4;
    // A row is made of its two ends' colours alone, and those change every few rows at most:
    // a row with the same ends as the one above is a copy of it (#5116).
    let mut above = None;
    for y in 0..h as usize {
        let t = y as f32 / fh;
        let ends = (mix_rgb(BACK_TL, BACK_BL, t), mix_rgb(BACK_TR, BACK_BR, t));
        if above == Some(ends) {
            px.copy_within((y - 1) * row..y * row, y * row);
            continue;
        }
        above = Some(ends);
        let (l, r) = ends;
        for x in 0..w as usize {
            let col = mix_rgb(l, r, x as f32 / fw);
            let i = y * row + x * 4;
            px[i..i + 4].copy_from_slice(&[col.2, col.1, col.0, alpha]);
        }
    }
}

/// The question whether to reset the tab, over all of the menu: opaque, so nothing of the
/// menu under it shows.
fn paint_reset(c: &mut Canvas, v: &View, geo: Geo, w: u32, h: u32) {
    let help_font = (BODY_FACE, geo.px(25.0), 400);
    let (foot_mid, foot_px) = (geo.y(1036.0), geo.px(30.0));
    c.rect(0.0, 0.0, w as f32, h as f32, COVER, 1.0, true);
    let big = (HEAD_FACE, geo.px(80.0), 400);
    let mut yy = 448.0;
    for l in c.wrap("RESTAURAR AS CONFIGURAÇÕES PADRÃO?", big, geo.s(900.0)) {
        c.text(geo.x(480.0), geo.y(yy), &l, big, WHITE);
        yy += 86.0;
    }
    let ly = yy - 86.0 + 53.0;
    c.gradient(geo.x(480.0), geo.y(ly), geo.x(1130.0), geo.y(ly) + geo.s(2.0).max(1.0), LIME, mix_rgb(LIME, COVER, 0.8));
    let mut ty = ly + 45.0;
    for l in c.wrap("As configurações desta aba voltarão aos valores padrão.", help_font, geo.s(620.0)) {
        c.text(geo.x(480.0), geo.y(ty), &l, help_font, WHITE);
        ty += 39.0;
    }
    let mut right = geo.x(1884.0);
    right = foot_button(c, geo, right, foot_mid, "NÃO", 'B', v.pad, foot_px);
    right -= geo.s(36.0);
    foot_button(c, geo, right, foot_mid, "SIM", 'A', v.pad, foot_px);
}

fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h)?;
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
    let geo = Geo { k, ox: (w as f32 - 1920.0 * k) / 2.0, oy: (h as f32 - 1080.0 * k) / 2.0, text: v.text };
    if v.ask_reset {
        // It covers the menu wholly: the menu is not painted under it.
        paint_reset(&mut c, v, geo, w, h);
        return Some((w, h, c.finish()));
    }
    // The background: the near-black gradient (darkest bottom left, lightest top right), see-through.
    background(c.px(), w, h, (255.0 * (1.0 - f32::from(v.see) / 100.0)).round() as u8);
    let line_t = geo.s(1.5).max(1.0);
    let tab_font = (TITLE_FACE, geo.px(27.0), 400);
    let heading_font = (HEAD_FACE, geo.px(35.0), 400);
    let label_font = (BODY_FACE, geo.px(24.0), 400);
    let help_font = (BODY_FACE, geo.px(25.0), 400);
    let help_strong = (BODY_FACE, geo.px(25.0), 600);

    // The title and the tabs.
    c.text(geo.x(33.0), geo.y(45.0), "CONFIGURAÇÕES DO CAIPIRINHA", (TITLE_FACE, geo.px(37.0), 400), WHITE);
    // The tab bar: a narrow strip over the list's width, each tab a light see-through
    // block as wide as its name, slanted at both sides, the tab shown white with dark letters.
    // What does not fit is hidden, faded out where it begins; the strip slides so the tab shown
    // is in sight. The keys that turn the tabs at both ends.
    let (ty0, ty1) = (geo.y(77.0), geo.y(112.0));
    let tmid = (ty0 + ty1) / 2.0;
    let (key_l, key_r) = if v.pad { ("LB", "RB") } else { ("Q", "E") };
    let (room0, room1) = (geo.x(76.0), geo.x(985.0));
    let (pad_x, gap, slant, fade) = (geo.s(15.0), geo.s(6.0), geo.s(6.0), geo.s(56.0));
    let widths: Vec<f32> = v.tabs.iter().map(|n| c.width(n, tab_font) + 2.0 * pad_x).collect();
    let mut starts = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for wd in &widths {
        starts.push(x);
        x += wd + gap;
    }
    let row_len = x - gap;
    let room = room1 - room0;
    let shown_end = starts[v.tab] + widths[v.tab] + if v.tab + 1 < widths.len() { fade } else { 0.0 };
    let shift = (shown_end - room).max(0.0).min((row_len - room).max(0.0));
    // The strip's ground before the tabs: what hidden parts and the fade go back to.
    let (sx0, sx1) = (0u32, ((room1 + slant * 2.0 + geo.s(400.0)) as u32).min(w));
    let (sy0, sy1) = ((ty0.floor() as u32).saturating_sub(1), (ty1.ceil() as u32 + 1).min(h));
    let ground: Vec<[u8; 4]> = {
        let bits = c.px();
        (sy0..sy1)
            .flat_map(|y| (sx0..sx1).map(move |x| (x, y)))
            .map(|(x, y)| {
                let i = ((y * w + x) * 4) as usize;
                [bits[i], bits[i + 1], bits[i + 2], bits[i + 3]]
            })
            .collect()
    };
    for (i, name) in v.tabs.iter().enumerate() {
        let x0 = room0 + starts[i] - shift;
        let x1 = x0 + widths[i];
        if x1 <= room0 - slant || x0 >= room1 + slant {
            continue;
        }
        let active = i == v.tab;
        let (hh, s) = (ty1 - ty0, slant);
        // Both sides lean as "/": the bottom further left than the top.
        c.shape((x0 - s, ty0, x1 + s, ty1), WHITE, if active { 1.0 } else { 0.16 }, true, |px, py| {
            let off = s * ((py - ty0) / hh - 0.5);
            (x0 - off - px).max(px - (x1 - off)).max(ty0 - py).max(py - ty1)
        });
        let tw = c.width(name, tab_font);
        c.text(x0 + (widths[i] - tw) / 2.0, tmid, name, tab_font, if active { INK } else { WHITE });
    }
    // Past the ends: the ground again; just inside an end with more hidden past it, a fade to it.
    let (hidden_l, hidden_r) = (shift > 0.5, row_len - shift > room + 0.5);
    {
        let out = c.px();
        for y in sy0..sy1 {
            for x in sx0..sx1 {
                let fx = x as f32 + 0.5;
                let back = if fx < room0 || fx > room1 {
                    1.0
                } else if hidden_r && fx > room1 - fade {
                    (fx - (room1 - fade)) / fade
                } else if hidden_l && fx < room0 + fade {
                    ((room0 + fade) - fx) / fade
                } else {
                    0.0
                };
                if back > 0.0 {
                    let g = ground[((y - sy0) * (sx1 - sx0) + (x - sx0)) as usize];
                    let (i, k) = (((y * w + x) * 4) as usize, back.min(1.0));
                    for b in 0..3 {
                        out[i + b] = (f32::from(out[i + b]) * (1.0 - k) + f32::from(g[b]) * k).round() as u8;
                    }
                    // GDI's letters leave the alpha at 0: the ground's is kept.
                    out[i + 3] = g[3].max(out[i + 3]);
                }
            }
        }
    }
    let right_key = (room0 + row_len.min(room) + geo.s(35.0)).min(room1 + geo.s(35.0));
    for (kname, kx) in [(key_l, geo.x(48.0)), (key_r, right_key)] {
        let kf = (HEAD_FACE, geo.px(19.0), 700);
        let kw = c.width(kname, kf);
        let (bw, bh) = ((kw + geo.s(12.0)).max(geo.s(30.0)), geo.s(22.0));
        c.rect(kx - bw / 2.0, tmid - bh / 2.0, kx + bw / 2.0, tmid + bh / 2.0, WHITE, 1.0, true);
        c.text(kx - kw / 2.0, tmid, kname, kf, INK);
    }

    let (top, bottom) = (LIST_TOP, LIST_BOTTOM);
    let ys = &v.layout.bounds;
    let scroll = v.layout.scroll;
    let content_end = ys.last().map_or(top, |&(_, end)| end);
    let (lx0, lx1): (f32, f32) = (33.0, 970.0);
    let arrow_right = 925.0;
    let yes_no = ("ligado", "desligado");
    let mut counter = (0, 0);
    for (i, (l, &(y0, y1))) in v.lines.iter().zip(ys).enumerate() {
        if matches!(l, Line::Row { .. }) {
            counter.1 += 1;
            if i == v.picked {
                counter.0 = counter.1;
            }
        }
        let (y0, y1) = (y0 - scroll, y1 - scroll);
        if y0 < top - 0.5 || y1 > bottom + 0.5 {
            continue;
        }
        // A heading is not left at the foot without its first row.
        if matches!(l, Line::Heading(_)) && ys.get(i + 1).is_some_and(|&(_, next)| next - scroll > bottom + 0.5) {
            continue;
        }
        let mid = geo.y((y0 + y1) / 2.0);
        match l {
            Line::Heading(title) => c.text(geo.x(lx0), geo.y(y0 + 35.0), title, heading_font, WHITE),
            Line::Row { label, value, values, control, dim, pending } => {
                let picked = i == v.picked;
                let ink = if picked { INK } else if *dim { DIM } else { WHITE };
                if picked {
                    c.gradient(geo.x(lx0), geo.y(y0 + 2.0), geo.x(lx1), geo.y(y1 - 2.0), LIME, LIME_DEEP);
                } else {
                    c.rect(geo.x(lx0), geo.y(y1) - line_t, geo.x(950.0), geo.y(y1), WHITE, 0.18, false);
                }
                if *pending {
                    c.disc(geo.x(lx0 + 7.0), mid, geo.s(3.5), LIME);
                }
                let label = c.fitted(label, label_font, geo.s(520.0));
                c.text(geo.x(lx0 + 16.0), mid, &label, label_font, ink);
                let label_end = geo.x(lx0 + 16.0) + c.width(&label, label_font);
                draw_control(&mut c, geo, *control, value, values, mid, arrow_right, picked, *dim, label_font, label_end, yes_no);
            }
        }
    }
    // Where the row picked is in the list, under it at the left: "17 / 24".
    if counter.0 > 0 {
        let (cf, cy) = ((BODY_FACE, geo.px(23.0), 400), geo.y(879.0));
        let here = counter.0.to_string();
        let rest = format!("  /  {}", counter.1);
        c.text(geo.x(lx0), cy, &here, cf, WHITE);
        let hw = c.width(&here, cf);
        c.text(geo.x(lx0) + hw, cy, &rest, cf, DIM);
    }
    // More above or below: a thin light bar at the list's right, as long as the part shown.
    let total = content_end - top;
    if total > bottom - top + 0.5 {
        let (bx0, bx1) = (geo.x(978.0), geo.x(985.0));
        let shown = (bottom - top) / total;
        let t0 = top + (bottom - top) * (scroll / total);
        let t1 = (t0 + (bottom - top) * shown).min(bottom);
        c.rect(bx0, geo.y(t0), bx1, geo.y(t1), WHITE, 0.3, true);
    }

    // The help on the right: the title level with the first heading, a lime line under it,
    // then the text 39 a line.
    let (hx0, hx1): (f32, f32) = (1182.0, 1869.0);
    let mut hy = top;
    c.text(geo.x(hx0), geo.y(hy + 35.0), &v.help_title, heading_font, WHITE);
    c.rect(geo.x(hx0), geo.y(hy + 63.0), geo.x(hx1), geo.y(hy + 63.0) + line_t, LIME, 0.9, true);
    hy += 109.0;
    let step = 39.0;
    for l in c.wrap(&v.help_text, help_font, geo.s(hx1 - hx0)) {
        c.text(geo.x(hx0), geo.y(hy), &l, help_font, WHITE);
        hy += step;
    }
    if v.options.len() > 1 {
        hy += 18.0;
        c.text(geo.x(hx0), geo.y(hy), "Opções", help_strong, WHITE);
        hy += 40.0;
        // A long list is shown around the value the cursor is on.
        let on = v.choosing.or_else(|| v.options.iter().position(|o| o.1)).unwrap_or(0);
        let fit = (((960.0 - hy) / 38.0) as usize + 1).max(1);
        let from = on.saturating_sub(fit / 2).min(v.options.len().saturating_sub(fit));
        for (n, (o, current)) in v.options.iter().enumerate().skip(from) {
            if hy > 960.0 {
                break;
            }
            if v.choosing == Some(n) {
                c.rect(geo.x(hx0), geo.y(hy - 19.0), geo.x(hx1), geo.y(hy + 19.0), WHITE, 0.25, true);
                c.rect(geo.x(hx0), geo.y(hy - 19.0), geo.x(hx0 + 6.0), geo.y(hy + 19.0), LIME, 0.9, true);
            }
            c.text(geo.x(hx0 + 26.0), geo.y(hy), o, if *current { help_strong } else { help_font }, if *current { LIME } else { WHITE });
            hy += 38.0;
        }
    }
    if !v.notes.is_empty() {
        hy += 18.0;
        for note in &v.notes {
            // A line after a tab: plain help under the lime warning, in white.
            let (warn, plain) = note.split_once('\t').unwrap_or((note.as_str(), ""));
            for (part, ink, f) in [(warn, LIME, (BODY_FACE, geo.px(23.0), 400)), (plain, WHITE, help_font)] {
                for l in c.wrap(part, f, geo.s(hx1 - hx0)) {
                    if hy > 990.0 {
                        break;
                    }
                    c.text(geo.x(hx0), geo.y(hy), &l, f, ink);
                    hy += step;
                }
            }
        }
    }

    // The foot: what the menu says, and the buttons.
    let foot_mid = geo.y(1036.0);
    let foot_px = geo.px(30.0);
    let mut right = geo.x(1884.0);
    const BUTTONS: [(&str, char); 5] = [
        ("REDEFINIR TUDO", 'Y'),
        ("PADRÃO", 'X'),
        ("TROCAR ABA", 'T'),
        ("SELECIONAR", 'A'),
        ("VOLTAR", 'B'),
    ];
    for (word, key) in BUTTONS.iter().rev() {
        right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, foot_px);
        right -= geo.s(36.0);
    }
    if let Some(note) = &v.foot_note {
        let f = (BODY_FACE, geo.px(24.0), 400);
        let beside = right - geo.x(33.0);
        let (mid, room) = if c.width(note, f) <= beside { (foot_mid, beside) } else { (geo.y(990.0), geo.s(1851.0)) };
        let note = c.fitted(note, f, room);
        c.text(geo.x(33.0), mid, &note, f, LIME);
    }

    Some((w, h, c.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_option_has_portuguese_texts() {
        for def in larp_game::settings::SETTINGS.iter().filter(|d| !d.at_launch() && !d.ini_only()) {
            assert!(ptbr::setting_known(def.key), "{}", def.key);
        }
        for control in mnk::CONTROLS {
            assert!(ptbr::bind_known(control.key), "{}", control.key);
        }
    }

    #[test]
    fn the_layout_names_options_that_exist() {
        for (_, sections) in LAYOUT {
            for (_, named) in *sections {
                for n in *named {
                    if let Named::Key(key) = n {
                        assert!(larp_game::settings::SETTINGS.iter().any(|d| d.key == *key), "{key}");
                    }
                }
            }
        }
        assert_eq!(EXTRAS[SEE].key, "menu_see");
        assert_eq!(EXTRAS[TEXT].key, "menu_text");
    }

    #[test]
    fn the_menu_paints() {
        let view = View {
            tabs: vec!["TELA".into()],
            tab: 0,
            lines: vec![Line::Heading("SAÍDA".into())],
            layout: ListLayout { bounds: vec![(LIST_TOP, LIST_TOP + 68.0)], scroll: 0.0 },
            picked: 0,
            help_title: String::new(),
            help_text: String::new(),
            options: Vec::new(),
            choosing: None,
            notes: Vec::new(),
            foot_note: None,
            pad: false,
            ask_reset: false,
            see: 20,
            text: 1.0,
        };
        let (w, h, pixels) = paint(&view, 1280, 720).unwrap();
        assert_eq!(pixels.len(), (w * h) as usize);
    }
}
