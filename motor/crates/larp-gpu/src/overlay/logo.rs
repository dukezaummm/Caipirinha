//! The Caipirinha symbol, the mark in the performance panels' heading: the
//! product's icon (`arte/icone.png`) cut to the glass and lime, its dark
//! ground made see-through (each pixel's coverage its brightness above the
//! ground), reduced to [`W`] x [`H`] straight-alpha RGBA (`logo/symbol.rgba`,
//! the crate has no PNG decoder).

use std::sync::{Arc, Mutex};

/// The stored picture's size.
pub(crate) const W: u32 = 89;
pub(crate) const H: u32 = 96;

static RGBA: &[u8] = include_bytes!("logo/symbol.rgba");

/// A picture: its width, its height and straight-alpha pixels, rows top to bottom.
pub(crate) type Mark = Arc<(u32, u32, Vec<[u8; 4]>)>;

/// The symbol `height` pixels high (its width in proportion), each pixel the mean of those it
/// covers. The last few sizes asked are kept.
pub(crate) fn symbol(height: u32) -> Mark {
    static MADE: Mutex<Vec<(u32, Mark)>> = Mutex::new(Vec::new());
    let height = height.clamp(1, 512);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, m)) = made.iter().find(|m| m.0 == height) {
        return m.clone();
    }
    let width = ((W * height) as f32 / H as f32).round().max(1.0) as u32;
    let m: Mark = Arc::new((width, height, resample((width, height))));
    if made.len() >= 4 {
        made.remove(0);
    }
    made.push((height, m.clone()));
    m
}

/// The stored picture made `nw` x `nh`, its colours averaged by their coverage (a box filter).
fn resample((nw, nh): (u32, u32)) -> Vec<[u8; 4]> {
    let taps = |from: u32, to: u32| -> Vec<Vec<(usize, f32)>> {
        let step = from as f32 / to as f32;
        (0..to)
            .map(|i| {
                let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
                (a.floor() as usize..(b.ceil() as usize).min(from as usize))
                    .map(|j| (j, (((j + 1) as f32).min(b) - (j as f32).max(a)) / step))
                    .filter(|&(_, wt)| wt > 0.0)
                    .collect()
            })
            .collect()
    };
    let (tx, ty) = (taps(W, nw), taps(H, nh));
    let mut out = Vec::with_capacity((nw * nh) as usize);
    for row in &ty {
        for col in &tx {
            let mut sum = [0.0f32; 4];
            for &(y, wy) in row {
                for &(x, wx) in col {
                    let p = &RGBA[(y * W as usize + x) * 4..][..4];
                    let a = f32::from(p[3]) * wy * wx;
                    for n in 0..3 {
                        sum[n] += f32::from(p[n]) * a;
                    }
                    sum[3] += a;
                }
            }
            let a = sum[3];
            let colour = |v: f32| if a > 0.0 { (v / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
            out.push([colour(sum[0]), colour(sum[1]), colour(sum[2]), a.round().clamp(0.0, 255.0) as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_symbol_scales_in_proportion() {
        assert_eq!(super::RGBA.len(), (super::W * super::H * 4) as usize);
        let small = super::symbol(24);
        assert_eq!((small.0, small.1), (22, 24));
        assert!(small.2.iter().any(|p| p[3] > 200));
        assert!(std::sync::Arc::ptr_eq(&small, &super::symbol(24)));
    }
}
