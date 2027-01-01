//! AFTERGLOW: the last light over calm dunes, in four moods. The scene for stage.rs, measured on a sheet of 1600 x 900. Little moves, and only what the graphics card shifts by itself.
use crate::{gfx::*, ink::round, stage::*};
use std::f64::consts::{FRAC_PI_2, TAU};

const H: f64 = 900.0;
const SUN: (f64, f64, f64) = (896.0, 600.0, 142.0);
const ROOM: f64 = 60.0; // so far a dune may glide to each side
/// The moods: above, in the middle, at the horizon
pub const MOODS: [[u32; 3]; 4] = [[0x2A1638, 0xC2475F, 0xF6A15C], [0x081D33, 0x12618A, 0x6FD0D8], [0x0A2120, 0x1C6A55, 0xB7D98A], [0x0D0B20, 0x37296E, 0x8A6AD0]];
pub const SKIES: [(&str, &str); 4] = [("", "EVENING"), ("sea", "SEA"), ("wood", "FOREST"), ("night", "DARK NIGHT")];
pub fn mood(s: &str) -> usize { SKIES.iter().position(|x| x.0 == s).unwrap_or(0) }
fn c3(c: u32) -> C { [(c >> 16 & 255) as f64, (c >> 8 & 255) as f64, (c & 255) as f64] }
fn col(c: C, a: f64) -> Color { Color((c[0] / 255.0) as f32, (c[1] / 255.0) as f32, (c[2] / 255.0) as f32, a as f32) }
fn sky(m: usize, v: f64) -> C { let w = MOODS[m].map(c3); ramp(&[(0.0, w[0]), (0.56, w[1]), (0.76, w[2]), (1.0, w[2])], v) }
/// The dunes: where each begins, how solid, of which colour, its curves
const DUNES: [(f64, usize, [f64; 15]); 3] = [
    (0.55, 1, [0.0, 452.0, 120.0, 400.0, 210.0, 415.0, 330.0, 440.0, 560.0, 470.0, 690.0, 436.0, 900.0, 396.0, 430.0]),
    (0.72, 0, [0.0, 492.0, 150.0, 440.0, 270.0, 452.0, 400.0, 486.0, 690.0, 520.0, 820.0, 470.0, 950.0, 450.0, 462.0]),
    (1.0, 0, [0.0, 540.0, 180.0, 492.0, 330.0, 520.0, 480.0, 536.0, 800.0, 560.0, 0.0, 0.0, 0.0, 0.0, 512.0]),
];
/// One dune over the whole sheet and ROOM more on both sides, from: the left edge of the sheet
fn dune(n: usize, from: f64, wide: f64) -> Path {
    let d = &DUNES[n].2;
    let z = (wide + ROOM * 2.0) / 1000.0;
    let (x, y) = (|v: f64| from - ROOM + v * z, |v: f64| v * 1.5);
    let mut f = Path::default();
    f.go(x(0.0), y(d[1])).curve(x(d[2]), y(d[3]), x(d[4]), y(d[5]), x(d[6]), y(d[7]));
    if n == 2 { f.curve(x(630.0), y(552.0), x(d[8]), y(d[9]), x(1000.0), y(d[14])); } // each goes on where the last one pointed to
    else { f.curve(x(2.0 * d[6] - d[4]), y(2.0 * d[7] - d[5]), x(d[8]), y(d[9]), x(d[10]), y(d[11])).curve(x(2.0 * d[10] - d[8]), y(2.0 * d[11] - d[9]), x(d[12]), y(d[13]), x(1000.0), y(d[14])); }
    f.to(x(1000.0), H + 2.0).to(x(0.0), H + 2.0);
    f
}
unsafe fn heaps(p: &Pen, n: usize, m: usize, from: f64, wide: f64) {
    let c = col(c3(MOODS[m][DUNES[n].1]), DUNES[n].0);
    p.polys(&dune(n, from, wide).l, (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
}
/// The sun with its three stripes; its middle at x, y. a: the warm colour below
pub unsafe fn sun(p: &Pen, x: f64, y: f64, r: f64, low: Color, a: Color) {
    let k = r / 92.0;
    let (x, y, r) = (x as f32, y as f32, r as f32);
    let mut from = y - r - 2.0;
    for (at, high) in [(18.0, 4.0), (36.0, 6.0), (55.0, 8.0), (400.0, 0.0)] {
        let to = y + (at * k) as f32;
        p.clip(Rect { l: x - r - 2.0, t: from, r: x + r + 2.0, b: to }, || p.gradient(rect(x - r, y - r, r * 2.0, r * 2.0), r, (0.0, y - r), (0.0, y + r), &[(0.0, Color(1.0, 1.0, 1.0, 0.92)), (0.55, low), (1.0, a)]));
        from = to + (high * k) as f32;
    }
}
fn warm(m: usize) -> Color { let c = mix(c3(MOODS[m][2]), c3(MOODS[m][1]), 0.55); col([c[0] * 1.08, c[1] * 1.08, c[2] * 1.08].map(|v| v.min(255.0)), 1.0) }
/// Before the first dot is drawn: the small one for the colours
pub fn tiny(m: usize) -> Vec<u8> {
    let w = MOODS[m.min(3)].map(c3);
    // how high the last dune stands, close enough
    let land = |u: f64| 0.60 * 1.5 + 0.016 * (u * 9.0).sin();
    dots(96, 54, |u, v| {
        let (x, y) = (u * 1600.0, v * H);
        let mut c = sky(m, v);
        let q = (1.0 - ((x - SUN.0) / 672.0).hypot((y - 645.0) / 315.0)).max(0.0) * 0.75;
        c = mix(c, w[2], q);
        if (x - SUN.0).hypot(y - SUN.1) < SUN.2 { c = mix([250.0; 3], w[2], ((y - SUN.1 + SUN.2) / SUN.2 / 1.1).min(1.0)) }
        if v > land(u) { c = w[0] } else if v > 0.79 { c = mix(c, w[0], 0.72) } else if v > 0.72 { c = mix(c, w[1], 0.55) }
        (c, 1.0)
    }).d
}
fn stars(wide: f64, part: u64) -> Vec<(f64, f64, f64, f64)> {
    let mut d = Dice(701 + part * 97);
    (0..(wide / 1600.0 * 42.0) as usize).map(|_| { let y = d.one(); (d.one() * wide, y * y * 400.0, d.to(1.5, 0.6), d.to(0.65, 0.18)) }).collect()
}

// ---------------------------------------------------------------- the scene
pub struct Afterglow { k: f64, wide: f64, from: f64, stars: [Visual; 2], halo: Visual, dunes: [Visual; 3], loud: f64, fresh: bool }
impl Afterglow {
    pub unsafe fn new(g: &Gfx, root: &Visual, w: f32, h: f32, look: &Look, tasks: &[bool]) -> Afterglow {
        let k = h as f64 / H;
        let wide = w as f64 / k;
        let (m, u) = ((look.pick as usize).min(3), k as f32);
        let from = 800.0 - wide / 2.0;
        let v = |fade: bool| { let mut v = g.visual(); if fade { g.fade(&mut v) } root.add(&v); v };
        let low = col(c3(MOODS[m][2]), 1.0);
        // worked out dot by dot with a grain nobody sees, or such a calm sky shows steps
        let back = v(false);
        let b = g.bitmap(&dots(256, 900, |x, y| { let n = ((x * 2560.0) as u64 * 7919 + (y * 9000.0) as u64 * 104729) % 97; let c = sky(m, y); ([0, 1, 2].map(|i| c[i] + n as f64 / 97.0 - 0.5), 1.0) }));
        g.paint(&back, wide as f32, H as f32, u, |p| if let Some(b) = &b { p.image(b, rect(0.0, 0.0, wide as f32, H as f32), 1.0) });
        let stars = [0, 1].map(|i| { let s = v(true); g.paint(&s, wide as f32, 420.0, u, |p| for (x, y, r, a) in stars(wide, i) { round(p, x, y, r, Color(1.0, 1.0, 1.0, a as f32)) }); s });
        let halo = v(true);
        g.paint(&halo, 1344.0, 630.0, u, |p| p.glow(rect(0.0, 0.0, 1344.0, 630.0), &[(0.0, low.a(0.75)), (0.5, low.a(0.36)), (1.0, low.a(0.0))]));
        let disc = v(false);
        let z = (SUN.2 * 2.0 + 8.0) as f32;
        g.paint(&disc, z, z, u, |p| sun(p, z as f64 / 2.0, z as f64 / 2.0, SUN.2, low, warm(m)));
        disc.at(((SUN.0 - from - z as f64 / 2.0) * k) as f32, ((SUN.1 - z as f64 / 2.0) * k) as f32);
        let dunes = [0, 1, 2].map(|n| { let s = v(false); g.paint(&s, (wide + ROOM * 2.0) as f32, 340.0, u, |p| p.by([1.0, 0.0, 0.0, 1.0, 0.0, -560.0], || p.shift((ROOM - from) as f32, || heaps(p, n, m, from, wide)))); s });
        let mut e = Afterglow { k, wide, from, stars, halo, dunes, loud: 0.0, fresh: true };
        e.turn(g, look, tasks);
        e.step(g, 40.0, 0.0, look);
        e
    }
}
impl Scene for Afterglow {
    /// on: the stars twinkle, the dunes glide, the sun shines with what you hear
    unsafe fn turn(&mut self, _: &Gfx, _: &Look, _: &[bool]) { self.fresh = true }
    unsafe fn step(&mut self, _: &Gfx, t: f64, dt: f32, look: &Look) {
        let still = !look.moves;
        if still && !self.fresh { return; }
        self.fresh = false;
        let t = if still { 40.0 } else { t };
        for (i, s) in self.stars.iter().enumerate() { s.opacity(if look.on[0] { 0.72 + 0.28 * (t * 0.55 + i as f64 * 2.6).sin() } else { 1.0 } as f32) }
        for (i, d) in self.dunes.iter().enumerate() {
            let x = if look.on[1] { (t * [0.045, 0.06, 0.08][i] + i as f64 * 1.9).sin() * [14.0, 30.0, 52.0][i] } else { 0.0 };
            d.at(((x - ROOM) * self.k) as f32, (560.0 * self.k).floor() as f32);
        }
        // the bass, soft
        let want = if look.on[2] && !still { let l = crate::listen::bands(); (l[0].max(l[1]).max(l[2]) as f64).min(1.0) } else { 0.0 };
        self.loud += (want - self.loud) * (dt as f64 * if want > self.loud { 9.0 } else { 2.6 }).min(1.0);
        let z = 1.0 + 0.02 * (t * 0.35).sin() + 0.10 * self.loud;
        self.halo.opacity((0.80 + 0.06 * (t * 0.35).sin() + 0.14 * self.loud) as f32);
        self.halo.matrix([z as f32, 0.0, 0.0, z as f32, ((896.0 - self.from - 672.0 * z) * self.k) as f32, ((645.0 - 315.0 * z) * self.k) as f32]);
        let _ = self.wide;
    }
}
/// The small picture of it
pub unsafe fn card(g: &Gfx, m: usize) -> Option<Com> {
    let b = g.bitmap(&dots(8, 405, |_, v| (sky(m, v), 1.0)))?;
    let low = col(c3(MOODS[m][2]), 1.0);
    g.still(720, 405, 0.45, |p| {
        p.image(&b, rect(0.0, 0.0, 1600.0, 900.0), 1.0);
        for i in 0..2 { for (x, y, r, a) in stars(1600.0, i) { round(p, x, y, r * 1.3, Color(1.0, 1.0, 1.0, a as f32)) } }
        p.glow(rect(224.0, 330.0, 1344.0, 630.0), &[(0.0, low.a(0.66)), (0.5, low.a(0.32)), (1.0, low.a(0.0))]);
        sun(p, SUN.0, SUN.1, SUN.2, low, warm(m));
        for n in 0..3 { heaps(p, n, m, 0.0, 1600.0) }
    })
}

/// The round clock: the sun in glass, the minutes run around it as its light. The pen stands in the middle, 220 to each side
pub unsafe fn face(p: &Pen, h: f64, m: f64, pic: Option<&Com>, bare: bool, whole: bool) {
    const R: f64 = 196.0;
    let c = crate::dusk::pal();
    let at = |k: f64, r: f64| { let (s, q) = (k * TAU - FRAC_PI_2).sin_cos(); ((r * q) as f32, (r * s) as f32) };
    let r = rect(-172.0, -172.0, 344.0, 344.0);
    if !bare { p.turned(-172.0, -172.0, 0.0, || crate::dusk::glass(p, rect(0.0, 0.0, 344.0, 344.0), 172.0, 172.0, 1.4, 1.0)); p.stroke(r, 172.0, Color(1.0, 1.0, 1.0, 0.10), 1.2) }
    match pic {
        Some(b) => { let z = if whole || bare { 166.0 } else { 150.0 }; p.image(b, rect(-z, -z, z * 2.0, z * 2.0), 1.0) }
        None => { glow(p, 0.0, 20.0, 168.0, c.a, 0.34); sun(p, 0.0, 0.0, 96.0, c.a, c.b) }
    }
    // the way of the minutes, and what is over of it
    for i in 0..60 { let q = at(i as f64 / 60.0, R); let z = if i % 5 > 0 { 1.3 } else { 2.6 }; p.fill(rect(q.0 - z, q.1 - z, z * 2.0, z * 2.0), z, Color(1.0, 1.0, 1.0, if i as f64 > m { if i % 5 > 0 { 0.28 } else { 0.55 } } else { 0.0 })) }
    let n = ((m / 60.0 * 90.0).ceil() as usize).max(1);
    for i in 0..n { // from one colour into the other
        let (a, b) = (m / 60.0 * i as f64 / n as f64, m / 60.0 * (i + 1) as f64 / n as f64);
        let (x, y, z) = (at(a, R), at((a + b) / 2.0, R), at(b + if i + 1 < n { 0.0006 } else { 0.0 }, R));
        p.line(&[[x.0, x.1], [y.0, y.1], [z.0, z.1]], 5.0, crate::notch::mix(c.b, c.a, i as f32 / n as f32));
    }
    let q = at(m / 60.0, R);
    glow(p, q.0 as f64, q.1 as f64, 24.0, c.a, 0.9);
    round(p, q.0 as f64, q.1 as f64, 7.0, Color(1.0, 1.0, 1.0, 1.0));
    // the hour: a small light inside
    let q = at(h / 12.0, if pic.is_some() { 160.0 } else { 128.0 });
    glow(p, q.0 as f64, q.1 as f64, 30.0, c.a, 1.0);
    round(p, q.0 as f64, q.1 as f64, 9.0, Color(1.0, 1.0, 1.0, 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dunes_cover_the_whole_width() {
        for n in 0..3 { for wide in [1200.0, 1600.0, 2100.0] { let from = 800.0 - wide / 2.0; let l = &dune(n, from, wide).l[0]; let (a, b) = l.iter().fold((9e9f32, -9e9f32), |m, p| (m.0.min(p[0]), m.1.max(p[0]))); assert!(a as f64 <= from - ROOM + 0.1 && b as f64 >= from + wide + ROOM - 0.1); assert!(l.iter().all(|p| p[1] > 561.0), "{n}") } }
    }
    #[test]
    fn four_moods() { let l: Vec<Vec<u8>> = (0..4).map(tiny).collect(); for i in 0..4 { assert_eq!(l[i].len(), 96 * 54 * 4); for j in 0..i { assert_ne!(l[i], l[j]) } } assert_eq!((mood("sea"), mood(""), mood("x")), (1, 0, 0)) }
}
