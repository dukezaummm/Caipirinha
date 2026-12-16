//! The performance panel, in a corner of the output. F9 (`larp_hle`'s
//! gameinput) goes through its sizes: small (a compact box painted by
//! [`super::painted`]: the rate, the frame time and the 1 % low), medium
//! (under a "DESEMPENHO" heading with the Caipirinha symbol: the rate, the
//! lows, a graph of the frames' times, frame generation, the card, the
//! processors, the memory by the layer's pools and the pipelines) and off.
//! Shown from the start with `LARP_PERF_OVERLAY` (`mini`, or `1` or `medium`).
//!
//! Hidden, a present reads one atomic here. Shown, each of the title's frames
//! at the host's present notes its time ([`frame`]), and four times a second a
//! worker makes and draws the panel from the recorded times, the frame line's
//! figures ([`second`]), and the system's memory queries.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// The panel's size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Small = 1,
    Medium = 2,
}

impl Size {
    pub fn of(n: u32) -> Size {
        match n % 3 {
            1 => Size::Small,
            2 => Size::Medium,
            _ => Size::Off,
        }
    }
}

/// Presses of F9 so far (`Size::of(TOGGLES)`); [`UNREAD`] until the environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let start = match std::env::var("LARP_PERF_OVERLAY").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => Size::Off,
        "mini" | "small" | "simple" => Size::Small,
        _ => Size::Medium,
    };
    let _ = TOGGLES.compare_exchange(UNREAD, start as u32, Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// The panel's size now.
pub fn size() -> Size {
    Size::of(toggles())
}

/// Whether the panel shows (small or medium).
pub(super) fn panel_open() -> bool {
    Size::of(toggles()) != Size::Off
}

/// Cycles the performance overlay: off, small, medium, off.
pub fn toggle() {
    set_size(match size() {
        Size::Off => Size::Small,
        Size::Small => Size::Medium,
        Size::Medium => Size::Off,
    });
}

/// Shows the panel at `size`.
pub fn set_size(size: Size) {
    let t = toggles();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let _held = sampler::lock();
    let ahead = (size as u32 + 3 - t % 3) % 3;
    if ahead == 0 {
        return;
    }
    TOGGLES.store(t.wrapping_add(ahead), Ordering::Release);
    // What the other size showed does not stay under the next one.
    super::hide_corner();
    super::painted::sized(size);
}

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// Frames shown by a present beyond the one it was given: those Streamline's
/// frame generation adds to it.
pub(crate) fn presented_more(n: u64) {
    PRESENTS.fetch_add(n, Ordering::Relaxed);
}

/// Frame generation as it stands: the frames shown for each of the title's
/// (0: off), its name, whether it is AMD's, and whether our presents are the
/// title's own (the generated ones are counted apart).
pub(super) fn generation() -> (u32, &'static str, bool, bool) {
    if let Some((_, shown_each)) = crate::xefg::status() {
        return (shown_each, "XeSS", false, true);
    }
    let each = crate::dlssfg::generated_each();
    match crate::dlssfg::running() {
        Some(g) if each > 0 => (each + 1, g.name(), matches!(g, crate::dlssfg::Generator::Fsr), false),
        _ => (0, "", false, false),
    }
}

/// The frame line's figures of its last second, as f32 bits (NaN before
/// the first): the card's busy share in percent, and the megabytes of title
/// memory a frame copied.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);

/// The frame line's figures of the second just counted (`host`'s meter).
/// Starts the advisor's worker the first time.
pub(crate) fn second(busy_percent: f64, copied_mb: f64) {
    BUSY.store((busy_percent as f32).to_bits(), Ordering::Relaxed);
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
    super::advisor::start();
}

/// The card's busy share of the last second, percent; `None` before the
/// first.
pub(super) fn gpu_busy() -> Option<f32> {
    Some(f32::from_bits(BUSY.load(Ordering::Relaxed))).filter(|b| !b.is_nan())
}

/// The colour of a frame rate by how smooth it is.
pub(super) fn rate_colour(fps: f64) -> [u8; 3] {
    if fps >= 50.0 {
        [163, 230, 53]
    } else if fps >= 28.0 {
        [242, 202, 66]
    } else {
        [240, 86, 72]
    }
}

/// Thread IDs and kernel + user times from a Windows x64 SystemProcessInformation snapshot.
#[cfg(any(test, all(windows, target_arch = "x86_64")))]
fn process_threads(mut buf: &[u8], me: u32) -> Vec<(u32, u64)> {
    const HEADER: usize = 0x100;
    const THREAD: usize = 0x50;
    while buf.len() >= HEADER {
        let next = u32::from_le_bytes(buf[..4].try_into().unwrap()) as usize;
        let end = if next == 0 { buf.len() } else { next };
        if !(HEADER..=buf.len()).contains(&end) {
            break;
        }
        // UniqueProcessId is at +0x50. +0x68 is the process key (#315).
        let pid = u64::from_le_bytes(buf[0x50..0x58].try_into().unwrap());
        if pid == u64::from(me) {
            let count = u32::from_le_bytes(buf[4..8].try_into().unwrap()) as usize;
            let mut out = Vec::with_capacity(count.min((end - HEADER) / THREAD));
            for thread in buf[HEADER..end].chunks_exact(THREAD).take(count) {
                let tid = u64::from_le_bytes(thread[0x30..0x38].try_into().unwrap()) as u32;
                if tid != 0 {
                    let kernel = i64::from_le_bytes(thread[..8].try_into().unwrap()).max(0) as u64;
                    let user = i64::from_le_bytes(thread[8..16].try_into().unwrap()).max(0) as u64;
                    out.push((tid, kernel + user));
                }
            }
            return out;
        }
        buf = &buf[end..];
    }
    Vec::new()
}

#[cfg(test)]
#[test]
fn thread_sample_matches_the_process_id_and_stays_within_its_record() {
    let mut buf = [0u8; 0x350];
    buf[..4].copy_from_slice(&0x100u32.to_le_bytes());
    buf[0x68..0x70].copy_from_slice(&42u64.to_le_bytes()); // Decoy process key.
    let process = &mut buf[0x100..];
    process[..4].copy_from_slice(&0x150u32.to_le_bytes());
    process[4..8].copy_from_slice(&2u32.to_le_bytes()); // Only one complete thread fits.
    process[0x50..0x58].copy_from_slice(&42u64.to_le_bytes());
    process[0x100..0x108].copy_from_slice(&7i64.to_le_bytes());
    process[0x108..0x110].copy_from_slice(&11i64.to_le_bytes());
    process[0x130..0x138].copy_from_slice(&17u64.to_le_bytes());
    process[0x180..0x188].copy_from_slice(&99u64.to_le_bytes()); // In the next process.
    assert_eq!(process_threads(&buf, 42), [(17, 18)]);
    assert!(process_threads(&buf, 43).is_empty());
}

type CpuPercentages = (f32, f32, Option<f32>);

/// CPU use over the last second or more: this process's and the whole PC's,
/// in percent of all the PC's logical processors, and the busiest thread of
/// this process, in percent of one processor (near 100% that thread is what
/// holds the frame rate back). `None` until two readings a second apart.
/// The thread percentage needs at least one thread common to both readings.
fn cpu_percent() -> Option<CpuPercentages> {
    use std::sync::Mutex;
    use std::time::Instant;

    /// One reading: when, this process's kernel + user time, and the PC's
    /// idle and kernel + user time (all in 100 ns units).
    #[derive(Clone, Copy)]
    struct Reading {
        at: Instant,
        process: u64,
        idle: u64,
        total: u64,
    }
    /// The last reading, the figures of the last full second, and each
    /// thread's kernel + user time at the last reading.
    static LAST: Mutex<(Option<Reading>, Option<CpuPercentages>, Vec<(u32, u64)>)> = Mutex::new((None, None, Vec::new()));

    /// Each thread of this process: its id and kernel + user time (100 ns units).
    /// Uses `NtQuerySystemInformation(SystemProcessInformation)` directly instead
    /// of `CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD)` so it avoids mapping and
    /// unmapping a kernel section (`ZwUnmapViewOfSection`) and ~100 OpenThread
    /// syscalls every second while the F9 overlay is open.
    #[cfg(all(windows, target_arch = "x86_64"))]
    fn threads() -> Vec<(u32, u64)> {
        use std::ffi::c_void;
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;

        #[link(name = "ntdll", kind = "raw-dylib")]
        unsafe extern "system" {
            fn NtQuerySystemInformation(
                class: u32,
                info: *mut c_void,
                len: u32,
                ret_len: *mut u32,
            ) -> i32;
        }

        const SYSTEM_PROCESS_INFORMATION: u32 = 5;
        const STATUS_INFO_LENGTH_MISMATCH: i32 = -1073741820; // 0xC0000004
        static BUF: Mutex<Vec<u8>> = Mutex::new(Vec::new());
        let mut buf = BUF.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if buf.len() < 256 * 1024 {
            buf.resize(256 * 1024, 0);
        }
        let mut ret_len = 0u32;
        for _ in 0..4 {
            // SAFETY: querying SystemProcessInformation into a reusable buffer.
            let st = unsafe {
                NtQuerySystemInformation(
                    SYSTEM_PROCESS_INFORMATION,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut ret_len,
                )
            };
            if st >= 0 {
                // SAFETY: plain process ID query.
                let me = unsafe { GetCurrentProcessId() };
                return process_threads(&buf[..ret_len as usize], me);
            }
            if st == STATUS_INFO_LENGTH_MISMATCH {
                let next_len = (ret_len as usize).max(buf.len() * 2).min(32 * 1024 * 1024);
                buf.resize(next_len, 0);
            } else {
                break;
            }
        }
        Vec::new()
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    fn threads() -> Vec<(u32, u64)> {
        Vec::new()
    }

    #[cfg(windows)]
    fn read() -> Option<Reading> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
        let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        let (mut idle, mut sys_kernel, mut sys_user) = (zero, zero, zero);
        // SAFETY: plain queries filling the FILETIMEs given.
        let ok = unsafe {
            GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) != 0
                && GetSystemTimes(&mut idle, &mut sys_kernel, &mut sys_user) != 0
        };
        // The PC's kernel time includes its idle time.
        ok.then(|| Reading {
            at: Instant::now(),
            process: ticks(kernel) + ticks(user),
            idle: ticks(idle),
            total: ticks(sys_kernel) + ticks(sys_user),
        })
    }
    #[cfg(not(windows))]
    fn read() -> Option<Reading> {
        None
    }

    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = read()?;
    match last.0 {
        Some(before) if now.at.duration_since(before.at).as_secs_f32() >= 1.0 => {
            let total = now.total.saturating_sub(before.total);
            let wall = now.at.duration_since(before.at).as_secs_f64() * 1e7;
            let threads = threads();
            if total > 0 {
                let busy = total.saturating_sub(now.idle.saturating_sub(before.idle));
                let process = now.process.saturating_sub(before.process);
                let pct = |part: u64| (part as f64 * 100.0 / total as f64).clamp(0.0, 100.0) as f32;
                let busiest = threads
                    .iter()
                    .filter_map(|&(id, t)| last.2.iter().find(|p| p.0 == id).map(|p| t.saturating_sub(p.1)))
                    .max();
                let one_core = busiest.map(|t| (t as f64 * 100.0 / wall).clamp(0.0, 100.0) as f32);
                last.1 = Some((pct(process), pct(busy), one_core));
            }
            last.0 = Some(now);
            last.2 = threads;
        }
        Some(_) => {}
        None => {
            last.0 = Some(now);
            last.2 = threads();
        }
    }
    last.1
}

pub(crate) use sampler::frame;

/// Frame times (ms) for the 1% low, 0.1% low, and longest frame. Uses
/// `select_nth_unstable_by` for the mean duration of the slowest fraction.
pub(super) fn frame_lows(times: impl ExactSizeIterator<Item = f32>) -> Option<[f32; 3]> {
    let count = times.len();
    if count < 100 {
        return None;
    }
    let mut samples: Vec<_> = times.collect();
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    samples.select_nth_unstable_by(one - 1, descending);
    let tail = &mut samples[..one];
    tail.sort_unstable_by(descending);
    Some([
        tail.iter().sum::<f32>() / one as f32,
        tail[..tenth].iter().sum::<f32>() / tenth as f32,
        tail[0],
    ])
}

#[cfg(test)]
#[test]
fn frame_lows_match_the_sorted_tail_across_cutoffs_and_ties() {
    for n in [0usize, 99, 100, 101, 200, 999, 1000, 1001, 3600] {
        let mut times: Vec<_> = (0..n).map(|i| (i * 37 % 53 + 5) as f32).collect();
        let got = frame_lows(times.iter().copied());
        if n < 100 {
            assert_eq!(got, None);
            continue;
        }
        times.sort_by(|a, b| b.total_cmp(a));
        let mean = |k: usize| times[..k].iter().sum::<f32>() / k as f32;
        assert_eq!(got, Some([mean(n.div_ceil(100)), mean(n.div_ceil(1000)), times[0]]));
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::mpsc::{Receiver, Sender};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use super::super::{Band, Panel, Row, Span, Tone};
    use crate::hostmem::{Place, Pool};
    use super::{BUSY, COPIED, Ordering, PRESENTS, Size, TOGGLES, toggles};

    /// The panel's width in characters, before it widens to fit its rows.
    const COLUMNS: u16 = 34;
    /// Frames in the graph.
    const GRAPH: usize = COLUMNS as usize * 4;
    /// How often the panel is made anew.
    const REFRESH: Duration = Duration::from_millis(250);
    /// The frames the rate and the time are of: the last second's.
    const RATE_OVER_MS: f32 = 1000.0;
    /// The frames the lows and the longest frame are of: the last minute's.
    const LOWS_OVER_MS: f32 = 60_000.0;
    const PRESENT_SAMPLES: usize = 5;

    /// What the panel is made from, kept while it shows.
    #[derive(Clone)]
    struct Sampler {
        toggles: u32,
        last: Instant,
        times: VecDeque<f32>,
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        presents: VecDeque<(Instant, u64)>,
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);
    /// The output the panel was last asked for, as `width << 32 | height`.
    static OUTPUT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    /// Holds the record still while the size changes.
    pub(super) fn lock() -> MutexGuard<'static, impl Sized> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn held() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn output() -> (u32, u32) {
        match OUTPUT.load(Ordering::Relaxed) {
            0 => (1920, 1080),
            v => ((v >> 32) as u32, v as u32),
        }
    }

    /// The thread that makes and draws the panel.
    fn worker() -> Option<&'static Mutex<Sender<Sampler>>> {
        static WORKER: std::sync::OnceLock<Option<Mutex<Sender<Sampler>>>> = std::sync::OnceLock::new();
        WORKER
            .get_or_init(|| {
                let (to, from) = std::sync::mpsc::channel::<Sampler>();
                std::thread::Builder::new()
                    .name("larp-perf-overlay".into())
                    .spawn(move || draw_panels(from))
                    .inspect_err(|error| tracing::warn!(%error, "performance overlay: no thread to draw it"))
                    .ok()
                    .map(|_| Mutex::new(to))
            })
            .as_ref()
    }

    fn draw_panels(from: Receiver<Sampler>) {
        while let Ok(mut s) = from.recv() {
            while let Ok(newer) = from.try_recv() {
                s = newer;
            }
            let at = output();
            let drawn = std::panic::catch_unwind(|| super::super::render_corner(&layout(&s.figures()), at)).unwrap_or_else(|_| {
                tracing::warn!("performance overlay: drawing panicked");
                None
            });
            // Under the sampler's lock, which a change of size takes: a picture
            // made as the panel is hidden is not shown after.
            let held = held();
            if held.is_none() || TOGGLES.load(Ordering::Acquire) != s.toggles {
                continue;
            }
            match drawn {
                Some(strip) => {
                    let strip = Arc::new(strip);
                    super::super::show_painted_in_corner(Arc::new(move |w, h| {
                        OUTPUT.store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
                        ((w, h) == at).then(|| (strip.0, strip.1, strip.2.clone()))
                    }));
                }
                None => super::super::hide_corner(),
            }
        }
    }

    /// One of the title's frames reached the host's present (on either path).
    pub(crate) fn frame() {
        super::super::advisor::frame();
        match Size::of(toggles()) {
            Size::Off => return,
            Size::Small => return super::super::painted::frame(PRESENTS.load(Ordering::Relaxed)),
            Size::Medium => {}
        }
        let mut held = held();
        let t = TOGGLES.load(Ordering::Acquire);
        if Size::of(t) != Size::Medium {
            return;
        }
        let now = Instant::now();
        if held.as_ref().is_none_or(|s| s.toggles != t) {
            *held = Some(Sampler::new(t, now));
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            s.times.push_back(ms);
            if s.times.len() > GRAPH {
                s.times.pop_front();
            }
            s.minute.push_back(ms);
            s.minute_ms += ms;
            while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
            }
        }
        s.last = now;
        if s.refreshed.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        s.refreshed = Some(now);
        s.presents.push_back((now, PRESENTS.load(Ordering::Relaxed)));
        if s.presents.len() > PRESENT_SAMPLES {
            s.presents.pop_front();
        }
        if let Some(to) = worker() {
            let _ = to.lock().unwrap_or_else(|e| e.into_inner()).send(s.clone());
        }
    }

    fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
        Span { column, text: text.into(), tone }
    }

    fn width(text: &str) -> u16 {
        text.chars().count() as u16
    }

    /// A span that ends at the panel's right edge.
    fn right(text: impl Into<String>, tone: Tone) -> Span {
        let text = text.into();
        span(COLUMNS.saturating_sub(width(&text)), text, tone)
    }

    fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
        Row { band: Band::Plain, spans: vec![span(0, label.to_uppercase(), Tone::Label), right(value, tone)] }
    }

    /// Labelled figures side by side, "|" between them, on as many rows as the width needs.
    fn figure_rows(rows: &mut Vec<Row>, pairs: &[(&str, String)]) {
        let mut from = 0;
        while from < pairs.len() {
            let mut to = from + 1;
            let mut reach = width(pairs[from].0) + 1 + width(&pairs[from].1);
            while to < pairs.len() {
                let more = 2 + width(pairs[to].0) + 1 + width(&pairs[to].1);
                if reach + 1 + more > COLUMNS {
                    break;
                }
                reach += 1 + more;
                to += 1;
            }
            let mut spans = Vec::new();
            let mut at = 0u16;
            for (i, (label, value)) in pairs[from..to].iter().enumerate() {
                if i > 0 {
                    spans.push(span(at, "|", Tone::Dim));
                    at += 2;
                }
                spans.push(span(at, *label, Tone::Label));
                at += width(label) + 1;
                spans.push(span(at, value.clone(), Tone::Text));
                at += width(value) + 1;
            }
            rows.push(Row { band: Band::Plain, spans });
            from = to;
        }
    }

    fn rule() -> Row {
        Row { band: Band::Rule, spans: Vec::new() }
    }

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / f64::from(1u32 << 30)
    }

    fn size(bytes: u64) -> String {
        if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
    }

    fn pool_name(pool: Pool) -> &'static str {
        match pool {
            Pool::Streamed => "texturas por streaming",
            Pool::Textures => "objetos de textura",
            Pool::Copies => "cópias de memória",
            Pool::FedHeap => "heap gráfico",
            Pool::Geometry => "geometria",
            Pool::RayTracing => "ray tracing",
            Pool::Bind => "rascunho de bind",
            Pool::FrameGen => "geração de quadros",
            Pool::Sharpen => "nitidez",
            Pool::RayReconstruction => "reconstrução de raios",
            Pool::Upload => "upload e staging",
            Pool::ReadBack => "leituras de retorno",
            Pool::Diagnostics => "diagnóstico",
            Pool::AliasPool => "pool de alias",
        }
    }

    fn colour(pool: Pool) -> [u8; 3] {
        match pool {
            Pool::Streamed => [86, 156, 255],
            Pool::Textures => [255, 146, 72],
            Pool::Copies => [96, 206, 124],
            Pool::FedHeap => [236, 206, 76],
            Pool::Geometry => [184, 124, 255],
            Pool::RayTracing => [255, 98, 124],
            Pool::Bind => [80, 214, 214],
            Pool::FrameGen => [244, 124, 206],
            Pool::Sharpen => [140, 232, 176],
            Pool::RayReconstruction => [129, 140, 248],
            Pool::Upload => [168, 196, 92],
            Pool::ReadBack => [204, 164, 126],
            Pool::Diagnostics => [164, 164, 196],
            Pool::AliasPool => [226, 232, 120],
        }
    }

    const ACCENT: [u8; 3] = [163, 230, 53];
    const HITCH: [u8; 3] = [236, 84, 72];
    const FREE: [u8; 3] = [112, 140, 100];
    const OTHER: [u8; 3] = [140, 144, 136];
    const UNNAMED: [u8; 3] = [92, 98, 82];
    const ROW_LEAST: u64 = 64 << 20;
    const VRAM_HIGH: f64 = 0.9;

    fn vram(rows: &mut Vec<Row>, budget: u64, used: u64, target: Option<u64>) {
        if budget == 0 {
            rows.push(line("VRAM", format!("{:.1} GB", gb(used)), Tone::Value));
            return;
        }
        let over = if used > budget { Tone::Fixed } else { Tone::Value };
        let high = used as f64 > budget as f64 * VRAM_HIGH || target.is_some_and(|t| used > t);
        rows.push(line("VRAM", format!("{:.1} / {:.1} GB", gb(used), gb(budget)), if high { Tone::Fixed } else { over }));
        if let Some(target) = target {
            rows.push(line("Meta de VRAM", format!("{:.1} GB", gb(target)), if used > target { Tone::Fixed } else { Tone::Value }));
        }
        let left = (i128::from(budget) - i128::from(used)) >> 20;
        rows.push(line("Orçamento restante", format!("{left} MB"), over));
    }

    struct Pools {
        parts: Vec<(&'static str, u64, [u8; 3])>,
        named: u64,
    }

    fn pools() -> Pools {
        let a = crate::hostmem::now();
        let mut parts: Vec<(&'static str, u64, [u8; 3])> =
            a.largest(Place::Card).into_iter().map(|(p, bytes)| (pool_name(p), bytes, colour(p))).collect();
        if a.free[Place::Card as usize] > 0 {
            parts.push(("livre nos heaps", a.free[Place::Card as usize], FREE));
        }
        Pools { parts, named: a.total(Place::Card) }
    }

    fn memory(rows: &mut Vec<Row>, budget: u64, used: u64, pools: &Pools) {
        let mut parts = pools.parts.clone();
        parts.sort_by_key(|(_, bytes, _)| std::cmp::Reverse(*bytes));
        let named = pools.named;
        let unnamed = used.saturating_sub(named);
        let scale = budget.max(used).max(named).max(1);
        let share = |bytes: u64| (u128::from(bytes) * u128::from(u16::MAX) / u128::from(scale)) as u16;
        let meter = |parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8, track: bool| Row {
            band: Band::Meter { parts, mark, thick, segments: 0, track },
            spans: Vec::new(),
        };
        let stacked = parts.iter().map(|(_, bytes, c)| (share(*bytes), *c)).chain([(share(unnamed), UNNAMED)]).collect();
        rows.push(meter(stacked, Some(share(budget)), 4, true));
        if unnamed > 0 {
            let at = parts.iter().position(|p| p.1 < unnamed).unwrap_or(parts.len());
            parts.insert(at, ("sem pool", unnamed, UNNAMED));
        }
        let small: u64 = parts.iter().filter(|p| p.1 < ROW_LEAST).map(|p| p.1).sum();
        parts.retain(|p| p.1 >= ROW_LEAST);
        if small > 0 {
            parts.push(("os menores", small, OTHER));
        }
        for (name, bytes, c) in parts {
            let tone = if c == UNNAMED { Tone::Dim } else { Tone::Rgb(c) };
            let spans = vec![span(0, name.to_uppercase(), tone), right(size(bytes), Tone::Text)];
            rows.push(Row { band: Band::Plain, spans });
            rows.push(meter(vec![(share(bytes), c)], None, 2, false));
        }
    }

    /// Everything one medium panel shows.
    struct Figures {
        /// Rate and frame time of the last second.
        rate: Option<(f32, f32)>,
        /// The rate shown with frame generation.
        shown: Option<f64>,
        render: Option<[u32; 4]>,
        generation: Option<(&'static str, u32)>,
        times: Vec<f32>,
        lows: Option<[f32; 3]>,
        busy: Option<f32>,
        copied: Option<f32>,
        cpu: Option<(f32, f32, Option<f32>)>,
        ram: u64,
        card: Option<([[u64; 4]; 2], Option<u64>, Pools)>,
        framewarp: Option<crate::framewarp::OverlayStats>,
        pipelines: [u64; 4],
        /// What limits the frame rate (`super::super::advisor`).
        limiter: Option<super::super::advisor::Diagnosis>,
    }

    impl Sampler {
        fn new(toggles: u32, now: Instant) -> Self {
            Self {
                toggles,
                last: now,
                times: VecDeque::with_capacity(GRAPH + 1),
                minute: VecDeque::new(),
                minute_ms: 0.0,
                refreshed: None,
                presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
            }
        }

        /// The rate and the frame time of the last second.
        fn rate(&self) -> Option<(f32, f32)> {
            let (mut n, mut sum) = (0u32, 0.0f32);
            // At high frame rates the graph covers less than one second.
            for &ms in self.minute.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            (n > 0).then(|| (n as f32 * 1000.0 / sum, sum / n as f32))
        }

        fn figures(&self) -> Figures {
            let (each, name, _, titles_own) = super::generation();
            let rate = self.rate();
            let shown = match (self.presents.front(), self.presents.back()) {
                _ if each < 2 => None,
                _ if titles_own => rate.map(|(fps, _)| f64::from(fps) * f64::from(each)),
                (Some(&(t0, c0)), Some(&(t1, c1))) if t1 > t0 => Some((c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64()),
                _ => None,
            };
            let finite = |v: &std::sync::atomic::AtomicU32| Some(f32::from_bits(v.load(Ordering::Relaxed))).filter(|v| !v.is_nan());
            Figures {
                rate,
                shown,
                render: crate::dlss::dispatch_sizes(),
                generation: (each > 1).then_some((name, each)),
                times: self.times.iter().copied().collect(),
                lows: super::frame_lows(self.minute.iter().copied()),
                busy: finite(&BUSY),
                copied: finite(&COPIED),
                cpu: super::cpu_percent(),
                ram: crate::host::private_resident(),
                card: crate::host::host()
                    .and_then(|h| h.video_memory_groups())
                    .map(|g| (g, crate::cardmem::figures().map(|f| f.target()), pools())),
                framewarp: crate::framewarp::overlay_stats(),
                pipelines: crate::pipeline::host_counts(),
                limiter: super::super::advisor::latest(),
            }
        }
    }

    fn layout(f: &Figures) -> Panel {
        let mut rows = vec![Row { band: Band::Header, spans: vec![span(0, "DESEMPENHO", Tone::Heading)] }];
        let mut head = Vec::new();
        match f.rate {
            Some((fps, _)) => {
                let rate = format!("{fps:.0}");
                let after = width(&rate) * 2 + 1;
                head.push(span(0, rate, Tone::Rgb(super::rate_colour(f64::from(fps)))));
                head.push(span(after, "FPS", Tone::Label));
            }
            None => {
                head.push(span(0, "-", Tone::Dim));
                head.push(span(3, "FPS", Tone::Label));
            }
        }
        rows.push(Row { band: Band::Head, spans: head });
        let dash = || "-".to_owned();
        let rate_of = |ms: f32| format!("{:.0}", 1000.0 / ms.max(0.001));
        let ms_of = |ms: f32| if ms < 99.95 { format!("{ms:.1} MS") } else { format!("{ms:.0} MS") };
        if let Some([rw, rh, ow, oh]) = f.render {
            rows.push(line("Resolução", format!("{rw}x{rh} > {ow}x{oh}"), Tone::Value));
        }
        let [one, tenth, longest] = f.lows.map_or([None; 3], |l| l.map(Some));
        figure_rows(&mut rows, &[
            ("MÍN", longest.map_or_else(dash, rate_of)),
            ("1% MÍN", one.map_or_else(dash, rate_of)),
            ("0,1% MÍN", tenth.map_or_else(dash, rate_of)),
        ]);
        figure_rows(&mut rows, &[
            ("QUADRO", f.rate.map_or_else(dash, |(_, ms)| ms_of(ms))),
            ("PIOR", longest.map_or_else(dash, ms_of)),
        ]);
        if let (Some(one), Some(tenth)) = (one, tenth) {
            figure_rows(&mut rows, &[("1% MÍN", ms_of(one)), ("0,1% MÍN", ms_of(tenth))]);
        }
        let mut sorted = f.times.clone();
        sorted.sort_by(f32::total_cmp);
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        let top = sorted.last().copied().unwrap_or(0.0).max(1000.0 / 30.0);
        let bars = f
            .times
            .iter()
            .map(|&ms| (((ms / top * 255.0).clamp(0.0, 255.0)) as u8, Tone::Rgb(if ms > 1.5 * median { HITCH } else { ACCENT })))
            .collect();
        let scale = [format!("{top:.0}"), format!("{:.0}", top / 2.0), "0".to_owned()];
        rows.push(Row { band: Band::Bars(bars), spans: scale.into_iter().map(|t| span(0, t, Tone::Dim)).collect() });
        if let Some((name, each)) = f.generation {
            rows.push(rule());
            let mut value = format!("{} {each}X", name.to_uppercase());
            if let Some(shown) = f.shown {
                value += &format!(" | {shown:.0} NA TELA");
            }
            rows.push(line("Ger. quadros", value, Tone::Rgb(ACCENT)));
        }
        if let Some(d) = &f.limiter {
            limiter_rows(&mut rows, d);
        }
        rows.push(rule());
        if let Some(copied) = f.copied {
            let busy = f.busy.map_or_else(dash, |b| format!("{b:.0}%"));
            rows.push(line("GPU", format!("{busy} | {copied:.0} MB/QUADRO"), Tone::Value));
        }
        if let Some((own, pc, busiest)) = f.cpu {
            let tone = if pc >= 90.0 { Tone::Fixed } else { Tone::Value };
            rows.push(line("CPU", format!("{own:.0}% | PC {pc:.0}%"), tone));
            let tone = if busiest.is_some_and(|b| b >= 90.0) { Tone::Fixed } else { Tone::Value };
            rows.push(line("Thread mais cheia", busiest.map_or_else(dash, |b| format!("{b:.0}%")), tone));
        }
        if let Some((g, target, pools)) = &f.card {
            vram(&mut rows, g[0][0], g[0][1], *target);
            memory(&mut rows, g[0][0], g[0][1], pools);
            if g[1][1] >= 1 << 29 {
                let tone = if g[1][1] > g[1][0] { Tone::Fixed } else { Tone::Value };
                rows.push(line("Compartilhada", format!("{:.1} / {:.1} GB", gb(g[1][1]), gb(g[1][0])), tone));
            }
        }
        rows.push(line("RAM", format!("{:.1} GB", gb(f.ram)), Tone::Value));
        // Reflex Frame Warp's figures, while it is on.
        if let Some(fw) = f.framewarp {
            for (label, value, tone) in framewarp_rows(fw) {
                rows.push(line(label, value, tone));
            }
        }
        rows.push(rule());
        let [made, loaded, making, waiting] = f.pipelines;
        rows.push(line("Pipelines", format!("{}", made + loaded), Tone::Value));
        if waiting > 0 {
            let queued = waiting.saturating_sub(making);
            rows.push(line("Compilando", format!("{making} + {queued} NA FILA"), Tone::Fixed));
        }
        Panel { columns: COLUMNS, rows }.fit(COLUMNS)
    }

    /// What limits the frame rate (`super::super::advisor`): the figure,
    /// and under it what helps.
    fn limiter_rows(rows: &mut Vec<Row>, d: &super::super::advisor::Diagnosis) {
        rows.push(line("Limitador", d.short(), d.tone()));
        if let Some(tip) = d.tip() {
            rows.push(Row { band: Band::Plain, spans: vec![right(tip, Tone::Dim)] });
        }
    }

    /// Uma a tres linhas compactas do Reflex Frame Warp, que cabem em [`COLUMNS`].
    /// Um warp bloqueado ou com falha diz o motivo; so o mouse sendo aprendido diz calibrando.
    fn framewarp_rows(fw: crate::framewarp::OverlayStats) -> Vec<(&'static str, String, Tone)> {
        use crate::framewarp::WarpState;
        let mut out = Vec::with_capacity(3);
        let blocked = match fw.state {
            WarpState::MissingDll => Some(("sem DLL latewarp", Tone::Fixed)),
            WarpState::NgxFailed => Some(("NGX falhou", Tone::Fixed)),
            WarpState::BlockedByFg if !fw.with_fg => Some(("off com FG (env)", Tone::Dim)),
            WarpState::BlockedByFg => Some(("FG sem suporte", Tone::Fixed)),
            WarpState::FieldRefused => Some(("campo recusado", Tone::Fixed)),
            WarpState::Stretched => Some(("off: esticado", Tone::Dim)),
            WarpState::CalibratingMouse => Some(("calibrando mouse", Tone::Dim)),
            WarpState::Ready | WarpState::Active => None,
        };
        if let Some((text, tone)) = blocked {
            out.push(("frame warp", text.into(), tone));
            return out;
        }
        if fw.state == WarpState::Ready {
            out.push(("frame warp", "Reflex pronto".into(), Tone::Dim));
            return out;
        }
        out.push(("frame warp", "Reflex".into(), Tone::Rgb(ACCENT)));
        out.push(("atraso do input", format!("{:.1} ms", fw.age_ms), Tone::Value));
        let gpu_ms = fw.gpu_us as f64 / 1000.0;
        out.push(("warp GPU", format!("{gpu_ms:.2} ms  {:.1} graus", fw.warp_deg), Tone::Value));
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::framewarp::{OverlayStats, WarpState};

        #[test]
        fn vram_distinguishes_the_target_from_the_system_budget() {
            let mut rows = Vec::new();
            vram(&mut rows, 8 << 30, 7 << 30, Some(6 << 30));
            assert_eq!(rows[0].spans[1].text, "7.0 / 8.0 GB");
            assert_eq!(rows[0].spans[1].tone, Tone::Fixed);
            assert_eq!(rows[1].spans[1].text, "6.0 GB");
            assert_eq!(rows[2].spans[1].text, "1024 MB");
        }

        #[test]
        fn the_headline_uses_a_second_even_when_the_graph_holds_less() {
            let mut s = Sampler::new(Size::Medium as u32, Instant::now());
            // A 100 ms outlier immediately before the window must stay out.
            s.minute.push_back(100.0);
            s.minute.extend([10.0; 40]);
            s.minute.extend([5.0; 120]);
            let (fps, ms) = s.rate().unwrap();
            assert_eq!((fps.round(), format!("{ms:.1}")), (160.0, "6.2".to_owned()));
        }

        #[test]
        fn framewarp_overlay_rows_fit_columns() {
            let base = OverlayStats {
                state: WarpState::Ready,
                with_fg: true,
                gpu_us: 0,
                age_ms: 0.0,
                warp_deg: 0.0,
            };
            let mut cases = vec![
                OverlayStats { state: WarpState::Active, gpu_us: 120, age_ms: 21.6, warp_deg: 1.4, ..base },
                OverlayStats { state: WarpState::Active, gpu_us: 99_999, age_ms: 100.0, warp_deg: 15.0, ..base },
                OverlayStats { state: WarpState::Ready, gpu_us: 120, age_ms: 21.6, warp_deg: 1.4, ..base },
                OverlayStats { with_fg: false, state: WarpState::BlockedByFg, ..base },
            ];
            cases.extend((0..8).map(|v| OverlayStats { state: WarpState::from_u8(v), ..base }));
            for stats in cases {
                let rows = framewarp_rows(stats);
                assert!(!rows.is_empty());
                for (label, value, _) in &rows {
                    assert!(width(label) + 1 + width(value) <= COLUMNS, "{label} {value}");
                }
                // Only an uncalibrated mouse may claim calibration.
                let calibrating = rows.iter().any(|(_, value, _)| value.contains("calibrando"));
                assert_eq!(calibrating, stats.state == WarpState::CalibratingMouse, "{:?}", stats.state);
                // Warp metrics only while actively warping; Ready always shows Ready.
                assert_eq!(rows.len() > 1, stats.state == WarpState::Active, "{:?}", stats.state);
                if stats.state == WarpState::Ready {
                    assert_eq!(rows[0].1, "Reflex pronto");
                }
            }
        }
    }
}
