//! The city of UPROAR: every house by hand, no two neighbours alike, and what stands on a roof stands on it. All of it as seen from the moon in the middle: the side of a house that looks there is lit.
use crate::{ember::air, gfx::*, ink::round, stage::{rgb, Dice}, store::hex, uproar::{poly, star, BLACK, PAPER, RED}};
use std::f64::consts::PI;

/// A window: where, how strong its lamp is, how big. The rows are ROW apart, so the lights can climb floor by floor
pub type Pane = (f64, f64, f64, f64, f64);
pub const ROW: f64 = 23.0;
pub struct House { pub x: f64, pub top: f64, pub w: f64, pub l: Vec<Pane> }
/// The colours of one row of houses: the front of a house, its lit side, what is drawn on it, the edge of light
#[derive(Clone, Copy)]
struct Ink { body: Color, side: Color, fine: Color, rim: Option<Color> }
/// Wide, high (of the tallest), what is on its roof, its windows
type Plan = (f64, f64, u8, u8);
const FRONT: [Plan; 14] = [
    (112.0, 0.62, 0, 0), (92.0, 0.92, 1, 2), (136.0, 0.58, 2, 1), (88.0, 0.80, 3, 3), (120.0, 0.66, 4, 0), (104.0, 1.00, 5, 2), (128.0, 0.55, 6, 1),
    (84.0, 0.84, 7, 0), (118.0, 0.52, 8, 3), (106.0, 0.90, 9, 1), (96.0, 0.68, 10, 2), (124.0, 0.76, 11, 0), (86.0, 0.96, 12, 3), (110.0, 0.60, 13, 1),
];
const BACK: [Plan; 9] = [(96.0, 0.86, 5, 9), (124.0, 0.62, 13, 9), (82.0, 1.0, 1, 9), (112.0, 0.72, 0, 9), (90.0, 0.94, 3, 9), (130.0, 0.58, 8, 9), (78.0, 0.90, 12, 9), (118.0, 0.70, 11, 9), (100.0, 0.80, 9, 9)];
const FAR: [Plan; 7] = [(70.0, 0.8, 99, 9), (54.0, 1.0, 1, 9), (96.0, 0.6, 99, 9), (62.0, 0.9, 5, 9), (84.0, 0.7, 99, 9), (50.0, 0.96, 12, 9), (76.0, 0.66, 3, 9)];

unsafe fn bx(p: &Pen, x: f64, y: f64, w: f64, h: f64, c: Color) { p.fill(rect(x as f32, y as f32, w as f32, h as f32), 0.0, c) }
unsafe fn ln(p: &Pen, a: f64, b: f64, c: f64, d: f64, w: f32, k: Color) { p.line(&[[a as f32, b as f32], [c as f32, d as f32]], w, k) }
/// A mast out of rods, from wide to thin
unsafe fn lattice(p: &Pen, x: f64, y: f64, w: f64, h: f64, c: Color) {
    let at = |t: f64| w / 2.0 * (1.0 - t * 0.86);
    for s in [-1.0, 1.0] { ln(p, x + s * w / 2.0, y + 4.0, x + s * at(1.0), y - h, 2.4, c) }
    let n = (h / 11.0) as i32;
    for i in 0..n { let (a, b) = (i as f64 / n as f64, (i + 1) as f64 / n as f64); let s = if i % 2 > 0 { 1.0 } else { -1.0 }; ln(p, x - s * at(a), y - h * a, x + s * at(b), y - h * b, 1.5, c) }
}
/// What stands on a flat roof at y, from x to x + w. Everything goes a little into the house under it
unsafe fn roof(p: &Pen, kind: u8, x: f64, y: f64, w: f64, k: &Ink) {
    let c = k.body;
    let m = x + w / 2.0;
    match kind {
        0 => { // a water tank on its legs
            let (r, x) = (w * 0.21, x + w * 0.40);
            for s in [-0.86, -0.3, 0.3, 0.86] { ln(p, x + s * r, y + 4.0, x + s * r * 0.9, y - 25.0, 3.0, c) }
            for (a, b, s) in [(4.0, 14.0, 1.0), (14.0, 25.0, -1.0)] { ln(p, x - s * r * 0.86, y - a, x + s * r * 0.86, y - b, 1.6, c) }
            bx(p, x - r - 3.0, y - 27.0, r * 2.0 + 6.0, 4.0, c);
            poly(p, &[x - r, y - 25.0, x - r * 0.93, y - 62.0, x + r * 0.93, y - 62.0, x + r, y - 25.0], c, None);
            for i in 1..4 { ln(p, x - r * 0.96, y - 25.0 - i as f64 * 9.4, x + r * 0.96, y - 25.0 - i as f64 * 9.4, 1.0, k.fine) }
            poly(p, &[x - r * 1.12, y - 61.0, x, y - 80.0, x + r * 1.12, y - 61.0], c, None);
            ln(p, x, y - 78.0, x, y - 88.0, 2.0, c);
            bx(p, x + r + 16.0, y - 17.0, w * 0.17, 21.0, c); // the way up to the roof
        }
        1 => { // two steps back, and a long needle
            for (a, h) in [(0.72, 26.0), (0.44, 50.0), (0.2, 66.0)] { bx(p, m - w * a / 2.0, y - h, w * a, h + 4.0, c); ln(p, m - w * a / 2.0, y - h + 3.0, m + w * a / 2.0, y - h + 3.0, 1.0, k.fine) }
            poly(p, &[m - 3.4, y - 64.0, m - 0.6, y - 142.0, m + 0.6, y - 142.0, m + 3.4, y - 64.0], c, None);
            for (h, r) in [(70.0, 6.0), (88.0, 4.4), (103.0, 3.2)] { round(p, m, y - h, r, c) }
        }
        2 => { // a poster on a frame
            let (l, r, t, b) = (x + w * 0.10, x + w * 0.90, y - 74.0, y - 20.0);
            for i in 0..4 { let q = l + 8.0 + (r - l - 16.0) * i as f64 / 3.0; ln(p, q, y + 4.0, q, b, 2.6, c); if i < 3 { let n = l + 8.0 + (r - l - 16.0) * (i + 1) as f64 / 3.0; ln(p, q, y, n, b, 1.5, c) } }
            bx(p, l - 4.0, t - 4.0, r - l + 8.0, b - t + 8.0, c);
            if k.rim.is_some() {
                bx(p, l, t, r - l, b - t, PAPER);
                p.clip(rect(l as f32, t as f32, (r - l) as f32, (b - t) as f32), || {
                    let q = l + (r - l) * 0.25;
                    poly(p, &[l, t, l + (r - l) * 0.52, t, l + (r - l) * 0.40, b, l, b], RED, None);
                    for i in 0..3 { let a = l + (r - l) * 0.555 + i as f64 * 6.0; poly(p, &[a, t, a + 2.6, t, a + 2.6 - (r - l) * 0.12, b, a - (r - l) * 0.12, b], RED, None) }
                    round(p, q, (t + b) / 2.0, 19.0, BLACK);
                    star(p, q, (t + b) / 2.0 + 1.0, 15.0, 5, 0.45, 0.0, PAPER);
                });
                p.edged("Impact", "LOUDER", rect((l + (r - l) * 0.34) as f32, t as f32, ((r - l) * 0.86) as f32, (b - t) as f32), 17.5, false, BLACK, Al::C, 2.4, PAPER);
            }
            for i in 0..3 { let q = l + 12.0 + (r - l - 24.0) * i as f64 / 2.0; ln(p, q, t - 2.0, q, t - 11.0, 1.6, c); bx(p, q - 5.0, t - 13.0, 10.0, 3.0, c) } // its lamps
        }
        3 => { // one slope of glass
            poly(p, &[x, y + 3.0, x, y - 44.0, x + 7.0, y - 44.0, x + w, y - 5.0, x + w, y + 3.0], c, None);
            for i in 1..6 { let t = i as f64 / 6.0; ln(p, x + 7.0 + (w - 9.0) * t, y - 40.0 + 38.0 * t, x + 7.0 + (w - 9.0) * t, y, 1.0, k.fine) }
            bx(p, x + 3.0, y - 58.0, 8.0, 20.0, c);
        }
        4 => { // two stacks of a works
            for (a, h, r) in [(0.24, 72.0, 9.0), (0.46, 54.0, 8.0)] {
                let q = x + w * a;
                poly(p, &[q - r, y + 4.0, q - r * 0.72, y - h, q + r * 0.72, y - h, q + r, y + 4.0], c, None);
                bx(p, q - r * 0.95, y - h - 4.0, r * 1.9, 6.0, c);
                for i in 0..2 { bx(p, q - r * 0.8, y - h + 7.0 + i as f64 * 7.0, r * 1.6, 2.4, k.fine) }
            }
            poly(p, &[x + w * 0.60, y + 4.0, x + w * 0.60, y - 20.0, x + w * 0.74, y - 30.0, x + w * 0.74, y - 20.0, x + w * 0.88, y - 30.0, x + w * 0.88, y + 4.0], c, None);
        }
        5 => { // a crown of fins
            for (a, h) in [(0.86, 15.0), (0.62, 32.0), (0.36, 47.0)] {
                bx(p, m - w * a / 2.0, y - h, w * a, h + 4.0, c);
                for s in [-1.0, 1.0] { bx(p, m + s * w * a / 2.0 - 2.5, y - h - 8.0, 5.0, 12.0, c) }
            }
            for i in -2..=2 { ln(p, m + i as f64 * w * 0.06, y - 42.0, m + i as f64 * w * 0.06, y + 2.0, 1.0, k.fine) }
            poly(p, &[m - 7.0, y - 45.0, m, y - 78.0, m + 7.0, y - 45.0], c, None);
        }
        6 => { // the way up, machines, a rail
            bx(p, x + w * 0.10, y - 30.0, w * 0.22, 34.0, c);
            poly(p, &[x + w * 0.07, y - 29.0, x + w * 0.07, y - 36.0, x + w * 0.35, y - 31.0, x + w * 0.35, y - 29.0], c, None);
            for a in [0.46, 0.62] { let q = x + w * a; bx(p, q, y - 15.0, w * 0.13, 19.0, c); round(p, q + w * 0.065, y - 7.0, 4.6, k.fine); round(p, q + w * 0.065, y - 7.0, 3.2, c) }
            let n = 9; for i in 0..=n { let q = x + 2.0 + (w - 4.0) * i as f64 / n as f64; ln(p, q, y + 2.0, q, y - 10.0, 1.3, c) }
            ln(p, x + 1.0, y - 10.0, x + w - 1.0, y - 10.0, 1.6, c);
            ln(p, x + w * 0.88, y + 2.0, x + w * 0.88, y - 46.0, 2.0, c);
            ln(p, x + w * 0.88 - 7.0, y + 2.0, x + w * 0.88 - 7.0, y - 30.0, 1.6, c);
            round(p, x + w * 0.88, y - 46.0, 2.6, c);
        }
        7 => { // a big ear that looks up
            let (q, r) = (x + w * 0.46, w * 0.27);
            poly(p, &[q - 11.0, y + 4.0, q - 3.0, y - 20.0, q + 3.0, y - 20.0, q + 11.0, y + 4.0], c, None);
            p.turned(q as f32, (y - 25.0) as f32, -0.62, || {
                poly(p, &(0..=20).flat_map(|i| { let (s, k) = (PI * i as f64 / 20.0).sin_cos(); [r * k, r * 0.56 * s - r * 0.30] }).collect::<Vec<_>>(), c, None);
                ln(p, -r, -r * 0.30, r, -r * 0.30, 2.0, k.fine);
                ln(p, -r * 0.6, -r * 0.3, 0.0, -r * 1.05, 1.6, c); ln(p, r * 0.6, -r * 0.3, 0.0, -r * 1.05, 1.6, c);
                round(p, 0.0, -r * 1.05, 3.4, c);
            });
            bx(p, x + w * 0.76, y - 12.0, w * 0.16, 16.0, c);
        }
        8 => { // an old roof with its little windows
            poly(p, &[x - 5.0, y + 3.0, x - 5.0, y - 3.0, x + w * 0.14, y - 40.0, x + w * 0.86, y - 40.0, x + w + 5.0, y - 3.0, x + w + 5.0, y + 3.0], c, None);
            bx(p, x + w * 0.12, y - 43.0, w * 0.76, 5.0, c);
            for a in [0.30, 0.50, 0.70] { let q = x + w * a; bx(p, q - 7.0, y - 27.0, 14.0, 20.0, k.fine); bx(p, q - 5.0, y - 23.0, 10.0, 14.0, c); poly(p, &[q - 10.0, y - 25.0, q, y - 34.0, q + 10.0, y - 25.0], c, None); ln(p, q - 10.0, y - 25.0, q, y - 34.0, 1.2, k.fine); ln(p, q, y - 34.0, q + 10.0, y - 25.0, 1.2, k.fine) }
            for (a, h) in [(0.20, 62.0), (0.78, 56.0)] { bx(p, x + w * a, y - h, 11.0, h - 20.0, c); bx(p, x + w * a - 2.0, y - h - 3.0, 15.0, 4.0, c); for i in 0..2 { bx(p, x + w * a + 1.0 + i as f64 * 5.5, y - h - 8.0, 3.5, 6.0, c) } }
        }
        9 => { // still being built: a crane over open floors
            for i in 0..=4 { let q = x + 3.0 + (w - 6.0) * i as f64 / 4.0; ln(p, q, y + 3.0, q, y - 32.0 + (i % 2) as f64 * 5.0, 3.0, c) }
            for h in [12.0, 25.0] { ln(p, x, y - h, x + w, y - h, 3.0, c) }
            let q = x + w * 0.34;
            lattice(p, q, y, 13.0, 84.0, c); // the tower
            bx(p, q - 5.0, y - 92.0, 12.0, 12.0, c);
            let j = y - 92.0;
            ln(p, q - 28.0, j, q + 76.0, j, 2.6, c); ln(p, q - 28.0, j - 8.0, q + 60.0, j - 8.0, 1.4, c); ln(p, q + 60.0, j - 8.0, q + 76.0, j, 1.4, c);
            for i in 0..11 { let a = q - 28.0 + i as f64 * 8.0; ln(p, a, j, a + 4.0, j - 8.0, 1.0, c); ln(p, a + 4.0, j - 8.0, a + 8.0, j, 1.0, c) }
            poly(p, &[q - 3.0, j - 6.0, q + 1.0, j - 28.0, q + 5.0, j - 6.0], c, None);
            ln(p, q + 1.0, j - 27.0, q + 60.0, j - 8.0, 1.1, c); ln(p, q + 1.0, j - 27.0, q - 26.0, j - 7.0, 1.1, c);
            bx(p, q - 30.0, j - 2.0, 13.0, 13.0, c);
            ln(p, q + 50.0, j, q + 50.0, j + 26.0, 1.1, c); bx(p, q + 43.0, j + 25.0, 14.0, 6.0, c);
        }
        10 => { // a round tank with a stair
            let (l, r) = (x + w * 0.14, x + w * 0.80);
            bx(p, l, y - 34.0, r - l, 38.0, c);
            poly(p, &(0..=20).flat_map(|i| { let (s, k) = (PI * i as f64 / 20.0).sin_cos(); [(l + r) / 2.0 + (r - l) / 2.0 * k, y - 33.0 - 12.0 * s] }).collect::<Vec<_>>(), c, None);
            for i in 0..7 { let t = i as f64 / 7.0; bx(p, l + (r - l) * t, y - 4.0 - 28.0 * t, (r - l) / 7.0 + 1.0, 2.0, k.fine) }
            for i in 0..=6 { let q = l + (r - l) * i as f64 / 6.0; ln(p, q, y - 34.0, q, y - 50.0, 1.2, c) }
            ln(p, l, y - 50.0, r, y - 50.0, 1.6, c);
            ln(p, x + w * 0.91, y + 2.0, x + w * 0.91, y - 38.0, 2.0, c);
        }
        11 => { // a dome
            let r = w * 0.31;
            bx(p, m - r * 1.12, y - 13.0, r * 2.24, 17.0, c);
            for i in -3..=3 { ln(p, m + i as f64 * r * 0.3, y - 11.0, m + i as f64 * r * 0.3, y + 1.0, 1.6, k.fine) }
            poly(p, &(0..=26).flat_map(|i| { let (s, k) = (PI * i as f64 / 26.0).sin_cos(); [m + r * k, y - 12.0 - r * 0.98 * s] }).collect::<Vec<_>>(), c, None);
            for i in [-0.55, 0.0, 0.55f64] { p.line(&(0..=12).map(|j| { let (s, c) = (PI / 2.0 * j as f64 / 12.0).sin_cos(); [(m + i * r * c) as f32, (y - 13.0 - r * 0.98 * s) as f32] }).collect::<Vec<_>>(), 1.0, k.fine) }
            bx(p, m - 6.0, y - 24.0 - r, 12.0, 16.0, c);
            poly(p, &[m - 8.0, y - 23.0 - r, m, y - 48.0 - r, m + 8.0, y - 23.0 - r], c, None);
        }
        12 => { // cut at a slant, a sign down its side
            poly(p, &[x, y + 3.0, x, y - 52.0, x + w * 0.5, y - 26.0, x + w, y - 26.0, x + w, y + 3.0], c, None);
            ln(p, x + 1.0, y - 47.0, x + w * 0.5, y - 21.0, 1.2, k.fine);
            for (a, h) in [(0.62, 26.0), (0.74, 40.0), (0.86, 20.0)] { ln(p, x + w * a, y - 24.0, x + w * a, y - 26.0 - h, 1.8, c) }
        }
        13 => { // a mast for the radio
            let q = x + w * 0.62;
            lattice(p, q, y, 26.0, 88.0, c);
            for h in [40.0, 64.0] { for s in [-1.0, 1.0] { round(p, q + s * 9.0, y - h, 4.6, c) } }
            ln(p, q, y - 86.0, q, y - 108.0, 1.8, c);
            bx(p, x + w * 0.10, y - 20.0, w * 0.26, 24.0, c);
            bx(p, x + w * 0.08, y - 23.0, w * 0.30, 4.0, c);
        }
        _ => {}
    }
}
/// One house. way: 1 = the moon is to its right
#[allow(clippy::too_many_arguments)]
unsafe fn house(p: &Pen, x: f64, w: f64, q: f64, plan: &Plan, way: f64, low: f64, k: &Ink, d: &mut Dice) -> House {
    let sw = w * 0.17;
    let (fx, fw) = (if way > 0.0 { x } else { x + sw }, w - sw);
    let (e, o) = if way > 0.0 { (x + fw, x + w) } else { (x + sw, x) }; // the corner, and the far end of the side
    let y = -q;
    if plan.2 != 3 || way < 0.0 { roof(p, plan.2, fx, y, fw, k) } else { p.by([-1.0, 0.0, 0.0, 1.0, (fx * 2.0 + fw) as f32, 0.0], || roof(p, plan.2, fx, y, fw, k)) } // the slope always falls towards the moon
    poly(p, &[e, y, o, y + sw * 0.55, o, low, e, low], k.side, None);
    bx(p, fx, y, fw, low - y, k.body);
    if let Some(c) = k.rim { // light on its edge, and a side that is printed darker and darker
        for i in 0..((low - y) / 9.0) as i32 { let b = y + 16.0 + i as f64 * 9.0; let r = (((b - y) / 230.0).min(1.0)) * 4.3; if r > 0.7 { for j in 0..3 { let a = 4.0 + j as f64 * 7.0 + (i % 2) as f64 * 3.5; if a < sw - 1.0 { round(p, e + way * a, b, r.min(sw - a), k.body) } } } }
        ln(p, e, y + 1.0, o, y + sw * 0.55 + 1.0, 2.2, c);
    }
    bx(p, fx - 2.5, y - 2.0, fw + 5.0, 6.0, k.body);
    bx(p, fx, y + 7.0, fw, 1.6, k.fine);
    let top = y + 20.0;
    let mut l = vec![];
    if plan.3 < 9 {
        let (ww, wh, gap) = [(9.0, 12.0, 17.0), (24.0, 8.0, 30.0), (5.5, 16.0, 12.5), (13.0, 13.0, 21.0)][plan.3 as usize % 4];
        let n = ((fw - 12.0 + gap - ww) / gap).floor().max(1.0);
        let from = fx + (fw - (n * gap - gap + ww)) / 2.0;
        let mut b = top;
        let mut j = 0;
        while b < 200.0 {
            let machines = plan.3 != 1 && j % 7 == 5; // a floor without windows now and then
            if machines { bx(p, fx, b + 3.0, fw, 1.4, k.fine); bx(p, fx, b + 9.0, fw, 1.4, k.fine) }
            else { for i in 0..n as i32 { l.push((from + i as f64 * gap, b, d.one(), ww, wh)) } }
            b += ROW; j += 1;
        }
    } else { for i in 0..4 { let b = y + 26.0 + i as f64 * 30.0; if i % 2 == 0 { bx(p, fx + 7.0, b, fw - 14.0, 1.6, k.fine) } } }
    if plan.2 == 12 && k.rim.is_some() { // the sign
        let a = if way > 0.0 { fx + 6.0 } else { fx + fw - 24.0 };
        l.retain(|z| z.0 + z.3 < a - 2.0 || z.0 > a + 20.0 || z.1 > y + 118.0);
        bx(p, a, y + 6.0, 18.0, 108.0, PAPER); bx(p, a + 2.0, y + 8.0, 14.0, 104.0, RED);
        for (i, c) in ["N", "O", "I", "S", "E"].iter().enumerate() { p.edged("Impact", c, rect(a as f32 - 6.0, (y + 9.0 + i as f64 * 20.0) as f32, 30.0, 22.0), 17.0, false, PAPER, Al::C, 0.0, PAPER) }
    }
    House { x: fx, top, w: fw, l }
}
/// Every place of a row, from the outside to the middle on both sides: a house nearer to the moon stands before the next one. Back: x, wide, which plan, 1 = left of the moon
fn places(plans: &[Plan], from: f64, to: f64, mid: f64, over: f64, shift: usize) -> Vec<(f64, f64, usize, f64)> {
    let mut l = vec![];
    for way in [1.0, -1.0] {
        let (mut x, mut i, mut s) = (mid, 0, vec![]);
        while if way > 0.0 { x > from - 140.0 } else { x < to + 140.0 } {
            let n = (shift + if way > 0.0 { i } else { plans.len() / 2 + i }) % plans.len();
            let w = plans[n].0;
            s.push((if way > 0.0 { x - w } else { x }, w, n, way));
            x -= way * (w - over);
            i += 1;
        }
        s.reverse();
        l.extend(s);
    }
    l
}
/// How high the row may be there: low in the middle, so the moon stands free
fn room(x: f64, mid: f64, deep: f64) -> f64 { 1.0 - deep * (-((x - mid) / 270.0).powi(4)).exp() }
/// The three rows, each on its own slant. slants: where the front and the back one stand. Back come the front houses with their windows
pub unsafe fn paint(p: &Pen, from: f64, to: f64, mid: f64, back: (f64, f64), front: (f64, f64)) -> Vec<House> {
    let on = |(y, a): (f64, f64), f: &mut dyn FnMut()| p.turned(0.0, y as f32, a as f32, f);
    let mut d = Dice(9);
    let k = Ink { body: hex(0xA50E1C), side: hex(0xB81222), fine: hex(0xA50E1C), rim: None };
    on((back.0 - 26.0, 0.02), &mut || for (x, w, n, way) in places(&FAR, from, to, mid + 20.0, 4.0, 0) { house(p, x, w, 268.0 * FAR[n].1 * room(x + w / 2.0, mid, 0.94), &FAR[n], way, 420.0, &k, &mut Dice(3)); });
    let k = Ink { body: hex(0x74091A), side: hex(0x9A0D1B), fine: hex(0x5C0713), rim: None };
    on(back, &mut || {
        for (x, w, n, way) in places(&BACK, from, to, mid - 30.0, 5.0, 3) {
            let mut b = BACK[n];
            if (x + w / 2.0 - mid).abs() < 340.0 { b.2 = match b.2 { 1 => 4, 9 => 10, 13 => 6, k => k } } // nothing thin and high before the clock
            house(p, x, w, 236.0 * b.1 * room(x + w / 2.0, mid, 0.97), &b, way, 420.0, &k, &mut Dice(3));
        }
        // it gets darker down there, dot by dot
        for j in 0..16i32 { for i in 0..((to - from) / 12.0) as i32 + 12 { let x = from - 60.0 + i as f64 * 12.0 + (j & 1) as f64 * 6.0; let low = 0.46 + 0.54 * (((x - mid).abs() - 150.0) / 260.0).clamp(0.0, 1.0); round(p, x, -30.0 + j as f64 * 10.4, 0.6 + j as f64 * 0.46 * low, rgb(20, 5, 9, 0.85)) } }
    });
    let k = Ink { body: BLACK, side: hex(0x8E0C19), fine: hex(0x2C2C31), rim: Some(hex(0xF0303F)) };
    let mut l = vec![];
    on(front, &mut || {
        for (x, w, n, way) in places(&FRONT, from, to, mid + 8.0, 6.0, 0) { l.push(house(p, x, w, 262.0 * FRONT[n].1 * room(x + w / 2.0, mid, 0.66), &FRONT[n], way, 420.0, &k, &mut d)) }
        for h in &l { for w in &h.l { bx(p, w.0, w.1, w.3, w.4, hex(0x26262A)) } }
    });
    l
}
/// An edge of torn paper through these points
pub fn torn(l: &[(f64, f64)], rough: f64, seed: f64) -> Vec<f64> {
    let g = air();
    let mut v = vec![];
    for q in l.windows(2) {
        let n = ((q[1].0 - q[0].0) / 5.0).max(1.0) as i32;
        for i in 0..n { let t = i as f64 / n as f64; let x = q[0].0 + (q[1].0 - q[0].0) * t; v.extend([x, q[0].1 + (q[1].1 - q[0].1) * t + (g.fbm(x * 0.055 + seed, seed, 5) - 0.5) * rough]) }
    }
    let e = l[l.len() - 1];
    v.extend([e.0, e.1]);
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbours_differ_and_stand_close() {
        for (plans, over) in [(&FRONT[..], 6.0), (&BACK[..], 5.0), (&FAR[..], 4.0)] { for wide in [1600.0, 2133.0, 3200.0] {
            let (a, b) = (800.0 - wide / 2.0, 800.0 + wide / 2.0);
            let mut l = places(plans, a, b, 898.0, over, 0);
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(l[0].0 <= a && l[l.len() - 1].0 + l[l.len() - 1].1 >= b);
            for q in l.windows(2) { assert!(q[1].0 <= q[0].0 + q[0].1 + 0.01, "a gap"); assert_ne!(plans[q[0].2].2, plans[q[1].2].2, "twice the same") }
        } }
    }
}
