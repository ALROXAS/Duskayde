//! STAINED: a round floor of coloured glass over still water, under northern lights. The scene for stage.rs, measured on a sheet of 1600 x 900.
//! The glass: a rose, a bird of fire, two koi, or your own picture cut into pieces.
use crate::{ember::{air, lit}, gfx::*, ink::one, stage::*, store::hex};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const H: f64 = 900.0;
const CX: f64 = 820.0;
const RX: f64 = 430.0;
const SEA: f64 = 470.0;
const LEAD: Color = Color(0.047, 0.047, 0.133, 1.0);
const GOLD: Color = Color(0.80, 0.64, 0.33, 1.0);
fn clamp(v: f64) -> f64 { v.clamp(0.0, 1.0) }
pub fn c3(c: C, a: f64) -> Color { Color((c[0] / 255.0) as f32, (c[1] / 255.0) as f32, (c[2] / 255.0) as f32, a as f32) }
fn night(u: f64, v: f64) -> C {
    let g = air();
    let (n, d) = (g.fbm(u * 4.0 + 3.0, v * 4.0, 5), (u - 0.52).hypot((v - 0.34) * 0.8));
    let q = mix(mix([30.0, 46.0, 120.0], [4.0, 5.0, 22.0], clamp(d * 1.75)), [70.0, 52.0, 150.0], clamp((n - 0.45) * 2.6) * 0.5 * clamp(1.2 - d * 1.7));
    mix(q, [2.0, 3.0, 14.0], clamp(v * 1.5 - 0.75))
}
const NORTH: [(f64, f64, C, f64, f64); 3] = [(300.0, 260.0, [80.0, 230.0, 200.0], 0.0021, 3.0), (250.0, 230.0, [120.0, 120.0, 255.0], 0.0026, 17.0), (350.0, 200.0, [230.0, 110.0, 210.0], 0.0018, 31.0)];
/// 96 x 54 dots of the whole, for the colours that come out of it
pub fn tiny() -> Vec<u8> { dots(96, 54, |u, v| { let r = ((u - 0.51) * 1600.0 / RX).hypot((v * 900.0 - 560.0) / 196.0); (if r < 0.95 { [[80.0, 130.0, 250.0], [240.0, 100.0, 140.0], [255.0, 214.0, 120.0]][(r * 5.0) as usize % 3] } else if v < 0.5 { mix(night(u, v), [110.0, 120.0, 240.0], 0.45) } else { night(u, v) }, 1.0) }).d }

/// Sky, water, and the foot of the floor. z = pixels for one unit
pub unsafe fn back(g: &Gfx, z: f64, from: f64, to: f64) -> Option<Com> {
    let wide = to - from;
    let gr = air();
    let sky = g.bitmap(&dots((wide * 0.5) as u32, 450, |u, v| (night((from + wide * u) / 1600.0, v), 1.0)))?;
    let (w, h) = ((wide * z).ceil() as u32, (H * z).ceil() as u32);
    let full = rect(from as f32, 0.0, wide as f32, H as f32);
    let up = g.still(w, h, z as f32, |p| p.shift(-from as f32, || {
        p.image(&sky, full, 1.0);
        let mut d = Dice(47);
        for _ in 0..(700.0 * wide / 1600.0) as usize { let a = d.one(); crate::ink::round(p, from + d.one() * wide, d.one() * H * 0.8, a * a * a * 1.7 + 0.3, rgb(210, 224, 255, 0.15 + a * a * 0.8)) }
        p.lights(|| for (y, high, c, f, o) in NORTH {
            let mut i = (from / 3.0).floor() * 3.0;
            while i < to {
                let k = y + 150.0 * (gr.fbm(i * f + o, o, 5) - 0.5) + 60.0 * (i * 0.004 + o).sin();
                let q = high * (0.45 + gr.at(i * 0.03 + o, 3.0));
                p.gradient(rect(i as f32, (k - q) as f32, 3.0, q as f32 + 26.0), 0.0, (0.0, (k - q) as f32), (0.0, k as f32 + 26.0), &[(0.0, c3(c, 0.0)), (0.82, c3(c, 0.05 + 0.24 * gr.at(i * 0.012 + o, 9.0))), (1.0, c3(c, 0.0))]);
                i += 3.0;
            }
        });
    }))?;
    g.still(w, h, z as f32, |p| p.shift(-from as f32, || {
        p.image(&up, full, 1.0);
        let (l, e, sea) = (from as f32, wide as f32, SEA as f32);
        p.gradient(rect(l, sea, e, 430.0), 0.0, (0.0, sea), (0.0, 900.0), &[(0.0, hex(0x24377C)), (0.25, hex(0x121D54)), (1.0, hex(0x050824))]);
        p.clip(rect(l, sea, e, 430.0), || p.lights(|| p.by([1.0, 0.0, 0.0, -1.0, 0.0, sea * 2.0], || p.image(&up, full, 0.42))));
        glow(p, CX, SEA, 620.0, rgb(120, 170, 255, 1.0), 0.22);
        let mut d = Dice(4711);
        for _ in 0..(260.0 * wide / 1600.0) as usize {
            let k = d.one();
            let (y, w, a) = (SEA + 4.0 + k * k * 420.0, (20.0 + 170.0 * k) * d.to(1.0, 0.4), d.to(0.13, 0.02));
            let (x, r) = (from + d.one() * wide, 0.6 + 1.5 * k);
            p.glow(rect((x - w) as f32, (y - r) as f32, w as f32 * 2.0, r as f32 * 2.0), &[(0.0, rgb(190, 215, 255, a)), (0.9, rgb(190, 215, 255, a)), (1.0, rgb(190, 215, 255, 0.0))]);
        }
        let (px, py, rx, ry) = (CX, 560.0, RX, 196.0);
        let bowl = |k: f64| (0..=60).map(|i| { let (s, c) = (i as f64 / 60.0 * PI).sin_cos(); [(px + c * rx) as f32, (py + k + s * ry) as f32] }).collect::<Vec<_>>();
        p.polys(&[vec![[390.0, 560.0], [390.0, 900.0], [1250.0, 900.0], [1250.0, 560.0]]], (0.0, 560.0), (0.0, 900.0), &[(0.0, hex(0x2A3F9C)), (0.6, hex(0x141C56)), (1.0, hex(0x060824))]);
        for i in 1..22 {
            let (s, c) = (i as f64 / 22.0 * PI).sin_cos();
            let q = (px - c * rx) as f32;
            p.line(&[[q, (py + s * ry) as f32], [q, 900.0]], if i % 2 > 0 { 2.0 } else { 7.0 * s as f32 }, if i % 2 > 0 { rgb(150, 178, 255, 0.5 * s + 0.08) } else { rgb(20, 24, 70, 0.5 * s + 0.08) });
        }
        for (k, w) in [(26.0, 6.0), (60.0, 2.0)] { p.line(&bowl(k), w, rgb(226, 200, 130, 0.75)) }
    }))
}

// ---------------------------------------------------------------- the glass
const JEWEL: [C; 10] = [[255.0, 214.0, 120.0], [238.0, 92.0, 120.0], [92.0, 70.0, 210.0], [44.0, 150.0, 220.0], [60.0, 205.0, 170.0], [150.0, 90.0, 220.0], [250.0, 150.0, 96.0], [36.0, 84.0, 190.0], [240.0, 130.0, 190.0], [80.0, 190.0, 230.0]];
/// art: 0 rose, 1 bird, 2 koi, 3 yours. look: 0 clock, 1 games, 2 signs, for the colour of the ring
fn floor_pix(n: u32, art: u8, look: usize) -> Pix {
    let g = air();
    let mut d = Dice([49, 47, 48, 50][art as usize % 4]);
    let seeds: Vec<(f64, f64, f64)> = (0..120).map(|_| { let r = d.one().sqrt() * 0.76; let (s, c) = d.to(TAU, 0.0).sin_cos(); (r * c, r * s, d.one()) }).collect();
    let star: Vec<(f64, f64)> = (0..14).map(|i| { let (s, c) = ((i as f64 + 0.5) * TAU / 14.0).sin_cos(); (c, s) }).collect();
    let deep = [6.0, 5.0, 3.0].map(|k: f64| (PI * k / 14.0).cos() * 0.69);
    let kind = |a: f64, b: f64| { let r = a.hypot(b); if r > 0.955 { 1 } else if r > 0.92 { 2 } else if r > 0.735 { 40 + (((b.atan2(a) / TAU + 1.0417) * 24.0) as i32) % 24 } else if r > 0.7 { 3 } else { 4 } };
    let e = 2.0 / 900.0 * 1.25;
    let ring: [&[C]; 3] = [&[[34.0, 46.0, 132.0], [24.0, 32.0, 104.0]], &[[46.0, 74.0, 190.0], [86.0, 56.0, 170.0], [36.0, 110.0, 180.0]], &[[16.0, 24.0, 74.0], [12.0, 18.0, 60.0]]];
    dots(n, n, |u, v| {
        let (a, b) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
        let r = a.hypot(b);
        if r > 1.0 { return ([0.0; 3], 0.0); }
        let k = kind(a, b);
        let mut lead = k != kind(a + e, b) || k != kind(a, b + e);
        let mut q: C = match k {
            1 => [214.0, 178.0, 104.0],
            2 | 3 => if (b.atan2(a) * 48.0).sin() > 0.0 { [159.0, 139.5, 115.0] } else { [36.0, 48.0, 130.0] },
            40.. => { let l = ring[look]; l[k as usize % l.len()] }
            _ if art == 0 => {
                let (mut n, mut near) = (0, 9.0f64);
                for z in &star { let p = a * z.0 + b * z.1; for d in deep { if p > d { n += 1 } near = near.min((p - d).abs()) } }
                if near < 0.0028 { lead = true }
                mix(JEWEL[(n * 3 + (r > 0.47) as usize) % 10], [255.0, 244.0, 214.0], 0.4 * (-r * r * 30.0).exp())
            }
            _ => {
                let (mut d1, mut d2, mut h) = (9.0f64, 9.0f64, 0.5);
                for z in &seeds { let p = (a - z.0).powi(2) + (b - z.1).powi(2); if p < d1 { d2 = d1; d1 = p; h = z.2 } else if p < d2 { d2 = p } }
                if d2.sqrt() - d1.sqrt() < 0.0036 { lead = true }
                if art == 2 { ramp(&[(0.0, [120.0, 236.0, 214.0]), (0.35, [34.0, 164.0, 190.0]), (0.65, [22.0, 104.0, 170.0]), (0.8, [18.0, 60.0, 130.0])], clamp(r + (h - 0.5) * 0.32 + 0.05 * (r * 46.0).sin())) }
                else { ramp(&[(0.0, [126.0, 196.0, 255.0]), (0.3, [66.0, 116.0, 226.0]), (0.62, [52.0, 56.0, 170.0]), (0.8, [40.0, 32.0, 120.0])], clamp(r * 1.05 + (h - 0.5) * 0.3)) }
            }
        };
        let f = 0.84 + 0.32 * g.fbm(a * 16.0, b * 16.0, 2);
        q = q.map(|z| (z * f).min(255.0));
        (if lead { [12.0, 12.0, 34.0] } else { q }, clamp((1.0 - r) * 120.0))
    })
}
/// A pane between lead: from one colour to the other
unsafe fn pane(p: &Pen, f: &mut Path, c1: C, c2: C, a: (f64, f64), b: (f64, f64), w: f64) {
    let l = &mut f.l[0];
    let q = l[0];
    l.push(q);
    p.polys(&f.l, (a.0 as f32, a.1 as f32), (b.0 as f32, b.1 as f32), &[(0.0, c3(c1, 1.0)), (1.0, c3(c2, 1.0))]);
    p.bent(&f.l[0], w as f32, LEAD);
}
unsafe fn turned(p: &Pen, x: f64, y: f64, a: f64, f: impl FnOnce()) { p.turned(x as f32, y as f32, a as f32, f) }
const U: f64 = 315.0; // the round picture inside the ring, as its middle sees it: the floor is 900 wide here
#[allow(clippy::too_many_arguments)]
unsafe fn feather(p: &Pen, x: f64, y: f64, an: f64, l: f64, w: f64, cu: f64, c1: C, c2: C, rib: bool) {
    let (l, w) = (l * U, w * U);
    let k = cu * l;
    turned(p, x * U, y * U, an, || {
        let mut f = Path::default();
        f.go(0.0, 0.0).curve(l * 0.3, -w + k * 0.2, l * 0.75, -w * 1.05 + k * 0.7, l, k).curve(l * 0.82, w * 0.8 + k * 0.8, l * 0.35, w * 0.9 + k * 0.25, 0.0, 0.0);
        pane(p, &mut f, c1, c2, (0.0, 0.0), (l, k), 3.2);
        if rib { let mut f = Path::default(); f.go(l * 0.12, k * 0.03).bow(l * 0.55, k * 0.3, l * 0.93, k * 0.92); p.line(&f.l[0], 1.6, rgb(255, 250, 225, 0.5)) }
    })
}
fn egg(x: f64, y: f64, a: f64, b: f64, an: f64) -> Path {
    let (s, c) = an.sin_cos();
    let mut f = Path::default();
    for i in 0..40 { let (q, w) = (i as f64 / 40.0 * TAU).sin_cos(); let (u, v) = (x + w * a * c - q * b * s, y + w * a * s + q * b * c); if i == 0 { f.go(u, v); } else { f.to(u, v); } }
    f
}
unsafe fn rays(p: &Pen, n: usize, c: Color, odd: f64, even: f64) {
    for i in 0..n {
        let (a, b) = (i as f64 * TAU / n as f64, (i + 1) as f64 * TAU / n as f64);
        let mut f = Path::default();
        f.go(0.0, 0.0);
        for j in 0..=6 { let (s, k) = (a + (b - a) * j as f64 / 6.0).sin_cos(); f.to(U * k, U * s); }
        one(p, &f, c.a(if i % 2 > 0 { odd } else { even } as f32));
    }
}
unsafe fn bird(p: &Pen) {
    const RED: C = [206.0, 34.0, 52.0];
    const ORANGE: C = [250.0, 122.0, 40.0];
    const YELLOW: C = [255.0, 206.0, 84.0];
    const PALE: C = [255.0, 246.0, 206.0];
    const PINK: C = [176.0, 30.0, 96.0];
    rays(p, 22, rgb(255, 226, 150, 1.0), 0.16, 0.05);
    for (i, q) in [-0.62, 0.62, -0.4, 0.4, -0.19, 0.19, 0.0f64].into_iter().enumerate() {
        let (l, a, cu) = ([0.66, 0.66, 0.72, 0.72, 0.74, 0.74, 0.76][i], FRAC_PI_2 - q, -q * 0.55);
        feather(p, 0.0, 0.2, a, l, 0.062, cu, if i % 2 > 0 { ORANGE } else { RED }, YELLOW, true);
        turned(p, 0.0, 0.2 * U, a, || turned(p, l * 0.86 * U, cu * l * 0.74 * U, cu * 0.9, || {
            pane(p, &mut egg(0.0, 0.0, 0.092 * U, 0.062 * U, 0.0), YELLOW, ORANGE, (-20.0, 0.0), (30.0, 0.0), 3.2);
            pane(p, &mut egg(0.008 * U, 0.0, 0.058 * U, 0.038 * U, 0.0), [60.0, 210.0, 200.0], [30.0, 120.0, 220.0], (-14.0, 0.0), (18.0, 0.0), 2.4);
            pane(p, &mut egg(0.014 * U, 0.0, 0.017 * U, 0.017 * U, 0.0), PALE, PALE, (0.0, 0.0), (1.0, 0.0), 2.0);
        }));
    }
    for s in [-1.0f32, 1.0] { p.by([s, 0.0, 0.0, 1.0, 0.0, 0.0], || {
        for i in (0..10).rev() { let k = i as f64 / 9.0; feather(p, 0.09, -0.02 + 0.05 * k, -1.42 + 1.72 * k, 0.9 - 0.34 * k * k - 0.05 * (1.0 - k), 0.062, 0.16 - 0.1 * k, mix(PINK, RED, k), mix(ORANGE, RED, k * 0.6), true) }
        for i in (0..8).rev() { let k = i as f64 / 7.0; feather(p, 0.08, -0.01 + 0.05 * k, -1.32 + 1.62 * k, 0.59 - 0.18 * k, 0.056, 0.14, RED, YELLOW, true) }
        for i in (0..6).rev() { let k = i as f64 / 5.0; feather(p, 0.06, 0.01 + 0.05 * k, -1.2 + 1.5 * k, 0.33 - 0.07 * k, 0.05, 0.12, ORANGE, PALE, false) }
    }) }
    let u = |v: f64| v * U;
    let mut f = Path::default();
    f.go(u(-0.035), u(-0.34)).curve(u(-0.12), u(-0.2), u(-0.16), u(0.02), u(-0.09), u(0.2)).bow(0.0, u(0.36), u(0.09), u(0.2)).curve(u(0.16), u(0.02), u(0.1), u(-0.16), u(0.06), u(-0.3));
    pane(p, &mut f, YELLOW, RED, (0.0, u(-0.3)), (0.0, u(0.3)), 3.2);
    for j in 0..5 { for i in -1..=1 {
        if j & 1 > 0 && i == 1 { continue; }
        let (a, b, k) = (u((i as f64 + if j & 1 > 0 { 0.5 } else { 0.0 }) * 0.058), u(-0.1 + j as f64 * 0.062), j as f64 / 5.0);
        let mut f = Path::default();
        f.go(a - u(0.03), b).bow(a - u(0.028), b + u(0.055), a, b + u(0.066)).bow(a + u(0.028), b + u(0.055), a + u(0.03), b);
        pane(p, &mut f, mix(PALE, ORANGE, k), mix(YELLOW, RED, k), (a, b), (a, b + 20.0), 2.2);
    } }
    for (a, l) in [(-2.5, 0.2), (-2.15, 0.25), (-1.8, 0.22)] { feather(p, -0.02, -0.42, a, l, 0.03, 0.12, ORANGE, YELLOW, false) }
    let mut f = Path::default();
    f.go(u(0.075), u(-0.45)).bow(u(0.15), u(-0.47), u(0.165), u(-0.33)).bow(u(0.125), u(-0.385), u(0.065), u(-0.375));
    pane(p, &mut f, PALE, YELLOW, (10.0, 0.0), (50.0, 0.0), 3.2);
    pane(p, &mut egg(u(0.022), u(-0.42), u(0.078), u(0.07), -0.1), YELLOW, ORANGE, (0.0, u(-0.48)), (0.0, u(-0.36)), 3.2);
    crate::ink::round(p, u(0.045), u(-0.432), u(0.015), LEAD);
    crate::ink::round(p, u(0.05), u(-0.437), u(0.006), crate::panel::WHITE);
}
unsafe fn koi(p: &Pen) {
    const PALE: C = [255.0, 250.0, 238.0];
    for i in 1..6 { p.ring(0.0, 0.0, (U * (0.17 * i as f64 + 0.06)) as f32, 2.0, 1.0, rgb(220, 255, 250, 0.22)) }
    for q in 0..5 { // leaves on the water
        let a = q as f64 * TAU / 5.0 + 0.5;
        turned(p, 0.86 * U * a.cos(), 0.86 * U * a.sin(), a, || {
            let mut f = Path::default();
            f.go(0.0, 0.0);
            for j in 0..=40 { let (s, c) = (0.35 + (TAU - 0.7) * j as f64 / 40.0).sin_cos(); f.to(0.13 * U * c, 0.13 * U * s); }
            pane(p, &mut f, [90.0, 200.0, 120.0], [24.0, 120.0, 96.0], (-30.0, -30.0), (40.0, 40.0), 3.2);
            for j in 1..8 { let (s, c) = (0.35 + j as f64 * 0.7).sin_cos(); p.line(&[[0.0, 0.0], [(0.12 * U * c) as f32, (0.12 * U * s) as f32]], 1.6, LEAD.a(0.6)) }
        });
    }
    let fish = |ro: f64, ca: C, cb: C| turned(p, 0.0, 0.0, ro, || {
        let spine = |k: f64| { let a = -0.35 - k * 2.05; let r = 0.53 + 0.045 * (k * 5.0).sin(); (r * a.cos() * U, r * a.sin() * U) };
        let fat = |k: f64| U * 0.135 * (PI * clamp(k * 0.93 + 0.035).powf(0.62)).sin().max(0.0).powf(0.8);
        let side = |k: f64, o: f64| { let (a, b) = (spine(k), spine(k + 0.01)); let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = dx.hypot(dy); (a.0 - dy / l * o, a.1 + dx / l * o) };
        let way = |k: f64| { let (a, b) = (spine(k), spine(k + 0.01)); (b.1 - a.1).atan2(b.0 - a.0) };
        let fin = |at: (f64, f64), a: f64, l: f64, w: f64, cu: f64| feather(p, at.0 / U, at.1 / U, a, l, w, cu, PALE, ca, true);
        for (a, l) in [(-0.62, 0.34), (0.62, 0.34), (-0.25, 0.4), (0.25, 0.4)] { fin(spine(0.95), way(0.95) + a, l, 0.06, -a * 0.35) }
        for s in [-1.0, 1.0] {
            for (a, l) in [(0.95, 0.2), (0.65, 0.25), (0.36, 0.22)] { fin(side(0.27, s * fat(0.27) * 0.8), way(0.27) + s * a, l, 0.045, -s * 0.2) }
            fin(side(0.62, s * fat(0.62) * 0.7), way(0.62) + s * 0.6, 0.15, 0.035, -s * 0.2);
        }
        let body = |to: f64, n: usize, f: &mut Path| for (i, s) in (0..=n).map(|i| (i, 1.0)).chain((0..=n).rev().map(|i| (i, -1.0))) { let k = i as f64 / n as f64 * to; let q = side(k, s * fat(k)); if f.l.is_empty() { f.go(q.0, q.1); } else { f.to(q.0, q.1); } };
        let mut f = Path::default();
        body(1.0, 40, &mut f);
        pane(p, &mut f, PALE, PALE, (0.0, 0.0), (1.0, 1.0), 5.0);
        for i in (5..22).rev() {
            let k = i as f64 / 23.0;
            for j in 0..6 {
                let o0 = (j as f64 + if i & 1 > 0 { 0.5 } else { 0.0 }) / 6.0 * 2.0 - 1.0;
                let w = fat(k) * 0.93;
                let at = side(k, o0 * w);
                let h = air().at(k * 5.0 + ro * 3.0 + 3.0, o0 * 1.6 + 9.0);
                let (c, z) = (if h > 0.53 { ca } else if h > 0.42 { cb } else { PALE }, w / 6.0 * 1.45);
                turned(p, at.0, at.1, way(k), || {
                    let mut f = Path::default();
                    f.go(-z * 0.5, -z * 0.85).bow(z * 1.25, -z * 0.8, z * 1.35, 0.0).bow(z * 1.25, z * 0.8, -z * 0.5, z * 0.85);
                    pane(p, &mut f, mix(c, [255.0; 3], 0.25), c, (-z, 0.0), (z * 1.4, 0.0), 1.8)
                });
            }
        }
        let mut f = Path::default();
        for i in 0..=8 { let k = i as f64 / 8.0 * 0.23; let q = side(k, fat(k)); if i == 0 { f.go(q.0, q.1); } else { f.to(q.0, q.1); } }
        let (m, e) = (side(0.29, 0.0), side(0.23, -fat(0.23)));
        f.bow(m.0, m.1, e.0, e.1);
        for i in (0..=8).rev() { let k = i as f64 / 8.0 * 0.23; let q = side(k, -fat(k)); f.to(q.0, q.1); }
        pane(p, &mut f, PALE, mix(PALE, ca, 0.45), side(0.0, 0.0), side(0.25, 0.0), 3.4);
        for s in [-1.0, 1.0] {
            let q = side(0.085, s * fat(0.085) * 0.72);
            crate::ink::round(p, q.0, q.1, 0.017 * U, LEAD);
            crate::ink::round(p, q.0 - 2.0, q.1 - 2.0, 0.006 * U, crate::panel::WHITE);
            let (a, m, b) = (side(0.02, s * fat(0.02) * 0.8), side(-0.03, s * 0.03 * U), side(-0.05, s * 0.07 * U));
            let mut f = Path::default();
            f.go(a.0, a.1).bow(m.0, m.1, b.0, b.1);
            p.bent(&f.l[0], 3.0, LEAD);
        }
    });
    fish(0.2, [236.0, 60.0, 44.0], [255.0, 150.0, 70.0]);
    fish(0.2 + PI, [250.0, 176.0, 50.0], [52.0, 58.0, 110.0]);
    for (n, l, w, o, c1, c2) in [(10, 0.33, 0.075, 0.0, [196.0, 50.0, 130.0], [255.0, 150.0, 200.0]), (10, 0.25, 0.065, 0.31, [236.0, 96.0, 160.0], [255.0, 196.0, 222.0]), (8, 0.165, 0.05, 0.1, [255.0, 150.0, 190.0], [255.0, 238.0, 240.0])] { for i in 0..n { feather(p, 0.0, 0.0, i as f64 * TAU / n as f64 + o, l, w, 0.0, c1, c2, false) } }
    pane(p, &mut egg(0.0, 0.0, 0.06 * U, 0.06 * U, 0.0), [255.0, 240.0, 150.0], [250.0, 180.0, 60.0], (-10.0, -10.0), (14.0, 14.0), 3.2);
}
/// Any picture -> pieces of glass between lead. fine: 0 - 1, how small the pieces are. Plain arithmetic, nothing leaves the PC
pub fn pieces(p: &Pix, fine: f64) -> Pix {
    const Z: usize = 936;
    let f0 = Z as f64 / 630.0; // the drafts were 630 wide
    let (_, on, first) = crate::tone::window::<Z>(p, 1.4);
    // calm inside, sharp at its edges
    let calm = |o: &[[f32; 3]]| {
        let mut n = o.to_vec();
        std::thread::scope(|s| for (part, rows) in n.chunks_mut(Z * 160).enumerate() { s.spawn(move || for (k, c) in rows.iter_mut().enumerate() {
            let q = part * Z * 160 + k;
            let (i, j) = (q % Z, q / Z);
            if !(4..Z - 4).contains(&i) || !(4..Z - 4).contains(&j) { continue; }
            let (a, mut s, mut w) = (o[q], [0f32; 3], 0f32);
            for v in (j - 4..=j + 4).step_by(2) { for u in (i - 4..=i + 4).step_by(2) { let b = o[v * Z + u]; let d: f32 = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum(); let f = 1.0 / (1.0 + d * 420.0); w += f; for k in 0..3 { s[k] += f * b[k] } } }
            *c = s.map(|x| x / w);
        }); });
        n
    };
    let col = calm(&calm(&first));
    let lum = |c: &[f32; 3]| (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11) as f64;
    // where much happens the pieces are small
    let mut busy = vec![0f64; (Z + 1) * (Z + 1)];
    for j in 1..Z - 1 { let mut r = 0.0; for i in 0..Z {
        let q = j * Z + i;
        if i > 0 && i < Z - 1 { r += (lum(&col[q + 1]) - lum(&col[q - 1])).abs() + (lum(&col[q + Z]) - lum(&col[q - Z])).abs() + if on[q + 1] != on[q - 1] { 0.2 } else { 0.0 } }
        busy[(j + 1) * (Z + 1) + i + 1] = busy[j * (Z + 1) + i + 1] + r;
    } }
    for i in 0..=Z { busy[Z * (Z + 1) + i] = busy[(Z - 1) * (Z + 1) + i] }
    let much = |i: usize, j: usize| { let (a, b, c, d) = (i.saturating_sub(13), (i + 14).min(Z), j.saturating_sub(13), (j + 14).min(Z)); (busy[d * (Z + 1) + b] - busy[c * (Z + 1) + b] - busy[d * (Z + 1) + a] + busy[c * (Z + 1) + a]) / ((b - a) * (d - c)) as f64 };
    let top = (0..Z * Z).step_by(11).map(|q| much(q % Z, q / Z)).fold(1e-6, f64::max);
    struct Seed { x: f64, y: f64, r: f64, c: [f64; 3] }
    let (cell, base) = (12usize, (30.0 - 19.0 * fine) * f0);
    let gw = Z.div_ceil(cell);
    let mut grid: Vec<Vec<u32>> = vec![vec![]; gw * gw];
    let mut seeds: Vec<Seed> = vec![];
    let mut d = Dice(991);
    for _ in 0..26000 {
        let (a, b) = (d.one() * (Z - 1) as f64, d.one() * (Z - 1) as f64);
        let q = b as usize * Z + a as usize;
        if !on[q] { continue; }
        let r = base * (1.15 - 0.8 * clamp(much(a as usize, b as usize) / top * 1.9).powf(0.7));
        let (gi, gj, z) = ((a as usize / cell) as i64, (b as usize / cell) as i64, (r / cell as f64).ceil() as i64);
        let near = (-z..=z).any(|v| (-z..=z).any(|u| { let (i, j) = (gi + u, gj + v); i >= 0 && j >= 0 && i < gw as i64 && j < gw as i64 && grid[j as usize * gw + i as usize].iter().any(|s| { let s = &seeds[*s as usize]; (s.x - a).powi(2) + (s.y - b).powi(2) < r * r }) }));
        if near { continue; }
        grid[gj as usize * gw + gi as usize].push(seeds.len() as u32);
        seeds.push(Seed { x: a, y: b, r, c: col[q].map(|x| x as f64) });
    }
    if seeds.is_empty() { return Pix { w: 1, h: 1, d: vec![0; 4] }; }
    let mut who = vec![-1i32; Z * Z];
    let mut dist = vec![1e9f32; Z * Z];
    for _ in 0..5 {
        dist.fill(1e9);
        who.fill(-1);
        for (k, s) in seeds.iter().enumerate() {
            let w = (s.r * 2.4).ceil();
            let (a0, a1, b0, b1) = ((s.x - w).max(0.0) as usize, ((s.x + w) as usize).min(Z - 1), (s.y - w).max(0.0) as usize, ((s.y + w) as usize).min(Z - 1));
            let (f, x, y, c) = (1.0 / (s.r * s.r) as f32, s.x as f32, s.y as f32, s.c.map(|v| v as f32));
            for j in b0..=b1 { for i in a0..=a1 {
                let q = j * Z + i;
                if !on[q] { continue; }
                let p = &col[q];
                let o = ((i as f32 - x).powi(2) + (j as f32 - y).powi(2)) * f + ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2)) * 58.0;
                if o < dist[q] { dist[q] = o; who[q] = k as i32 }
            } }
        }
        let mut sum = vec![[0f64; 6]; seeds.len()];
        for (q, k) in who.iter().enumerate().filter(|x| *x.1 >= 0) { let o = &mut sum[*k as usize]; o[0] += 1.0; o[1] += (q % Z) as f64; o[2] += (q / Z) as f64; for z in 0..3 { o[3 + z] += col[q][z] as f64 } }
        for (s, o) in seeds.iter_mut().zip(&sum).filter(|x| x.1[0] > 0.0) { (s.x, s.y) = (o[1] / o[0], o[2] / o[0]); s.c = std::array::from_fn(|z| o[3 + z] / o[0]) }
    }
    for _ in 0..3 { // edges without crumbs: each dot goes with most of those around it
        let o = who.clone();
        for j in 3..Z - 3 { for i in 3..Z - 3 {
            let q = j * Z + i;
            if !on[q] || [q - 3, q + 3, q - 3 * Z, q + 3 * Z].iter().all(|n| o[*n] == o[q]) { continue; }
            let (mut l, mut n) = ([(-1i32, 0u8); 25], 0);
            for v in -1..=1i64 { for u in -1..=1i64 { let k = o[(q as i64 + v * 3 * Z as i64 + u * 3) as usize]; if k < 0 { continue; } match l[..n].iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += 1, None => { l[n] = (k, 1); n += 1 } } } }
            if let Some(b) = l[..n].iter().max_by_key(|x| (x.1, x.0 == o[q])) { who[q] = b.0 }
        } }
    }
    let style = |c: [f64; 3], j: f64, steps: bool| {
        let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
        let lv = if steps { l * 0.6 + (l * 7.0).round() / 7.0 * 0.4 } else { l };
        let f = (lv + 0.02) / (l + 0.02) * j;
        let sh = (1.0 - clamp(lv * 2.1)).powf(1.3);
        let b = [0.09, 0.07, 0.24];
        std::array::from_fn::<f64, 3, _>(|k| clamp((l + (c[k] - l) * 1.16) * f * (1.0 - sh * 0.2) + b[k] * sh) * 255.0)
    };
    let g = air();
    let hand: Vec<f64> = (0..seeds.len()).map(|k| 0.9 + 0.2 * g.at(k as f64 * 7.3, 3.1)).collect();
    let flat: Vec<[f64; 3]> = seeds.iter().zip(&hand).map(|(s, j)| style(s.c, *j, true)).collect();
    let (who, on, col, first) = (&who, &on, &col, &first);
    raw(Z as u32, Z as u32, |i, j| {
        let (i, j) = (i as i64, j as i64);
        let q = (j * Z as i64 + i) as usize;
        let k = who[q];
        if k < 0 || !on[q] { return [0; 4]; }
        let mut e = 0f64;
        for (u, v) in [(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (2, 0), (0, 2), (-2, 0), (0, -2), (3, 0), (0, 3), (-3, 0), (0, -3)] {
            let (x, y) = (i + u, j + v);
            if x < 0 || y < 0 || x >= Z as i64 || y >= Z as i64 { continue; }
            let z = who[(y * Z as i64 + x) as usize];
            if z == k { continue; }
            let away = (u as i64).abs() + (v as i64).abs();
            let f = if z < 0 { 200.0 } else { (0..3).map(|n| (flat[k as usize][n] - flat[z as usize][n]).abs()).sum::<f64>() };
            e = e.max(if z < 0 { 1.0 } else if away > 2 { if f > 150.0 { 0.55 } else { 0.0 } } else if away > 1 { (0.2 + f / 400.0).min(0.7) } else { (0.34 + f / 300.0).min(0.8) });
        }
        let (x, y) = (i as f64 / f0, j as f64 / f0);
        let (tx, hl) = (0.92 + 0.2 * g.at(x * 0.05, y * 0.05), 0.05 * g.at(x * 0.012 + 4.0, y * 0.012));
        let own = style(std::array::from_fn(|z| col[q][z] as f64 * 0.45 + first[q][z] as f64 * 0.55), hand[k as usize], false);
        let c: [f64; 3] = std::array::from_fn(|z| ((flat[k as usize][z] * 0.3 + own[z] * 0.7) * tx + 255.0 * hl) * (1.0 - e) + [12.0, 12.0, 34.0][z] * e);
        let b = |z: usize| c[z].clamp(0.0, 255.0) as u8;
        [b(2), b(1), b(0), 255]
    })
}
/// The two lights that show the time; the pen stands in the middle, the floor is 900 wide
pub unsafe fn hands(p: &Pen, h: f64, m: f64) {
    let arc = |r: f64, a: f64, b: f64, w: f32, c: Color| { let l: Vec<[f32; 2]> = (0..=90).map(|i| { let (s, k) = ((a + (b - a) * i as f64 / 90.0) * TAU - FRAC_PI_2).sin_cos(); [(r * 450.0 * k) as f32, (r * 450.0 * s) as f32] }).collect(); p.bent(&l, w, c) };
    for (w, c) in [(26.0, rgb(90, 190, 255, 0.16)), (13.0, rgb(120, 210, 255, 0.35)), (5.0, rgb(225, 248, 255, 0.95))] { arc(0.905, 0.0, (m / 60.0).max(0.002), w, c) }
    for (w, c) in [(20.0, rgb(255, 190, 90, 0.2)), (5.0, rgb(255, 236, 190, 0.95))] { arc(0.752, h / 12.0 - 0.032, h / 12.0, w, c) }
    let q = |a: f64, r: f64| { let (s, c) = (a * TAU - FRAC_PI_2).sin_cos(); (r * 450.0 * c, r * 450.0 * s) };
    let (a, b) = (q(m / 60.0, 0.905), q(h / 12.0, 0.752));
    crate::ink::round(p, a.0, a.1, 7.0, crate::panel::WHITE);
    glow(p, b.0, b.1, 32.0, rgb(255, 210, 130, 1.0), 1.0);
}
const SIGNS: usize = 36;
/// The whole floor as it lies there, n pixels wide, seen from above. icons: the games around it
pub unsafe fn floor(g: &Gfx, n: u32, look: &Look) -> Option<Com> {
    let own = if look.pick == 3 { pixels(std::path::Path::new(&look.pic), 1000, 1000).and_then(|p| g.plain(&pieces(&p, [0.6, 0.15, 1.0][(look.more / 2).min(2) as usize]))) } else { None };
    floor_of(g, n, look, own)
}
/// The same with your picture made already
pub unsafe fn floor_of(g: &Gfx, n: u32, look: &Look, own: Option<Com>) -> Option<Com> {
    let ring = match look.ring { 3 => 1, 4 => 2, _ => 0 };
    let base = g.bitmap(&floor_pix(n.min(1400), look.pick, ring))?;
    let icons: Vec<(Com, f32, f32)> = if ring == 1 { icons().iter().take(12).filter_map(|f| g.load_sized(f)).collect() } else { vec![] };
    g.still(n, n, n as f32 / 900.0, |p| {
        p.image(&base, rect(0.0, 0.0, 900.0, 900.0), 1.0);
        turned(p, 450.0, 450.0, 0.0, || {
            let at = |k: f64, r: f64| { let (s, c) = (k * TAU - FRAC_PI_2).sin_cos(); (r * 450.0 * c, r * 450.0 * s, k * TAU - FRAC_PI_2) };
            let round = egg(0.0, 0.0, U - 3.0, U - 3.0, 0.0);
            p.inside(&round.l, || match look.pick {
                1 => bird(p),
                2 => koi(p),
                3 => { rays(p, 28, rgb(255, 220, 150, 1.0), 0.22, 0.03); if let Some(b) = &own { p.image(b, rect(-U as f32, -U as f32, U as f32 * 2.0, U as f32 * 2.0), 1.0) } }
                _ => {}
            });
            let line = |r: f64, c: Color| p.ring(0.0, 0.0, (r * 450.0) as f32, 2.0, 1.0, c);
            match ring {
                0 => {
                    line(0.905, rgb(255, 226, 150, 0.8));
                    line(0.752, rgb(255, 226, 150, 0.8));
                    for i in (0..60).filter(|i| i % 5 != 0) { let q = at(i as f64 / 60.0, 0.888); turned(p, q.0, q.1, q.2, || p.fill(rect(-7.0, -1.0, 12.0, 2.0), 0.0, rgb(255, 232, 170, 0.75))) }
                    for i in 0..12 { let q = at(i as f64 / 12.0, 0.828); p.by([1.0, 0.0, 0.0, 1.3, q.0 as f32, q.1 as f32], || p.edged("Palatino Linotype", &(if i == 0 { 12 } else { i }).to_string(), rect(-50.0, -34.0, 100.0, 68.0), 50.0, true, GOLD, Al::C, 4.2, LEAD)) }
                }
                1 => for i in 0..12 {
                    let q = at(i as f64 / 12.0, 0.828);
                    let r = 38.0f32;
                    turned(p, q.0, q.1, 0.0, || {
                        for (k, c) in [(4.5, LEAD), (2.5, GOLD), (-2.5, rgb(24, 34, 104, 1.0))] { p.fill(rect(-r - k, -r - k, (r + k) * 2.0, (r + k) * 2.0), r + k, c) }
                        // the picture and the shade at its rim end with the circle: a glow goes on into the corners of its square
                        p.inside(&egg(0.0, 0.0, 35.5, 35.5, 0.0).l, || {
                            if !icons.is_empty() { let (b, w, h) = &icons[i % icons.len()]; let n = w.min(*h); p.image_part(b, rect(-r, -r, r * 2.0, r * 2.0), rect((w - n) / 2.0, (h - n) * 0.3, n, n), 1.0) }
                            p.glow(rect(-r + 2.5, -r + 2.5, (r - 2.5) * 2.0, (r - 2.5) * 2.0), &[(0.0, rgb(255, 255, 255, 0.0)), (0.6, rgb(255, 255, 255, 0.0)), (1.0, rgb(8, 8, 40, 0.45))]);
                        });
                    });
                    let q = at((i as f64 + 0.5) / 12.0, 0.828);
                    turned(p, q.0, q.1, q.2 + FRAC_PI_2, || for (b, r) in [(-13.0f32, 3.5f32), (0.0, 6.0), (13.0, 3.5)] { p.fill(rect(-r - 1.5, b - r - 1.5, r * 2.0 + 3.0, r * 2.0 + 3.0), r + 1.5, LEAD); p.fill(rect(-r, b - r, r * 2.0, r * 2.0), r, GOLD) });
                },
                _ => { line(0.9, rgb(150, 220, 255, 0.6)); line(0.756, rgb(150, 220, 255, 0.6)) }
            }
        });
    })
}
/// One of the signs in the ring, made up: no letters of anyone
unsafe fn sign(p: &Pen, i: usize) {
    let mut d = Dice(303 + i as u64 * 7919);
    for _ in 0..4 { d.one(); }
    let arc = |x: f64, y: f64, r: f64, a: f64, b: f64| { let mut f = Path::default(); for i in 0..=20 { let (s, c) = (a + (b - a) * i as f64 / 20.0).sin_cos(); if i == 0 { f.go(x + r * c, y + r * s); } else { f.to(x + r * c, y + r * s); } } f };
    let mut f = Path::default();
    let a = match (d.one() * 7.0) as usize {
        0 => arc(0.0, -6.0, 11.0, 0.5, 4.4),
        1 => arc(0.0, 6.0, 11.0, 3.7, 7.4),
        2 => { f.go(-9.0, -16.0).bow(10.0, -6.0, -4.0, 4.0).bow(-12.0, 12.0, 8.0, 17.0); f }
        3 => { f.go(9.0, -16.0).to(-6.0, 0.0).to(9.0, 16.0); f }
        4 => { f.go(-9.0, 15.0).bow(-9.0, -16.0, 0.0, -16.0).bow(9.0, -16.0, 9.0, 2.0); f }
        5 => { f.go(-8.0, -15.0).to(-8.0, 10.0).bow(-7.0, 17.0, 4.0, 14.0); f }
        _ => arc(0.0, 0.0, 14.0, -0.6, 3.6),
    };
    let b = match (d.one() * 5.0) as usize { 0 => arc(0.0, 0.0, 2.6, 0.0, TAU), 1 => arc(9.0, -13.0, 2.6, 0.0, TAU), 2 => arc(-9.0, 13.0, 2.6, 0.0, TAU), 3 => arc(4.0, 4.0, 5.0, 0.0, TAU), _ => { let mut f = Path::default(); f.go(2.0, -8.0).bow(12.0, -2.0, 6.0, 8.0); f } };
    p.turned(24.0, 26.0, 0.0, || for (w, c) in [(11.0, rgb(80, 180, 255, 0.22)), (4.0, rgb(225, 243, 255, 0.95))] { for f in [&a, &b] { p.bent(&f.l[0], w, c) } });
}

// ---------------------------------------------------------------- the scene
struct Bit { v: Visual, n: usize, a: f64, r: f64, y: f64, p: f64, s: f64 }
struct Mote { v: Visual, x: f64, y: f64, s: f64, p: f64 }
pub struct Glass { k: f64, from: f64, n: f64, made: String, floor: Visual, dark: bool, wedges: Vec<Visual>, lit: [f64; 4], want: [Option<bool>; 4], hands: Visual, key: String, tip: Visual, now: Visual, second: Visual, signs: Vec<Visual>, spot: Visual, halo: Visual, cone: Visual, gem: Visual, gem_s: Option<Com>, bits: Vec<Bit>, beams: Vec<Visual>, motes: Vec<Mote>, beat: u32, first: bool, fresh: bool, marks: crate::marks::Marks }
const FACETS: usize = 9;
const GW: f64 = 160.0;
const GH: f64 = 236.0;
impl Glass {
    pub unsafe fn new(g: &Gfx, root: &Visual, w: f32, h: f32, look: &Look, tasks: &[bool]) -> Glass {
        let k = h as f64 / H;
        let wide = w as f64 / k;
        let from = 800.0 - wide / 2.0;
        let u = k as f32;
        let v = |fade: bool| { let mut v = g.visual(); if fade { g.fade(&mut v) } root.add(&v); v };
        let sky = v(false);
        if let Some(b) = back(g, k, from, from + wide) { sky.show(&g.sheet(w, h, 1.0, |p| p.image(&b, rect(0.0, 0.0, w, h), 1.0))) }
        let floor = v(false);
        let wedges = (0..4).map(|_| v(true)).collect();
        let hands = v(false);
        let lamp1 = |r: f64, c: C, a: f64| { let s = v(true); s.show(&lamp(g, r * 2.0 * k, c, a)); Self::away(&s); s };
        let signs = (0..SIGNS).map(|i| { let s = v(true); s.show(&g.sheet(48.0, 52.0, u, |p| sign(p, i))); Self::away(&s); s }).collect();
        let (now, tip) = (lamp1(80.0, [255.0, 190.0, 90.0], 0.95), lamp1(40.0, [170.0, 225.0, 255.0], 1.0));
        let spot = lamp1(74.0, [255.0, 220.0, 150.0], 0.8);
        let second = v(false);
        g.paint(&second, 10.0, 10.0, u, |p| p.fill(rect(1.0, 1.0, 8.0, 8.0), 4.0, rgb(255, 217, 138, 1.0)));
        let halo = lamp1(310.0, [150.0, 190.0, 255.0], 0.75);
        let cone = v(true);
        if let Some(b) = g.bitmap(&shine(250, 160, |u, v| { let half = 10.0 + 240.0 * v; let x = (u - 0.5).abs() * 500.0; let e = clamp((half - x) / 6.0); let a = e * (0.42 * (1.0 - v) + 0.02 * v); [160.0 * a, 190.0 * a, 255.0 * a] })) { cone.show(&g.sheet(500.0 * u, 320.0 * u, 1.0, |p| p.image(&b, rect(0.0, 0.0, 500.0 * u, 320.0 * u), 1.0))) }
        let gem = v(false);
        let mut d = Dice(4747);
        let bits = (0..16).map(|i| {
            let (a, r, y, z, p) = (i as f64 * TAU / 16.0 + d.to(0.2, 0.0), d.to(330.0, 210.0), d.to(90.0, -120.0), d.to(26.0, 10.0), d.to(TAU, 0.0));
            let n = 3 + (d.one() * 2.0) as usize;
            let q = [d.to(1.35, 0.8), d.to(0.6, 0.3), d.to(1.1, 0.6), d.to(0.5, 0.3)];
            let s = v(true);
            s.show(&g.sheet(78.0, 78.0, u, |p| {
                let mut l: Vec<[f32; 2]> = (0..n).map(|j| { let (s, c) = (j as f64 * TAU / n as f64).sin_cos(); [(39.0 + z * q[j] * c) as f32, (39.0 + z * q[j] * s) as f32] }).collect();
                l.push(l[0]);
                let c = c3(JEWEL[i % 7], 0.8);
                p.polys(&[l.clone()], (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
                p.bent(&l, 1.2, rgb(255, 255, 255, 0.75));
            }));
            Bit { v: s, n: i, a, r, y, p, s: 1.0 }
        }).collect();
        let beams = (0..12).map(|i| {
            let c = [[255.0, 170.0, 140.0], [140.0, 230.0, 205.0], [150.0, 195.0, 255.0], [225.0, 165.0, 255.0]][i / 3];
            let s = v(false);
            if let Some(b) = g.bitmap(&shine(80, 120, |u, v| {
                let a = 0.2 * if v > 0.88 { (1.0 - v) / 0.12 } else { v / 0.88 };
                let x = (u - 0.5).abs() * 80.0;
                let n: f64 = [34.0, 20.0, 9.0].iter().map(|w| clamp(w * (0.7 + 0.3 * (1.0 - v)) - x + 0.5)).sum();
                c.map(|c| c * a * n)
            })) { s.show(&g.sheet(80.0 * u, 120.0 * u, 1.0, |p| p.image(&b, rect(0.0, 0.0, 80.0 * u, 120.0 * u), 1.0))) }
            Self::away(&s);
            s
        }).collect();
        let light = [lamp(g, 32.0 * k, [150.0, 185.0, 255.0], 0.55), g.sheet(5.0, 5.0, u, |p| p.fill(rect(0.5, 0.5, 4.0, 4.0), 2.0, rgb(200, 220, 255, 0.85)))];
        let motes = (0..80).map(|i| { let s = v(true); s.show(&light[(i % 3 > 0) as usize]); Mote { v: s, x: d.to(1300.0, 340.0), y: d.one() * H, s: d.to(1.2, 0.3), p: d.to(TAU, 0.0) } }).collect();
        let marks = crate::marks::Marks::new(g, root, k, from, 3);
        let mut e = Glass { k, from, n: (RX * 2.0 * k).ceil(), made: String::new(), floor, dark: false, wedges, lit: [0.0; 4], want: [None; 4], hands, key: String::new(), tip, now, second, signs, spot, halo, cone, gem, gem_s: None, bits, beams, motes, beat: 0, first: true, fresh: true, marks };
        e.turn(g, look, tasks);
        e.step(g, 40.0, 0.0, look);
        e
    }
    fn at(&self, v: &Visual, x: f64, y: f64) { unsafe { v.at(((x - self.from) * self.k) as f32, (y * self.k) as f32) } }
    fn away(v: &Visual) { unsafe { v.matrix([1.0, 0.0, 0.0, 1.0, -19000.0, 0.0]) } }
    /// Where the floor lies: your picture is seen more from above
    fn lies(look: &Look) -> (f64, f64) { if look.pick == 3 && !look.pic.is_empty() { (568.0, 0.6) } else { (560.0, 196.0 / 430.0) } }
    unsafe fn put(&self, v: &Visual, side: f64, ro: f64, look: &Look) { let (y, q) = Self::lies(look); lay(v, (side / 2.0, side / 2.0), ro, 1.0, q, (CX - self.from) * self.k, y * self.k) }
    /// A place on the ring, 0 - 1 around, r from the middle
    fn on(&self, a: f64, r: f64, ro: f64, look: &Look) -> (f64, f64) { let (y, q) = Self::lies(look); let (s, c) = (a * TAU - FRAC_PI_2 + ro).sin_cos(); (CX + r * RX * c, y + r * RX * s * q) }
    /// A lamp with its middle there, as flat as the floor
    unsafe fn lamp(&self, v: &Visual, r: f64, at: (f64, f64), z: f64, look: &Look) { let m = r * self.k; lay(v, (m, m), 0.0, z, z * Self::lies(look).1 * 1.25, (at.0 - self.from) * self.k, at.1 * self.k) }
}
impl Scene for Glass {
    /// on: the crystal, the flying pieces, the pillars of light. ring: 1 the time, 3 games, 4 signs. pick: which picture. more: 1 = light for each task, 2 and 4: bigger and smaller pieces
    unsafe fn turn(&mut self, g: &Gfx, look: &Look, tasks: &[bool]) {
        let made = format!("{} {} {} {} {:?}", look.ring, look.pick, look.more, look.pic, if look.ring == 3 { icons() } else { vec![] });
        self.marks.turn(g, look.on[5], look.moves, tasks);
        let parts = look.more & 1 == 1;
        self.want = if parts { lit(tasks) } else { [Some(true); 4] };
        if self.made != made {
            self.made = made;
            self.dark = parts;
            let n = self.n as f32;
            let full = rect(0.0, 0.0, n, n);
            if let Some(b) = floor(g, self.n as u32, look) {
                let up = if look.pick == 3 { 0.10 } else { 0.26 };
                self.floor.show(&g.sheet(n, n, 1.0, |p| {
                    // your picture lies on a golden plate
                    p.image(&b, full, 1.0);
                    if parts { p.fill(full, n / 2.0, rgb(6, 8, 34, 0.5)) } else { p.lights(|| p.image(&b, full, up)) }
                }));
                for (i, w) in self.wedges.iter().enumerate() {
                    if !parts { w.show(&g.sheet(1.0, 1.0, 1.0, |_| {})); continue; }
                    let mut l = vec![[n / 2.0, n / 2.0]];
                    l.extend((0..=24).map(|j| { let (s, c) = ((i as f64 + j as f64 / 24.0) * FRAC_PI_2).sin_cos(); [n / 2.0 * (1.0 + 1.02 * c as f32), n / 2.0 * (1.0 + 1.02 * s as f32)] }));
                    w.show(&g.sheet(n, n, 1.0, |p| p.inside(&[l], || { p.image(&b, full, 1.0); p.lights(|| p.image(&b, full, up + 0.04)) })));
                }
            }
        }
        self.key.clear();
        if look.ring != 1 { for v in [&self.hands, &self.tip, &self.now, &self.second] { Self::away(v) } }
        if look.ring != 3 { Self::away(&self.spot) }
        if look.ring != 4 { for v in &self.signs { Self::away(v) } }
        if !look.on[0] { for v in [&self.gem, &self.halo, &self.cone] { Self::away(v) } self.gem_s = None }
        if !look.on[1] { for b in &self.bits { Self::away(&b.v) } }
        if !look.on[2] { for b in &self.beams { Self::away(b) } }
        if self.first || !look.moves { self.first = false; for i in 0..4 { self.lit[i] = if self.want[i] == Some(true) { 1.0 } else { 0.0 } } }
        self.fresh = true;
    }
    unsafe fn step(&mut self, g: &Gfx, t: f64, dt: f32, look: &Look) {
        let still = !look.moves;
        let t = if still { 40.0 } else { t };
        self.marks.step(t, dt as f64, still);
        let own = look.pick == 3 && !look.pic.is_empty();
        let ro = if own { 0.025 } else { 0.05 } * (0.25 * t).sin();
        let k = self.k;
        if look.ring == 1 {
            let (h, m, s) = clock();
            let key = format!("{h:.0} {} {}", m as u32, s as u32 / 15);
            if self.key != key {
                self.key = key;
                let z = RX / 450.0;
                g.paint(&self.hands, self.n as f32, self.n as f32, 1.0, |p| p.within((self.n as f32 / 2.0, self.n as f32 / 2.0), (z * k) as f32, || hands(p, h, m)));
            }
            self.put(&self.hands, self.n, ro, look);
            self.lamp(&self.tip, 40.0, self.on(m / 60.0, 0.905, ro, look), 1.0, look);
            self.lamp(&self.now, 80.0, self.on(h.floor() / 12.0, 0.828, ro, look), 1.0 + 0.07 * (t * 2.0).sin(), look);
            if still { Self::away(&self.second) } else { let q = self.on(s / 60.0, 0.905, ro, look); lay(&self.second, (5.0 * k, 5.0 * k), 0.0, 1.0, 0.7, (q.0 - self.from) * k, q.1 * k) }
        }
        if still && !self.fresh { return; }
        self.fresh = false;
        let dt = dt as f64;
        self.beat += 1;
        self.put(&self.floor, self.n, ro, look);
        for i in 0..4 {
            let w = self.want[i] == Some(true);
            if !still { self.lit[i] = clamp(self.lit[i] + if w { dt * 1.4 } else { -dt * 2.0 }) }
            if self.dark { self.wedges[i].opacity(self.lit[i] as f32 * (0.94 + 0.06 * (t * 1.6 + i as f64).sin()) as f32); self.put(&self.wedges[i], self.n, ro, look) }
        }
        let e0 = self.lit.iter().sum::<f64>() / 4.0;
        if look.ring == 3 {
            let q = (t * 0.12).fract() * 12.0;
            self.spot.opacity((q.fract() * PI).sin() as f32);
            self.lamp(&self.spot, 74.0, self.on(q.floor() / 12.0, 0.828, ro, look), 1.0, look);
        }
        if look.ring == 4 { for (i, v) in self.signs.iter().enumerate() {
            let a = i as f64 / SIGNS as f64 * TAU + t * 0.04;
            v.opacity((0.3 + 0.7 * (0.5 + 0.5 * (a * 2.0 - t * 1.1).cos()).powi(3)) as f32);
            // each stands on the floor, its foot to the middle
            let (y, q) = Self::lies(look);
            let (s, c) = (a + ro).sin_cos();
            let (ts, tc) = (a + ro + FRAC_PI_2).sin_cos();
            let (r, z, mx, my) = (0.828 * RX, RX / 450.0 * 1.15, 24.0 * k, 26.0 * k);
            let (x, y) = ((CX + r * c - self.from) * k, (y + r * s * q) * k);
            v.matrix([(tc * z) as f32, (ts * z * q) as f32, (-ts * z) as f32, (tc * z * q) as f32, (x - (tc * mx - ts * my) * z) as f32, (y - (ts * mx + tc * my) * z * q) as f32]);
        } }
        if look.on[0] {
            let (cy, _) = Self::lies(look);
            let qy = if own { 180.0 } else { 242.0 } + 7.0 * (t * 0.9).sin();
            self.halo.opacity((0.4 + 0.6 * e0) as f32);
            let z = (190.0 + 120.0 * e0) / 310.0;
            lay(&self.halo, (310.0 * k, 310.0 * k), 0.0, z, z, (CX - self.from) * k, qy * k);
            self.cone.opacity((0.25 + 0.75 * e0) as f32);
            let top = qy + 77.0;
            self.cone.matrix([1.0, 0.0, 0.0, ((cy - top) / 320.0) as f32, ((CX - 250.0 - self.from) * k) as f32, (top * k) as f32]);
            if self.gem_s.is_none() || self.beat % 2 == 0 { // eighteen small panes: drawn anew, they turn
                let s = self.gem_s.take().unwrap_or_else(|| g.sheet(GW as f32, GH as f32, k as f32, |_| {}));
                let rt = t * 0.35;
                g.again(&s, k as f32, |p| {
                    let v: Vec<(f64, f64, f64, f64)> = (0..FACETS).map(|i| { let a = i as f64 * TAU / FACETS as f64; let (s, c) = (a + rt).sin_cos(); (80.0 + c * 74.0, 98.0 + s * 15.0, s, a) }).collect();
                    for back in [true, false] { for i in 0..FACETS {
                        let (a, b) = (v[i], v[(i + 1) % FACETS]);
                        if ((a.2 + b.2) < 0.0) != back { continue; }
                        let li = 0.5 + 0.5 * (a.3 + rt + 0.35 - PI * 0.75).cos();
                        let c = mix([[48.0, 96.0, 235.0], [120.0, 70.0, 230.0], [40.0, 170.0, 225.0]][i % 3], [[205.0, 240.0, 255.0], [255.0, 205.0, 245.0], [215.0, 255.0, 240.0]][i % 3], li);
                        for (dy, q) in [(-92.0, 1.12), (128.0, 0.78)] {
                            let l = vec![[a.0 as f32, a.1 as f32], [b.0 as f32, b.1 as f32], [80.0, (98.0 + dy) as f32], [a.0 as f32, a.1 as f32]];
                            let c = c3(c.map(|x| (x * q).min(255.0)), if back { 0.4 } else { 0.68 + 0.2 * e0 });
                            p.polys(&[l.clone()], (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
                            p.bent(&l, 1.0, rgb(255, 255, 255, 0.5));
                        }
                    } }
                });
                self.gem.show(&s);
                self.gem_s = Some(s);
            }
            self.gem.matrix([1.0, 0.0, 0.0, 1.0, ((CX - 80.0 - self.from) * k) as f32, ((qy - 98.0) * k) as f32]);
        }
        if look.on[1] { for b in &self.bits {
            let a = b.a + t * 0.13 + b.n as f64 * 0.0;
            let (s, c) = a.sin_cos();
            b.v.opacity((0.55 + 0.2 * s + 0.2 * e0).clamp(0.0, 1.0) as f32);
            let z = b.s * (1.0 + 0.25 * s);
            lay(&b.v, (39.0 * k, 39.0 * k), t * 0.35 + b.p, z, z, (CX + c * b.r * 1.15 - self.from) * k, (330.0 + b.y + s * b.r * 0.3 + 6.0 * (t + b.p).sin()) * k);
        } }
        if look.on[2] { for (n, v) in self.beams.iter().enumerate() {
            let (i, j) = (n / 3, n % 3);
            let q = self.lit[i];
            if q <= 0.01 { Self::away(v); continue; }
            let (cy, sq) = Self::lies(look);
            let (s, c) = (ro + (i as f64 + (j as f64 + 0.5) / 3.0) * FRAC_PI_2).sin_cos();
            let (x, y, h) = (CX + RX * 0.8 * c, cy + RX * 0.8 * sq * s, (170.0 + 50.0 * (t + j as f64 * 2.0 + i as f64).sin()) * q);
            v.matrix([1.0, 0.0, 0.0, (h / 120.0) as f32, ((x - 40.0 - self.from) * k) as f32, ((y - h) * k) as f32]);
        } }
        let up = 16.0 + 50.0 * crate::ember::load();
        for i in 0..self.motes.len() {
            let m = &mut self.motes[i];
            m.y -= up * m.s * dt;
            if m.y < -20.0 { m.y = H + 10.0 }
            let m = &self.motes[i];
            m.v.opacity((0.4 + 0.6 * (t * 2.0 + m.p).sin()).max(0.0) as f32);
            let r = if i % 3 > 0 { 2.5 } else { 16.0 };
            self.at(&m.v, m.x + (t * 0.6 + m.p).sin() * 12.0 - r, m.y - r);
        }
    }
}
/// The small picture of it
pub unsafe fn card(g: &Gfx) -> Option<Com> {
    let (b, f) = (back(g, 0.45, 0.0, 1600.0)?, floor(g, 387, &Look { ring: 1, ..Look::default() })?);
    g.still(720, 405, 0.45, |p| {
        p.image(&b, rect(0.0, 0.0, 1600.0, 900.0), 1.0);
        p.by([1.0, 0.0, 0.0, 196.0 / 430.0, CX as f32, 560.0], || { let r = rect(-430.0, -430.0, 860.0, 860.0); p.image(&f, r, 1.0); p.lights(|| p.image(&f, r, 0.26)) });
        glow(p, CX, 250.0, 260.0, rgb(150, 190, 255, 1.0), 0.6);
        for (i, x) in [-74.0f32, -30.0, 24.0, 74.0].windows(2).enumerate() { for (y, q) in [(158.0, 1.0), (378.0, 0.7)] {
            let c = c3([[150.0, 190.0, 255.0], [225.0, 200.0, 255.0], [130.0, 220.0, 250.0]][i].map(|v| v * q), 0.95);
            p.polys(&[vec![[820.0 + x[0], 250.0], [820.0 + x[1], 250.0], [820.0, y]]], (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
        } }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_picture_becomes_glass() {
        for (w, h) in [(300u32, 400u32), (64, 9), (1, 1)] {
            let p = Pix { w, h, d: (0..w * h).flat_map(|i| [(i * 7) as u8, (i / 9) as u8, (i % 200) as u8, 255]).collect() };
            assert!(pieces(&p, 0.6).d.iter().any(|x| *x > 0));
        }
        assert!(pieces(&Pix { w: 20, h: 20, d: vec![0; 1600] }, 0.6).w > 0);
        assert!(floor_pix(120, 0, 0).d[(60 * 120 + 60) * 4 + 3] == 255);
    }
}
