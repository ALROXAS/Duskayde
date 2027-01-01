//! GALAXY: a spiral that turns slowly, clouds below it, and a star in the sky for each task. The scene for stage.rs, measured on a sheet of 1600 x 900.
use crate::{ember::air, gfx::*, ink::round, stage::*};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const H: f64 = 900.0;
const CX: f64 = 800.0;
const CY: f64 = 440.0;
const BIG: f64 = 2160.0; // the whole spiral
pub const FACE: &str = "Segoe UI Variable Display|600";
fn clamp(v: f64) -> f64 { v.clamp(0.0, 1.0) }
fn tone(v: f64) -> f64 { 255.0 * (1.0 - (-v).exp()) }
/// Where the stars of the tasks stand
const STARS: [(f64, f64); 7] = [(446.0, 206.0), (650.0, 150.0), (1080.0, 190.0), (1210.0, 470.0), (1130.0, 690.0), (820.0, 720.0), (500.0, 660.0)];

fn nebula(u: f64, v: f64) -> C {
    let g = air();
    let (a, b) = (u * 3.2, v * 1.8);
    let (w1, w2) = (g.fbm(a + 1.7, b + 9.2, 5), g.fbm(a + 8.3, b + 2.8, 5));
    let n = g.fbm(a + w1 * 2.6, b + w2 * 2.6, 7);
    let rd = (1.0 - (g.fbm(a * 1.7 + w2 * 2.0 + 20.0, b * 1.7 + w1 * 2.0, 6) * 2.0 - 1.0).abs()).powi(5);
    let du = clamp((g.fbm(a * 2.2 + w1 * 1.6 + 40.0, b * 2.2 + w2 * 1.6, 6) - 0.46) * 4.5);
    let band = (-((v - 0.46 + (u - 0.5) * 0.42) / 0.34).powi(2)).exp();
    let mut q = [0.012, 0.014, 0.04];
    let mut add = |k: C, s: f64| for i in 0..3 { q[i] += k[i] * s };
    add([0.10, 0.05, 0.34], clamp((n - 0.36) * 2.2) * 0.75 * band);
    add([0.62, 0.10, 0.34], clamp((n - 0.45) * 3.2).powf(1.6) * 0.62 * band);
    add([0.05, 0.34, 0.52], clamp((w2 - 0.46) * 3.4).powf(1.4) * 0.42 * (0.35 + band));
    add([0.95, 0.46, 0.36], rd * clamp((n - 0.44) * 4.0) * 0.34 * band);
    let k = 1.0 - du * 0.8 * band;
    q.map(|z| tone(z * k * 1.35))
}
pub fn spiral(u: f64, v: f64) -> C {
    let g = air();
    let (a, b) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
    let r = a.hypot(b);
    if r >= 1.0 { return [0.0; 3]; }
    let lr = (r + 0.035).ln();
    let (sn, cs) = (-lr * 2.15).sin_cos();
    let (p, q) = (a * cs - b * sn, a * sn + b * cs);
    let w = g.fbm(p * 3.0 + 7.0, q * 3.0 + 7.0, 5) - 0.5;
    let ph = 2.0 * q.atan2(p) + w * 2.2;
    let st = g.fbm(p / (r + 0.12) * 5.0 + 3.0, q / (r + 0.12) * 5.0 + lr * 2.0 + 3.0, 6);
    let fi = g.fbm(p / (r + 0.1) * 13.0 + 60.0, q / (r + 0.1) * 13.0 + lr * 3.0, 5);
    let c = |x: f64, e: f64| (0.5 + 0.5 * x.cos()).powf(e);
    let (arm, spur, ln) = (c(ph, 2.1), c(ph * 2.0 + 1.1 + w * 5.0, 4.0) * 0.3, c(ph - 1.05 + w * 1.5, 6.0));
    let ed = clamp((1.0 - r) / 0.7).powf(1.5);
    let dk = 1.0 - clamp(ln * (0.35 + st) + clamp((fi - 0.55) * 3.0) * 0.55 * clamp(r * 4.0)) * 0.86;
    let l = (0.07 + (arm + spur) * (0.18 + 1.55 * (st * 1.25).powf(2.2))) * (-r * 1.15).exp() * ed * dk * 1.9;
    let k = ramp(&[(0.0, [1.0, 0.80, 0.56]), (0.12, [1.0, 0.68, 0.50]), (0.27, [0.86, 0.44, 0.62]), (0.5, [0.36, 0.46, 1.0]), (1.0, [0.22, 0.56, 1.0])], r);
    let h2 = clamp((g.fbm(p * 19.0 + 80.0, q * 19.0, 3) - 0.6) * 5.0).powf(1.5) * arm * clamp(r * 5.0) * ed;
    let co = (-r * r * 1500.0).exp() * 2.2 + (-r * 17.0).exp() * 0.95 * (1.0 - ln * 0.6);
    [k[0] * l + h2 * 1.1 + co, k[1] * l + h2 * 0.22 + co * 0.80, k[2] * l + h2 * 0.42 + co * 0.55].map(tone)
}
/// Before the first dot is drawn: the small one for the colours
pub fn tiny() -> Vec<u8> {
    let (s, c) = 0.33f64.sin_cos();
    dots(96, 54, |u, v| {
        let (x, y) = (u * 1600.0 - CX, v * H - CY);
        let (x, y) = (x * c - y * s, (x * s + y * c) / 0.47);
        let (a, b) = (nebula(u, v), spiral(0.5 + x / BIG, 0.5 + y / BIG));
        (std::array::from_fn(|i| a[i] + b[i]), 1.0)
    }).d
}
unsafe fn sky(p: &Pen, b: &Com, from: f64, wide: f64) {
    p.image(b, rect(from as f32, 0.0, wide as f32, H as f32), 1.0);
    let mut d = Dice(83);
    const C4: [[i32; 3]; 4] = [[205, 220, 255], [255, 236, 214], [255, 212, 190], [190, 208, 255]];
    for i in 0..(5200.0 * wide / 1600.0) as usize {
        let (a, x, y) = (d.one(), from + d.one() * wide, d.one() * H);
        let c = C4[i & 3];
        round(p, x, y, 0.35 + a.powi(9) * 1.7, rgb(c[0], c[1], c[2], 0.1 + a * a * 0.75));
    }
    for i in 0..(16.0 * wide / 1600.0) as usize {
        let (x, y, q) = (from + d.one() * wide, d.one() * 600.0, d.to(1.0, 0.4));
        glow(p, x, y, 26.0 * q, if i % 3 > 0 { rgb(175, 200, 255, 1.0) } else { rgb(255, 205, 165, 1.0) }, 0.55);
        round(p, x, y, 1.7 * q, crate::panel::WHITE);
    }
}
unsafe fn disc(g: &Gfx, n: u32) -> Option<Com> {
    let b = g.bitmap(&shine(n, n, spiral))?;
    let z = n as f64 / 1500.0;
    Some(g.sheet(n as f32, n as f32, 1.0, |p| {
        p.image(&b, rect(0.0, 0.0, n as f32, n as f32), 1.0);
        let mut d = Dice(1983);
        for i in 0..(16000.0 * z * z) as usize {
            let r = d.one().powf(0.6) * 0.95;
            let a = (r + 0.035).ln() * 2.15 + (i & 1) as f64 * PI + d.to(0.85, -0.85) * d.one();
            let s = d.one();
            let c = [[255, 238, 220], [178, 204, 255], [214, 226, 255]][i % 3];
            let (y, x) = a.sin_cos();
            round(p, n as f64 / 2.0 * (1.0 + r * x), n as f64 / 2.0 * (1.0 + r * y), 0.3 + s.powi(7) * 0.75, rgb(c[0], c[1], c[2], (0.12 + s * s * 0.75) * (1.0 - r).powf(0.6)));
        }
    }))
}
fn cloud(seed: f64, lift: f64, far: bool) -> Pix {
    let g = air();
    dots(900, if far { 300 } else { 260 }, |u, v| {
        let (a, b) = (u * if far { 4.2 } else { 3.0 }, v * if far { 1.5 } else { 1.1 } + seed);
        let edge0 = v + ((u - 0.5).abs() * 2.0).powf(1.6) * lift - if far { 0.62 } else { 0.72 };
        let w = g.fbm(a + 3.0, b + 7.0, 4);
        let n = g.fbm(a + w * 1.8, b + w * 1.4, 7);
        let edge = edge0 + (n - 0.5) * 1.5;
        let d = clamp(edge * 3.2);
        if d <= 0.0 { return ([0.0; 3], 0.0); }
        let up = g.fbm(a + w * 1.8, b + w * 1.4 - 0.05, 6);
        let lit = clamp((n - up) * 9.0 + 0.28) * (-edge.max(0.0) * 2.6).exp();
        let mid = (-((u - 0.52) / 0.34).powi(2)).exp();
        let (c1, c2) = (mix([70.0, 60.0, 190.0], [255.0, 120.0, 150.0], clamp(mid * 1.2 + (w - 0.5) * 1.6)), mix([14.0, 12.0, 38.0], [34.0, 14.0, 46.0], mid));
        (std::array::from_fn(|i| c2[i] * (0.55 + n * 0.8) + c1[i] * lit * if far { 1.15 } else { 0.9 } * (0.45 + mid * 0.9)), d.powf(1.3) * if far { 205.0 } else { 245.0 } / 255.0)
    })
}
/// Your picture made of stars
unsafe fn picture(g: &Gfx, f: &std::path::Path) -> Option<Com> { printed(g, crate::tone::figure(&pixels(f, 700, 700)?, 1.0)) }
pub unsafe fn printed(g: &Gfx, (l, a, z): (Vec<f32>, Vec<bool>, usize)) -> Option<Com> {
    let flat = a.iter().any(|x| !x);
    let r = |u: f64, v: f64| if flat && v > 0.5 { (u * 2.0 - 1.0).abs() } else { (u * 2.0 - 1.0).hypot(v * 2.0 - 1.0) };
    let fade = |u: f64, v: f64| clamp((1.0 - r(u, v)) * 5.0) * if flat { clamp((1.0 - v) * 5.0) } else { 1.0 };
    let base = g.bitmap(&dots(z as u32, z as u32, |u, v| {
        let (i, j) = ((u * z as f64).round() as usize, (v * z as f64).round() as usize);
        // soft: the mean of a few around it
        let (mut s, mut k) = (0.0, 0.0);
        for (x, y) in [(0i64, 0i64), (1, 0), (0, 1), (-1, 0), (0, -1), (2, 1), (-1, 2), (-2, -1), (1, -2)] { let q = ((j as i64 + y).clamp(0, z as i64 - 1) * z as i64 + (i as i64 + x).clamp(0, z as i64 - 1)) as usize; if a[q] { k += 1.0; s += l[q] as f64 } }
        if k == 0.0 { return ([0.0; 3], 0.0); }
        let l = s / k * (0.75 + 0.5 * air().fbm(u * 7.0, v * 7.0, 4));
        (ramp(&[(0.0, [30.0, 20.0, 90.0]), (0.3, [96.0, 50.0, 180.0]), (0.6, [236.0, 110.0, 170.0]), (1.0, [255.0, 226.0, 196.0])], l.powf(0.72)), clamp(0.16 + l.powf(0.75)) * k / 9.0 * fade(u, v) * 220.0 / 255.0)
    }))?;
    g.still(1000, 1000, 1.0, |p| {
        p.image(&base, rect(0.0, 0.0, 1000.0, 1000.0), 1.0);
        let mut d = Dice(808);
        for i in 0..90000 {
            let (x, y) = (d.to(999.0, 0.0), d.to(999.0, 0.0));
            let q = (y / 1000.0 * z as f64) as usize * z + (x / 1000.0 * z as f64) as usize;
            if !a[q] || d.one() > (l[q] as f64).powf(1.5) * 0.62 + 0.012 { continue; }
            let s = d.one();
            let c = [[255, 244, 226], [214, 226, 255], [255, 214, 196]][i % 3];
            round(p, x, y, 0.6 + s.powi(9) * 2.1, rgb(c[0], c[1], c[2], fade(x / 1000.0, y / 1000.0) * (0.35 + 0.65 * s)));
        }
    })
}
pub unsafe fn face(p: &Pen, h: f64, m: f64) { // the pen stands in the middle
    const R: f64 = 322.0;
    let pt = |k: f64, q: f64| { let (s, c) = (k * TAU - FRAC_PI_2).sin_cos(); (q * c, q * s * 0.62) };
    for i in 0..60 {
        let (q, on) = (pt(i as f64 / 60.0, R), i as f64 <= m);
        if i % 5 == 0 { glow(p, q.0, q.1, 15.0, if on { rgb(255, 196, 150, 1.0) } else { rgb(150, 175, 255, 1.0) }, 0.6) }
        round(p, q.0, q.1, if i % 5 > 0 { 1.5 } else { 3.4 }, if on { rgb(255, 232, 206, 0.95) } else { rgb(180, 196, 255, 0.5) });
    }
    let l: Vec<[f32; 2]> = (0..=120).map(|i| { let q = pt((m / 60.0).max(0.001) * i as f64 / 120.0, R); [q.0 as f32, q.1 as f32] }).collect();
    for (w, a) in [(13.0, 0.13), (4.5, 0.35), (1.6, 0.95)] { p.line(&l, w, rgb(255, 200, 165, a)) }
    let q = pt(m / 60.0, R);
    glow(p, q.0, q.1, 54.0, rgb(255, 220, 190, 1.0), 1.0);
    round(p, q.0, q.1, 5.0, crate::panel::WHITE);
    for i in 1..26 { let n = i as f64; let g = pt(h / 12.0 - n * 0.0032, R - 46.0); round(p, g.0, g.1, 5.0 * (1.0 - n / 30.0), rgb(140, 190, 255, 0.5 * (1.0 - n / 26.0))) }
    let z = pt(h / 12.0, R - 46.0);
    glow(p, z.0, z.1, 58.0, rgb(120, 180, 255, 1.0), 1.0);
    round(p, z.0, z.1, 8.0, rgb(234, 244, 255, 1.0));
    let now = if h < 1.0 { 12 } else { h as usize };
    for i in 1..=12 {
        let g = pt(i as f64 / 12.0, R + 30.0);
        let c = if i == now { crate::panel::WHITE } else { rgb(214, 222, 255, 0.8) };
        p.edged(FACE, &i.to_string(), rect(g.0 as f32 - 40.0, g.1 as f32 - 25.0, 80.0, 50.0), if i == now { 26.0 } else { 18.0 }, false, c, Al::C, 0.0, c);
    }
}
/// A line of light, from nothing at the far end to its head. The head lies at 20, high + 20
unsafe fn tail(p: &Pen, w: f64, h: f64, r: f64, c: Color, end: Color) {
    let l = w.hypot(h);
    let (nx, ny) = (h / l * r, w / l * r);
    let (x, y) = (20.0, h + 20.0);
    p.polys(&[vec![[(x + w) as f32, 20.0], [(x - nx) as f32, (y - ny) as f32], [(x + nx) as f32, (y + ny) as f32]]], ((x + w) as f32, 20.0), (x as f32, y as f32), &[(0.0, c.a(0.0)), (1.0, end)]);
    round(p, x, y, r, end);
}

// ---------------------------------------------------------------- the scene
struct Star { halo: Visual, glow: Visual, core: Visual, dot: Visual, full: Visual, part: Visual, label: Visual, a: f64, done: bool, name: String, there: bool, fall: f64 }
struct Link { v: Visual, spark: Visual, m: (f64, f64) }
pub struct Galaxy { k: f64, from: f64, wide: f64, disc: Visual, warm: [Visual; 2], an: f64, dim: f64, dust: Vec<(Visual, f64, f64, f64, f64)>, meteor: Visual, pic: Visual, hands: Visual, made: String, key: String, links: Vec<Link>, stars: Vec<Star>, clouds: [Visual; 2], falls: [Visual; 2], heads: [Visual; 2], first: bool, fresh: bool }
impl Galaxy {
    pub unsafe fn new(g: &Gfx, root: &Visual, w: f32, h: f32, look: &Look, tasks: &[bool]) -> Galaxy {
        let k = h as f64 / H;
        let wide = w as f64 / k;
        let from = 800.0 - wide / 2.0;
        let u = k as f32;
        let v = |fade: bool| { let mut v = g.visual(); if fade { g.fade(&mut v) } root.add(&v); v };
        let back = v(false);
        if let Some(b) = g.bitmap(&dots((wide * 2.0 / 3.0) as u32, 600, |u, v| (nebula((from + wide * u) / 1600.0, v), 1.0))) { g.paint(&back, wide as f32, H as f32, u, |p| p.shift(-from as f32, || sky(p, &b, from, wide))) }
        let turning = v(true);
        if let Some(d) = disc(g, 1500) { turning.show(&d) }
        let light = |r: f64, c: C, a: f64| { let s = v(true); s.show(&lamp(g, r * 2.0 * k, c, a)); s.at(-19000.0, 0.0); s };
        let warm = [light(430.0, [255.0, 180.0, 140.0], 0.17), light(60.0, [255.0, 226.0, 190.0], 0.3)];
        let mut d = Dice(8383);
        let bit = g.sheet(4.0, 4.0, u, |p| round(p, 2.0, 2.0, 1.5, rgb(200, 215, 255, 1.0)));
        let dust = (0..36).map(|_| { let s = v(true); s.show(&bit); (s, d.one() * wide, d.one() * H, d.to(1.0, 0.2), d.to(TAU, 0.0)) }).collect();
        let meteor = v(false);
        g.paint(&meteor, 250.0, 107.0, u, |p| tail(p, 210.0, 67.0, 1.0, rgb(180, 205, 255, 1.0), rgb(255, 255, 255, 0.95)));
        meteor.at(-19000.0, 0.0);
        let (pic, hands) = (v(false), v(false));
        let links = STARS.windows(2).map(|l| {
            let (p, q) = (l[0], l[1]);
            let m = ((p.0 + q.0) / 2.0 + (q.1 - p.1) * 0.16, (p.1 + q.1) / 2.0 - (q.0 - p.0) * 0.1);
            let s = v(true);
            let (x, y) = (p.0.min(q.0).min(m.0) - 10.0, p.1.min(q.1).min(m.1) - 10.0);
            let (x1, y1) = (p.0.max(q.0).max(m.0) + 10.0, p.1.max(q.1).max(m.1) + 10.0);
            g.paint(&s, (x1 - x) as f32, (y1 - y) as f32, u, |n| { let mut f = Path::default(); f.go(p.0 - x, p.1 - y).bow(m.0 - x, m.1 - y, q.0 - x, q.1 - y); for (w, a) in [(7.0, 0.12), (1.6, 0.8)] { n.line(&f.l[0], w, rgb(255, 214, 184, a)) } });
            s.at(((x - from) * k) as f32, (y * k) as f32);
            s.opacity(0.0);
            Link { v: s, spark: light(14.0, [255.0, 240.0, 225.0], 0.9), m }
        }).collect();
        let ring = |a: f64, r: f64, c: Color| { let s = v(true); g.paint(&s, 50.0, 50.0, u, |p| { let l: Vec<[f32; 2]> = (0..=60).map(|i| { let (s, c) = (a * i as f64 / 60.0).sin_cos(); [(25.0 + r * c) as f32, (25.0 + r * s) as f32] }).collect(); p.line(&l, 1.3, c) }); s };
        let stars = STARS.iter().map(|_| Star {
            halo: light(82.0, [255.0, 196.0, 146.0], 0.95), glow: light(24.0, [150.0, 180.0, 255.0], 0.6), core: light(20.0, [255.0, 255.0, 245.0], 1.0),
            dot: { let s = v(false); g.paint(&s, 18.0, 18.0, u, |p| round(p, 9.0, 9.0, 7.5, crate::panel::WHITE)); s },
            full: ring(TAU, 20.0, rgb(255, 220, 190, 0.75)), part: ring(4.2, 15.0, rgb(190, 206, 255, 0.6)), label: v(false), a: 0.0, done: false, name: "\0".into(), there: false, fall: 0.0,
        }).collect();
        let clouds = [(20.0, 0.55, true), (51.0, 0.75, false)].map(|(a, b, c)| { let s = v(false); let p = cloud(a, b, c); let (w, h) = (p.w as f32, p.h as f32); if let Some(b) = g.bitmap(&p) { s.show(&g.sheet(w, h, 1.0, |p| p.image(&b, rect(0.0, 0.0, w, h), 1.0))) } s });
        let falls = [0, 1].map(|_| { let s = v(true); g.paint(&s, 370.0, 170.0, u, |p| tail(p, 330.0, 130.0, 1.6, rgb(255, 190, 150, 1.0), rgb(255, 246, 235, 1.0))); s.at(-19000.0, 0.0); s });
        let heads = [0, 1].map(|_| light(60.0, [255.0, 220.0, 190.0], 1.0));
        let mut e = Galaxy { k, from, wide, disc: turning, warm, an: 0.0, dim: if look.ring == 2 { 0.3 } else { 1.0 }, dust, meteor, pic, hands, made: "-".into(), key: String::new(), links, stars, clouds, falls, heads, first: true, fresh: true };
        e.turn(g, look, tasks);
        e.step(g, 40.0, 0.0, look);
        e
    }
    unsafe fn at(&self, v: &Visual, x: f64, y: f64) { v.at(((x - self.from) * self.k) as f32, (y * self.k) as f32) }
    /// A lamp of this size with its middle there, z as big
    unsafe fn lamp(&self, v: &Visual, r: f64, x: f64, y: f64, z: f64) { v.scale(z as f32, z as f32); self.at(v, x - r * z, y - r * z) }
}
impl Scene for Galaxy {
    /// on: the stars of the tasks, the meteors, the spiral turns, the clouds. ring: 1 the time, 2 your picture
    unsafe fn turn(&mut self, g: &Gfx, look: &Look, tasks: &[bool]) {
        let u = self.k as f32;
        let made = format!("{} {}", look.ring, look.pic);
        if self.made != made {
            self.made = made;
            match if look.ring == 2 && !look.pic.is_empty() { picture(g, std::path::Path::new(&look.pic)) } else { None } {
                Some(b) => { g.paint(&self.pic, 660.0, 660.0, u, |p| p.image(&b, rect(0.0, 0.0, 660.0, 660.0), 1.0)); self.at(&self.pic, 470.0, 75.0) }
                None => self.pic.at(-19000.0, 0.0),
            }
        }
        self.key.clear();
        if look.ring != 1 { self.hands.at(-19000.0, 0.0) }
        let names = names();
        for i in 0..self.stars.len() {
            let there = look.on[0] && i < tasks.len();
            let (name, done) = (names.get(i).cloned().unwrap_or_default(), tasks.get(i) == Some(&true));
            let s = &mut self.stars[i];
            // the same task was finished just now
            if there && done && !s.done && s.there && s.name == name && !self.first && look.on[1] && look.moves { s.fall = 0.001 }
            if self.first || !look.moves || s.name != name { s.a = done as u8 as f64 }
            let new = s.name != name || s.done != done || s.there != there;
            (s.there, s.done) = (there, done);
            s.name = name;
            if !new { continue; }
            if !there { for v in [&s.halo, &s.glow, &s.core, &s.dot, &s.full, &s.part, &s.label] { v.matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]); v.at(-19000.0, 0.0) } continue; }
            let mut t: String = s.name.chars().take(26).collect();
            if s.name.chars().count() > 26 { t.push('\u{2026}') }
            let w = g.width_in(FACE, &t, 14.0, false) + 26.0;
            let c = if done { rgb(255, 217, 184, 1.0) } else { rgb(223, 229, 255, 1.0) };
            g.paint(&s.label, w, 25.0, u, |p| { p.fill(rect(0.0, 0.0, w, 25.0), 12.5, rgb(8, 9, 28, 0.62)); p.edged(FACE, &t, rect(0.0, 0.0, w, 24.0), 14.0, false, c, Al::C, 0.0, c) });
            let s = &self.stars[i];
            self.at(&s.label, STARS[i].0 - w as f64 / 2.0, STARS[i].1 + 29.0);
        }
        if !look.on[1] { self.meteor.at(-19000.0, 0.0) }
        if !look.on[3] { for v in &self.clouds { v.matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]); v.at(-19000.0, 0.0) } }
        self.first = false;
        self.fresh = true;
    }
    unsafe fn step(&mut self, g: &Gfx, t: f64, dt: f32, look: &Look) {
        let (still, dt, k) = (!look.moves, dt as f64, self.k);
        let t = if still { 40.0 } else { t };
        if look.ring == 1 {
            let (h, m, s) = clock();
            let key = format!("{h:.0} {} {}", m as u32, s as u32 / 15);
            if self.key != key {
                self.key = key;
                g.paint(&self.hands, 790.0, 520.0, k as f32, |p| p.turned(395.0, 260.0, 0.0, || face(p, h, m)));
                self.at(&self.hands, CX - 395.0, CY - 260.0);
            }
        }
        if still && !self.fresh { return; }
        let want = if look.ring == 2 && !look.pic.is_empty() { 0.3 } else { 1.0 };
        let dim = if still { want } else { self.dim + (want - self.dim) * (dt * 3.0).min(1.0) };
        if look.on[2] && !still { self.an = (self.an + dt * (0.008 + crate::ember::load() * 0.035)) % TAU }
        if self.fresh || look.on[2] || dim != self.dim {
            self.disc.opacity(dim as f32);
            let (s, c) = self.an.sin_cos();
            let (sn, cs) = (-0.33f64).sin_cos();
            let z = BIG / 1500.0 * k;
            // turned, squeezed, turned again
            let m = [(cs * c - sn * 0.47 * s) * z, (sn * c + cs * 0.47 * s) * z, (-cs * s - sn * 0.47 * c) * z, (-sn * s + cs * 0.47 * c) * z];
            let (x, y) = ((CX - self.from) * k, CY * k);
            self.disc.matrix([m[0] as f32, m[1] as f32, m[2] as f32, m[3] as f32, (x - 750.0 * (m[0] + m[2])) as f32, (y - 750.0 * (m[1] + m[3])) as f32]);
            self.at(&self.warm[0], CX - 430.0, CY - 430.0);
            self.at(&self.warm[1], CX - 60.0, CY - 60.0);
        }
        self.dim = dim;
        self.fresh = false;
        self.warm[0].opacity(((0.88 + 0.12 * (t * 0.6).sin()) * dim) as f32);
        self.warm[1].opacity(dim as f32);
        for i in 0..self.dust.len() {
            let p = &mut self.dust[i];
            p.1 = (p.1 + dt * 7.0 * p.3) % self.wide;
            let p = &self.dust[i];
            p.0.opacity((0.25 + 0.3 * (t * 0.7 + p.4).sin()).max(0.0) as f32);
            self.at(&p.0, self.from + p.1 - 2.0, p.2 - 2.0);
        }
        if look.on[1] {
            let q = (t % 11.0) / 11.0 / 0.07;
            if q < 1.0 && !still { self.at(&self.meteor, 1300.0 - q * 560.0 - 20.0, 40.0 + q * 180.0 - 87.0) } else { self.meteor.at(-19000.0, 0.0) }
        }
        for i in 0..self.stars.len() {
            let s = &mut self.stars[i];
            if !s.there { continue; }
            let want = s.done as u8 as f64;
            s.a = if still { want } else { s.a + (want - s.a) * (dt * 4.0).min(1.0) };
            let s = &self.stars[i];
            let ((x, y), o, n) = (STARS[i], s.a, i as f64);
            let z = 1.0 + 0.12 * (t * 2.0 + n * 2.0).sin();
            s.halo.opacity(o as f32);
            self.lamp(&s.halo, 82.0, x, y, z * (0.3 + 0.7 * o));
            s.glow.opacity((1.0 - o) as f32);
            self.lamp(&s.glow, 24.0, x, y, z);
            s.core.opacity(o as f32);
            self.lamp(&s.core, 20.0, x, y, 0.2 + 0.8 * o);
            self.lamp(&s.dot, 9.0, x, y, (3.0 + 4.5 * o) / 7.5);
            s.full.opacity(o as f32);
            self.at(&s.full, x - 25.0, y - 25.0);
            s.part.opacity((1.0 - o) as f32);
            lay(&s.part, (25.0 * k, 25.0 * k), t * 0.6 + n, 1.0, 1.0, (x - self.from) * k, y * k);
        }
        for (i, l) in self.links.iter().enumerate() {
            let (a, b) = (&self.stars[i], &self.stars[i + 1]);
            let o = if a.there && b.there { a.a.min(b.a) } else { 0.0 };
            l.v.opacity(o as f32);
            l.spark.opacity(if still { 0.0 } else { o as f32 });
            let (f, p, q) = ((t * 0.25 + i as f64 * 0.3) % 1.0, STARS[i], STARS[i + 1]);
            let e = 1.0 - f;
            self.at(&l.spark, e * e * p.0 + 2.0 * e * f * l.m.0 + f * f * q.0 - 14.0, e * e * p.1 + 2.0 * e * f * l.m.1 + f * f * q.1 - 14.0);
        }
        if look.on[3] {
            for (v, x, y, w, h, (pw, ph)) in [(&self.clouds[0], -50.0 + (t * 0.05).sin() * 22.0, 560.0, 1700.0, 340.0, (900.0, 300.0)), (&self.clouds[1], -60.0 + (t * 0.05 + 0.6).sin() * 40.0, 650.0, 1720.0, 250.0, (900.0, 260.0))] {
                let z = self.wide / 1600.0;
                v.matrix([(w * z / pw * k) as f32, 0.0, 0.0, (h / ph * k) as f32, (x * z * k) as f32, (y * k) as f32]);
            }
        }
        // one falls for each task you finish
        let mut n = 0;
        for i in 0..self.stars.len() {
            if self.stars[i].fall <= 0.0 { continue; }
            self.stars[i].fall += dt / 1.5;
            let f = self.stars[i].fall;
            if f >= 1.0 { self.stars[i].fall = 0.0; continue; }
            if n > 1 { continue; }
            let e = 1.0 - (1.0 - f).powi(2);
            let row = i.min(5) as f64;
            let (x, y, o) = (1240.0 - e * 900.0, 130.0 + row * 37.0 + e * (330.0 - row * 20.0), (PI * (f * 1.05).min(1.0)).sin());
            self.falls[n].opacity(o as f32);
            self.at(&self.falls[n], x - 20.0, y - 150.0);
            self.heads[n].opacity(o as f32);
            self.at(&self.heads[n], x - 60.0, y - 60.0);
            n += 1;
        }
        for i in n..2 { self.falls[i].at(-19000.0, 0.0); self.heads[i].at(-19000.0, 0.0) }
    }
}
/// The small picture of it
pub unsafe fn card(g: &Gfx) -> Option<Com> {
    let (b, d) = (g.bitmap(&dots(720, 405, |u, v| (nebula(u, v), 1.0)))?, g.bitmap(&shine(700, 700, spiral))?);
    let (c1, c2) = (g.bitmap(&cloud(20.0, 0.55, true))?, g.bitmap(&cloud(51.0, 0.75, false))?);
    g.still(720, 405, 0.45, |p| {
        sky(p, &b, 0.0, 1600.0);
        let (s, c) = (-0.33f32).sin_cos();
        p.by([c, s, -s * 0.47, c * 0.47, CX as f32, CY as f32], || p.lights(|| p.image(&d, rect(-1080.0, -1080.0, 2160.0, 2160.0), 1.0)));
        p.image(&c1, rect(-50.0, 560.0, 1700.0, 340.0), 1.0);
        p.image(&c2, rect(-60.0, 650.0, 1720.0, 250.0), 1.0);
    })
}
