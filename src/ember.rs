//! EMBER: a castle under an eclipse. The scene of stage.rs, its fire, and the small pictures of it. Everything is measured on a sheet of 1600 x 900; a wider screen shows more at its sides.
use crate::{gfx::*, stage::*};
use std::{f64::consts::{FRAC_PI_2, TAU}, mem::zeroed, sync::OnceLock};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

pub const GOLD: Color = Color(0.765, 0.604, 0.337, 1.0);
const SKY: [(f64, C); 5] = [(0.0, [13.0, 9.0, 14.0]), (0.3, [34.0, 18.0, 22.0]), (0.55, [92.0, 38.0, 28.0]), (0.72, [196.0, 92.0, 40.0]), (1.0, [240.0, 160.0, 80.0])];
const HEAT: [(f64, C); 6] = [(0.0, [70.0, 8.0, 2.0]), (0.22, [190.0, 36.0, 6.0]), (0.45, [250.0, 98.0, 14.0]), (0.68, [255.0, 172.0, 48.0]), (0.86, [255.0, 226.0, 128.0]), (1.0, [255.0, 251.0, 226.0])];
fn clamp(v: f64) -> f64 { v.clamp(0.0, 1.0) }
pub fn air() -> &'static Grain { grain() }
fn grain() -> &'static Grain { static G: OnceLock<Grain> = OnceLock::new(); G.get_or_init(Grain::new) }

/// The sky alone: u, v = 0 - 1 over the sheet, u may go past it
fn sky(u: f64, v: f64) -> C {
    let g = grain();
    let (n, m) = (g.fbm(u * 5.0 + v * 1.2, v * 11.0, 6), g.fbm(u * 2.2 + 7.0, v * 5.0 + 3.0, 4));
    let k = clamp((m - 0.42) * 3.1) * clamp(1.25 - v);
    let q = mix(ramp(&SKY, clamp(v * 1.12 + (n - 0.5) * 0.34)), [24.0, 13.0, 18.0], k * 0.78);
    let e = clamp((n - 0.56) * 5.0) * clamp(v * 2.0 - 0.3) * (1.0 - k);
    mix(q, [255.0, 176.0, 96.0], e * 0.5)
}
/// from, to: the part of the sheet across, in its own units
pub fn sky_pix(w: u32, h: u32, from: f64, to: f64) -> Pix { dots(w, h, |u, v| (sky((from + (to - from) * u) / 1600.0, v), 1.0)) }
/// 96 x 54 dots of the whole, for the colours that come out of it
pub fn tiny() -> Vec<u8> {
    dots(96, 54, |u, v| {
        let r = (((u - 0.5125) * 16.0 / 9.0).powi(2) + (v - 0.333).powi(2)).sqrt();
        let c = if r < 0.13 { [13.0, 9.0, 12.0] } else { mix(sky(u, v), [255.0, 150.0, 70.0], clamp(0.8 - (r - 0.13) * 2.4)) };
        (if v > 0.72 { mix(c, [28.0, 16.0, 19.0], 0.85) } else { c }, 1.0)
    }).d
}
/// All that stands still. sky: its dots, stretched over from - to. fine = false: for a small picture
pub unsafe fn paint(p: &Pen, sky: &Com, from: f64, to: f64, fine: bool) {
    let g = grain();
    const H: f64 = 900.0;
    const B: f64 = 700.0;
    let r = |x: f64, y: f64, w: f64, h: f64| rect(x as f32, y as f32, w as f32, h as f32);
    let one = |f: &Path, c: Color| p.polys(&f.l, (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
    let down = |f: &Path, a: f64, b: f64, s: &[(f32, Color)]| p.polys(&f.l, (0.0, a as f32), (0.0, b as f32), s);
    let dot = |x: f64, y: f64, z: f64, c: Color| p.fill(r(x - z, y - z, z * 2.0, z * 2.0), z as f32, c);
    let hx = |c: i32| rgb(c >> 16 & 255, c >> 8 & 255, c & 255, 1.0);
    let mut d = Dice(5);
    p.image(sky, r(from, 0.0, to - from, H), 1.0);
    glow(p, 820.0, 300.0, 520.0, rgb(255, 150, 70, 1.0), 0.75);
    for _ in 0..170 {
        let (a, l, w) = (d.to(TAU, 0.0), d.to(300.0, 128.0), d.to(0.022, 0.004));
        let c = rgb(255, d.to(205.0, 150.0) as i32, d.to(140.0, 80.0) as i32, d.to(0.09, 0.02));
        if !fine { continue; }
        let at = |a: f64, l: f64| (820.0 + a.cos() * l, 300.0 + a.sin() * l);
        let (q, s, e) = (at(a - w, 116.0), at(a, l), at(a + w, 116.0));
        let mut f = Path::default();
        f.go(q.0, q.1).to(s.0, s.1).to(e.0, e.1);
        one(&f, c);
    }
    let edge = rgb(255, 176, 96, 1.0);
    p.glow(r(630.0, 110.0, 380.0, 380.0), &[(0.0, edge.a(0.75)), (0.63, edge.a(0.75)), (0.72, edge.a(0.36)), (0.84, edge.a(0.10)), (1.0, edge.a(0.0))]);
    dot(820.0, 300.0, 122.0, hx(0xffd9a0));
    dot(824.0, 298.0, 117.0, hx(0x0d090c));
    let hills = |y: f64, a: f64, f: f64, c: i32, fog: (i32, i32, i32, f64)| {
        let mut l = Path::default();
        l.go(from, H);
        let mut i = (from / 4.0).floor() * 4.0;
        let step = if fine { 4.0 } else { 16.0 };
        while i <= to + step { l.to(i, y - a * (g.fbm(i * f + y, y * 0.1, 6) - 0.4)); i += step }
        l.to(to + step, H);
        one(&l, hx(c));
        let (t, b) = (y - a * 0.3, y + 130.0);
        p.gradient(r(from, t, to - from, 240.0), 0.0, (0.0, t as f32), (0.0, b as f32), &[(0.0, Color(0.0, 0.0, 0.0, 0.0)), (0.5, rgb(fog.0 / 2, fog.1 / 2, fog.2 / 2, fog.3 / 2.0)), (1.0, rgb(fog.0, fog.1, fog.2, fog.3))]);
    };
    hills(560.0, 300.0, 0.006, 0x4a2723, (226, 128, 66, 0.55));
    hills(610.0, 240.0, 0.009, 0x371d1d, (200, 100, 56, 0.5));
    // light comes from the eclipse: an edge that looks up is a little warm
    let warm = |a: f64| rgb(255, 170, 96, a);
    let ln = |a: f64, b: f64, c: f64, d: f64, w: f32, k: Color| p.line(&[[a as f32, b as f32], [c as f32, d as f32]], w, k);
    let tower = |cx: f64, w: f64, h: f64, c: i32, lit: i32, rows: i32| {
        let col = hx(c);
        let neck = B - h * 0.62;
        for s in [-1.0, 1.0] { // a small turret at each side
            let q = cx + s * w * 0.5;
            p.fill(r(q - w * 0.1, B - h * 0.58, w * 0.2, h * 0.58), 0.0, col);
            let mut f = Path::default();
            f.go(q - w * 0.13, B - h * 0.575).to(q, B - h * 0.77).to(q + w * 0.13, B - h * 0.575);
            one(&f, col);
        }
        p.fill(r(cx - w / 2.0, neck, w, h * 0.62), 0.0, col);
        // the roof bends in a little, its foot stands out
        let half = |k: f64| w * 0.56 * (1.0 - k) * (1.0 - 0.34 * (std::f64::consts::PI * k).sin() * (1.0 - k * 0.4));
        let mut f = Path::default();
        f.go(cx - w * 0.56, neck);
        for i in 1..=14 { let k = i as f64 / 14.0; f.to(cx - half(k), neck - h * 0.38 * k); }
        for i in (0..14).rev() { let k = i as f64 / 14.0; f.to(cx + half(k), neck - h * 0.38 * k); }
        one(&f, col);
        p.fill(r(cx - w * 0.60, neck - 2.0, w * 1.20, 5.0), 1.0, col);
        let tip = neck - h * 0.38;
        ln(cx, tip + 6.0, cx, tip - w * 0.20, 1.8, col);
        dot(cx, tip - w * 0.05, w * 0.04, col);
        if !fine { return; }
        for i in 1..6 { let k = i as f64 / 6.5; let a = half(k); for s in [-1.0, 1.0] { // stone leaves along its edges
            let (x, y) = (cx + s * a, neck - h * 0.38 * k);
            let z = w * 0.075 * (1.0 - k * 0.4);
            let mut f = Path::default();
            f.go(x - s * z * 0.6, y + z).bow(x + s * z * 1.1, y + z * 0.3, x + s * z * 1.2, y - z * 0.9).bow(x + s * z * 0.3, y - z * 0.3, x - s * z * 0.6, y - z * 0.4);
            one(&f, col);
        } }
        let side = if cx < 820.0 { 1.0 } else { -1.0 }; // the edge that looks at the light
        p.line(&(0..=14).map(|i| { let k = i as f64 / 14.0; [(cx + side * (half(k) - 0.7)) as f32, (neck - h * 0.38 * k) as f32] }).collect::<Vec<_>>(), 1.2, warm(0.34));
        ln(cx + side * (w / 2.0 - 0.7), neck + 4.0, cx + side * (w / 2.0 - 0.7), B - h * 0.2, 1.0, warm(0.16));
        for t in [0.30, 0.46] { ln(cx - w / 2.0, B - h * t, cx + w / 2.0, B - h * t, 1.2, warm(0.08)) }
        for i in 0..rows {
            let y = B - h * 0.55 + i as f64 * h * 0.165;
            let arch = |o: f64| { let mut f = Path::default(); f.go(cx - w * 0.1 - o, y + h * 0.10 + o).to(cx - w * 0.1 - o, y + w * 0.1).bow(cx - w * 0.08 - o, y - o * 0.4, cx, y - w * 0.12 - o * 1.4).bow(cx + w * 0.08 + o, y - o * 0.4, cx + w * 0.1 + o, y + w * 0.1).to(cx + w * 0.1 + o, y + h * 0.10 + o); f };
            let o = arch(w * 0.045);
            p.line(&o.l[0], 1.0, warm(0.22));
            one(&arch(0.0), hx(lit));
            ln(cx, y - w * 0.10, cx, y + h * 0.10, 1.4, col);
        }
    };
    // the far ones: their windows stand over the wall in front of them
    for (x, w, h, n) in [(560.0, 62.0, 246.0, 1), (1096.0, 60.0, 226.0, 1), (480.0, 46.0, 176.0, 0), (1166.0, 44.0, 156.0, 0)] { tower(x, w, h, 0x2a171a, 0xb8602c, n) }
    tower(664.0, 86.0, 384.0, 0x1e1115, 0xe88a3c, 2);
    tower(976.0, 86.0, 366.0, 0x1e1115, 0xe88a3c, 2);
    let wall = |l: f64, e: f64, h: f64, c: i32, z: f64, up: f64| {
        let col = hx(c);
        let t = B - h;
        p.fill(r(l, t, e - l, h + 20.0), 0.0, col);
        // teeth that begin and end with a whole one
        let n = (((e - l) / z - 1.0) / 2.0).round().max(1.0);
        let step = (e - l - z) / n;
        for i in 0..=n as i32 { let q = l + i as f64 * step; p.fill(r(q, t - z * 0.9, z, z), 0.0, col); if fine { ln(q, t - z * 0.9 + 0.5, q + z, t - z * 0.9 + 0.5, 1.0, warm(up)) } }
        if !fine { return; }
        p.fill(r(l - 2.0, t + z * 0.55, e - l + 4.0, 3.0), 0.0, col);
        ln(l, t + z * 0.55 + 3.4, e, t + z * 0.55 + 3.4, 1.0, rgb(0, 0, 0, 0.35));
        ln(l, t + z * 0.55, e, t + z * 0.55, 1.0, warm(up * 0.45));
    };
    // stones in rows, each row half a stone further; only where the light touches them, softly
    let stones = |l: f64, t: f64, w: f64, h: f64, a: f64| {
        if !fine { return; }
        let (sw, sh) = (21.0, 10.5);
        let see = |x: f64, y: f64| a * clamp((g.fbm(x * 0.021 + 3.0, y * 0.027 + 9.0, 4) - 0.40) * 4.2) * (1.0 - 0.45 * (y - t) / h);
        for j in 0..(h / sh) as i32 {
            let y = t + j as f64 * sh;
            let mut x = l + if j % 2 > 0 { sw / 2.0 } else { 0.0 };
            while x < l + w { let e = (x + sw).min(l + w); let k = see(x, y); if k > 0.012 { ln(x + 1.0, y, e - 1.0, y, 1.0, warm(k)); if x > l + 2.0 { ln(x, y + 0.5, x, y + sh - 0.5, 1.0, warm(k * 0.8)) } } x += sw }
        }
    };
    wall(404.0, 690.0, 92.0, 0x22141a, 11.0, 0.16);
    wall(950.0, 1236.0, 92.0, 0x22141a, 11.0, 0.16);
    stones(446.0, B - 80.0, 176.0, 84.0, 0.10);
    stones(1022.0, B - 80.0, 158.0, 84.0, 0.10);
    for q in [420.0, 1204.0] { wall(q - 23.0, q + 23.0, 140.0, 0x1f1217, 9.0, 0.2) }
    wall(728.0, 912.0, 262.0, 0x1a0f13, 14.0, 0.40);
    stones(746.0, B - 240.0, 148.0, 246.0, 0.17);
    for (a, b) in [(702.0, 746.0), (894.0, 938.0)] { wall(a, b, 236.0, 0x170d11, 9.0, 0.3); stones(a + 3.0, B - 214.0, b - a - 6.0, 200.0, 0.09); if fine { for y in [178.0, 112.0] { let q = (a + b) / 2.0; p.fill(r(q - 1.8, B - y, 3.6, 24.0), 1.8, hx(0xc8662c)) } } } // slits for the archers
    let mut f = Path::default();
    for q in [770.0, 820.0, 870.0] { f.go(q - 6.0, B - 176.0).to(q - 6.0, B - 206.0).bow(q, B - 219.0, q + 6.0, B - 206.0).to(q + 6.0, B - 176.0); }
    one(&f, hx(0xe88a3c));
    if fine { for q in [770.0, 820.0, 870.0] { let mut f = Path::default(); f.go(q - 9.0, B - 174.0).to(q - 9.0, B - 207.0).bow(q, B - 225.0, q + 9.0, B - 207.0).to(q + 9.0, B - 174.0); p.line(&f.l[0], 1.2, warm(0.34)); ln(q, B - 212.0, q, B - 176.0, 1.6, hx(0x1a0f13)); ln(q - 11.0, B - 173.5, q + 11.0, B - 173.5, 1.6, warm(0.28)) } ln(728.0, B - 166.0, 912.0, B - 166.0, 1.2, warm(0.14)) }
    for k in [-1.0, 1.0] { // the two flags
        let q = 820.0 + k * 66.0;
        let mut f = Path::default();
        f.go(q - 13.0, B - 158.0).to(q + 13.0, B - 158.0).to(q + 13.0, B - 62.0).to(q, B - 78.0).to(q - 13.0, B - 62.0);
        one(&f, hx(0x64191a));
        p.fill(r(q - 15.0, B - 161.0, 30.0, 3.0), 0.0, GOLD);
        let mut f = Path::default();
        f.go(q, B - 140.0).bow(q + 9.0, B - 122.0, q + 5.0, B - 108.0).bow(q, B - 101.0, q - 5.0, B - 108.0).bow(q - 9.0, B - 120.0, q, B - 140.0);
        one(&f, GOLD);
    }
    glow(p, 820.0, B - 60.0, 150.0, rgb(255, 140, 60, 1.0), 0.6);
    let mut f = Path::default();
    f.go(778.0, B).to(778.0, B - 92.0).bow(820.0, B - 152.0, 862.0, B - 92.0).to(862.0, B);
    one(&f, hx(0x0c0709));
    let mut f = Path::default();
    f.go(787.0, B).to(787.0, B - 88.0).bow(820.0, B - 136.0, 853.0, B - 88.0).to(853.0, B);
    down(&f, B - 120.0, B, &[(0.0, hx(0xb8501f)), (1.0, hx(0xffc270))]);
    p.inside(&f.l, || for i in 0..5 { p.fill(r(792.0 + i as f64 * 13.0, B - 118.0, 4.0, 50.0), 0.0, hx(0x160c0f)) });
    let mut f = Path::default();
    for i in 0..5 { let q = 794.0 + i as f64 * 13.0; f.go(q - 4.0, B - 70.0).to(q, B - 58.0).to(q + 4.0, B - 70.0); }
    one(&f, hx(0x160c0f));
    p.fill(r(787.0, B - 92.0, 66.0, 4.0), 0.0, hx(0x160c0f));
    hills(688.0, 56.0, 0.012, 0x1c1013, (150, 70, 44, 0.35));
    hills(790.0, 90.0, 0.016, 0x120b0e, (40, 18, 16, 0.4));
    let mut f = Path::default(); // the way to the gate
    f.go(790.0, 690.0).curve(780.0, 730.0, 860.0, 745.0, 800.0, 790.0).bow(740.0, 820.0, 690.0, 850.0).to(950.0, 850.0).bow(930.0, 800.0, 900.0, 780.0).curve(850.0, 745.0, 866.0, 725.0, 850.0, 690.0);
    down(&f, 688.0, 850.0, &[(0.0, rgb(255, 164, 84, 0.0)), (0.09, rgb(255, 164, 84, 0.62)), (0.35, rgb(206, 96, 44, 0.32)), (1.0, rgb(120, 50, 30, 0.0))]);
    let black = hx(0x0a0609);
    // the ground in front: one long back, grass on it, a few stones that lean
    let line = |x: f64| H - 62.0 - 26.0 * (g.fbm(x * 0.006 + 31.0, 4.0, 5) - 0.4) - 9.0 * (g.fbm(x * 0.05 + 7.0, 9.0, 3) - 0.4);
    let mut f = Path::default();
    f.go(from, H);
    let mut x = from;
    while x <= to + 6.0 { f.to(x, line(x)); x += 6.0 }
    f.to(to + 6.0, H);
    one(&f, black);
    if fine {
        let mut q = Dice(23);
        let mut x = from;
        while x < to {
            let n = g.fbm(x * 0.013 + 2.0, 1.0, 4);
            if n > 0.44 { // in tufts, higher in their middle
                let (y, h, a) = (line(x) + 3.0, q.to(17.0, 6.0) * ((n - 0.44) * 7.0).min(1.3), q.to(0.55, -0.35));
                let mut f = Path::default();
                f.go(x - 1.3, y).bow(x + a * h * 0.3, y - h * 0.6, x + a * h, y - h).bow(x + a * h * 0.3 + 1.6, y - h * 0.5, x + 1.5, y);
                one(&f, black);
            }
            x += q.to(4.6, 1.8);
        }
        for (x, w, h, a) in [(262.0, 26.0, 46.0, -0.10), (322.0, 20.0, 32.0, 0.13), (1452.0, 28.0, 50.0, 0.08), (1508.0, 20.0, 30.0, -0.16)] {
            p.turned(x as f32, line(x) as f32 + 4.0, a as f32, || {
                let mut f = Path::default();
                f.go(-w / 2.0, 6.0).to(-w / 2.0, -h * 0.66).bow(-w / 2.0, -h, 0.0, -h).bow(w / 2.0, -h, w / 2.0, -h * 0.66).to(w / 2.0, 6.0);
                one(&f, black);
                p.line(&f.l[0][1..f.l[0].len() - 1], 1.0, warm(0.12));
            });
        }
    }
    if fine { branch(p, &mut Dice(5151), 1330.0, line(1330.0) + 6.0, 112.0, -1.75, 22.0, black) }
    let far = 1050f64.max(to - 820.0).max(820.0 - from);
    let night = rgb(5, 2, 6, 1.0);
    p.glow(r(820.0 - far, 450.0 - far, far * 2.0, far * 2.0), &[(0.0, night.a(0.0)), (0.4, night.a(0.0)), (1.0, night.a(0.72))]);
}
#[allow(clippy::too_many_arguments)]
unsafe fn branch(p: &Pen, d: &mut Dice, a: f64, b: f64, l: f64, an: f64, w: f64, c: Color) {
    if w < 0.8 { return; }
    let (x, y) = (a + an.cos() * l, b + an.sin() * l);
    let mid = ((a + x) / 2.0 + d.to(12.0, -12.0), (b + y) / 2.0 + d.to(12.0, -12.0));
    let mut f = Path::default();
    f.go(a, b).bow(mid.0, mid.1, x, y);
    p.line(&f.l[0], w as f32, c);
    for (x, y) in [(a, b), (x, y)] { p.fill(rect((x - w / 2.0) as f32, (y - w / 2.0) as f32, w as f32, w as f32), w as f32 / 2.0, c) }
    let (l1, a1) = (l * d.to(0.86, 0.66), an + d.to(0.55, 0.12));
    branch(p, d, x, y, l1, a1, w * 0.66, c);
    let (l2, a2) = (l * d.to(0.86, 0.6), an - d.to(0.6, 0.12));
    branch(p, d, x, y, l2, a2, w * 0.62, c);
}

// ---------------------------------------------------------------- fire
/// Pictures a second, and how many of them make a round: the last one goes over into the first
pub const FPS: f64 = 30.0;
pub const FLAMES: usize = 84;
pub const RINGS: usize = 70;
/// A flame, made once: 116 x 132 dots. Both the torches and the bonfire take them
pub fn flames() -> &'static [Pix] {
    static F: OnceLock<Vec<Pix>> = OnceLock::new();
    F.get_or_init(|| {
        let g = grain();
        (0..FLAMES).map(|f| {
            const P: f64 = 2.6;
            let k = f as f64 / FLAMES as f64;
            let t = k * P;
            let nz = |x: f64, y: f64, sp: f64, o: u32| g.fbm(x, y - t * sp + 40.0, o) * (1.0 - k) + g.fbm(x, y - (t - P) * sp + 40.0, o) * k;
            dots(116, 132, |u, v| {
                const NO: (C, f64) = ([0.0; 3], 0.0);
                let (y, x) = (1.0 - v - 0.05, (u * 2.0 - 1.0) * 1.12);
                let up = y.max(0.0);
                let sw = (nz(x * 0.9 + 20.0, y * 1.2, 0.8, 3) - 0.47) * 1.5 * y;
                let x0 = (x + sw) / if up < 0.24 { 0.56 + 0.44 * (up / 0.24 * FRAC_PI_2).sin() } else { 1.0 - 0.42 * (up - 0.24) / 0.76 };
                let b = 1.0 - x0 * x0;
                if b <= 0.0 { return NO; }
                let yy = up / (0.16 + 0.86 * b.powf(0.6));
                let n = nz(x0 * 2.3 + 50.0, y * 2.5, 1.35, 4) - 0.47;
                let q = (0.93 - yy * 1.12 + n * 2.9 * (0.12 + yy * 0.9) - (1.0 - b).powi(3) * 0.3).clamp(0.0, 0.97) * (1.0 - 0.5 * (-((y + 0.05) / 0.05).powi(2)).exp());
                (ramp(&HEAT, q), clamp((q - 0.07) * 2.5) * clamp((y + 0.05 - 0.05 * (1.0 - b)) * 22.0) * clamp((1.0 - y) * 8.0) * clamp(b * 5.0))
            })
        }).collect()
    })
}
/// The fire around the eclipse, 380 of the sheet wide
pub fn ring_fire() -> Vec<Pix> {
    let g = grain();
    (0..RINGS).map(|f| {
        const Q: f64 = 2.2;
        let k = f as f64 / RINGS as f64;
        let t = k * Q;
        dots(280, 280, |u, v| {
            let (a, b) = ((u * 2.0 - 1.0) * 190.0, (v * 2.0 - 1.0) * 190.0);
            let y = (a.hypot(b) - 117.0) / 66.0;
            if !(-0.03..=1.0).contains(&y) { return ([0.0; 3], 0.0); }
            let (sn, cs) = (b.atan2(a) + y * 0.16).sin_cos();
            let at = |t: f64| { let z = 11.0 + (y - t * 0.95) * 2.3; g.fbm(cs * z + 30.0, sn * z + 30.0, 4) };
            let n = at(t) * (1.0 - k) + at(t - Q) * k - 0.47;
            let q = clamp(1.02 - y * 1.55 + n * 3.1 * (0.22 + y));
            (ramp(&HEAT, q), clamp((q - 0.06) * 2.6) * clamp((1.0 - y) * 5.0))
        })
    }).collect()
}

pub unsafe fn gem(p: &Pen, x: f64, y: f64, r: f64, fill: Option<Color>, line: Option<Color>) {
    let mut f = Path::default();
    f.go(x, y - r).to(x + r, y).to(x, y + r).to(x - r, y).to(x, y - r);
    if let Some(c) = fill { p.polys(&f.l, (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]) }
    if let Some(c) = line { p.line(&f.l[0], 1.3, c) }
}

// ---------------------------------------------------------------- the scene
struct Torch { x: f64, y: f64, z: f64, a: f32, on: bool, there: bool, stand: Visual, light: Visual, flame: Visual, sparks: Vec<Visual>, shown: usize }
struct Spark { v: Visual, x: f64, y: f64, s: f64, p: f64, kind: usize, look: usize }
pub struct Ember { k: f64, from: f64, wide: f64, look: Look, layer: Visual, fire: Visual, fire_at: Option<Com>, rings: Vec<Com>, dial: Visual, dial_key: String, tip: Visual, pic: Visual, pic_of: String, windows: Vec<Visual>, fog: [Visual; 2], torches: Vec<Torch>, frames: Vec<Com>, bits: Vec<Com>, sparks: Vec<Spark>, dice: Dice, beat: u32, fresh: bool, marks: crate::marks::Marks }
const STANDS: [(f64, f64, f64); 4] = [(632.0, 772.0, 0.78), (1006.0, 772.0, 0.78), (506.0, 806.0, 1.05), (1132.0, 806.0, 1.05)];
const Z: f64 = 25.0 * 1.05; // the size of the big flame; the small ones are the same pictures made smaller
const FH: f64 = Z * 3.1;
const FW: f64 = FH * 0.8;
const MOST: usize = 150;
/// Which torches stand there, and which of them burn: one for each task; more than four share them
pub fn lit(t: &[bool]) -> [Option<bool>; 4] {
    let done = t.iter().filter(|x| **x).count();
    std::array::from_fn(|i| match t.len() { 0 => Some(true), n if n <= 4 => t.get(i).copied(), n => Some(i < done * 4 / n) })
}
impl Ember {
    pub unsafe fn new(g: &Gfx, root: &Visual, w: f32, h: f32, look: &Look, tasks: &[bool]) -> Ember {
        let k = h as f64 / 900.0;
        let wide = w as f64 / k;
        let from = 800.0 - wide / 2.0;
        let layer = g.visual();
        root.add(&layer);
        let v = |fade: bool| { let mut v = g.visual(); if fade { g.fade(&mut v) } layer.add(&v); v };
        let back = v(false);
        if let Some(sky) = g.bitmap(&sky_pix((wide * 0.5) as u32, 450, from, from + wide)) {
            g.paint(&back, wide as f32, 900.0, k as f32, |p| p.shift(-from as f32, || paint(p, &sky, from, from + wide, true)));
        }
        let (fire, dial, tip, pic) = (v(false), v(false), v(false), v(false));
        g.paint(&tip, 92.0, 92.0, k as f32, |p| glow(p, 46.0, 46.0, 46.0, rgb(255, 200, 120, 1.0), 0.9));
        let light = g.sheet(68.0, 68.0, k as f32, |p| glow(p, 34.0, 34.0, 34.0, rgb(255, 150, 70, 1.0), 0.45));
        let windows = [(770.0, 506.0), (820.0, 506.0), (870.0, 506.0), (420.0, 575.0), (1204.0, 575.0), (500.0, 624.0), (1140.0, 624.0), (600.0, 624.0), (1040.0, 624.0)].iter().map(|(x, y): &(f64, f64)| { let l = v(true); l.show(&light); l.at(((x - from - 34.0) * k) as f32, ((y - 34.0) * k) as f32); l }).collect();
        let fogs = [v(true), v(true)];
        let gr = grain();
        let mist = dots(400, 55, |u, v| { let n = gr.fbm(u * 7.0 + 2.0, v * 2.2 + 8.0, 6); ([214.0, 120.0, 74.0], clamp((n - 0.42) * 3.0) * (std::f64::consts::PI * v).sin() * (std::f64::consts::PI * u).sin() * 120.0 / 255.0) });
        if let Some(b) = g.bitmap(&mist) {
            let s = g.sheet(800.0, 110.0, 1.0, |p| p.image(&b, rect(0.0, 0.0, 800.0, 110.0), 1.0));
            for (i, f) in fogs.iter().enumerate() { f.show(&s); f.opacity(0.9); f.scale(((wide + 480.0) * k / 800.0) as f32, ([170.0, 130.0][i] * k / 110.0) as f32) }
        }
        let frames = Self::flame_sheets(g, k);
        // one spark in four sizes and four strengths
        let bits: Vec<Com> = (0..16).map(|i| g.sheet(28.0, 28.0, k as f32, |p| {
            let (r, f) = ([0.9, 1.3, 1.8, 2.4][i / 4], 0.4 + 0.16 * (i % 4) as f64);
            if i >= 12 { glow(p, 14.0, 14.0, 13.0, rgb(255, 130, 50, 1.0), 0.35) }
            p.fill(rect((14.0 - r) as f32, (14.0 - r) as f32, r as f32 * 2.0, r as f32 * 2.0), r as f32, rgb(255, 130 + (r * 30.0) as i32, 60, f));
        })).collect();
        let torches = STANDS.iter().map(|&(x, y, z)| {
            let (light, stand, flame) = (v(true), v(false), v(true));
            g.paint(&light, 240.0 * z as f32, 222.0 * z as f32, k as f32, |p| { // on the ground, and around the flame
                let (cx, b) = (120.0 * z, 130.0 * z);
                p.glow(rect(0.0, (b + 62.0 * z - 24.0 * z) as f32, 240.0 * z as f32, 48.0 * z as f32), &[(0.0, rgb(255, 120, 44, 0.3)), (0.35, rgb(255, 120, 44, 0.105)), (1.0, rgb(255, 120, 44, 0.0))]);
                glow(p, cx, b - 19.0 * z, 85.0 * z, rgb(255, 104, 30, 1.0), 0.40);
                glow(p, cx, b, 37.0 * z, rgb(255, 170, 70, 1.0), 0.36);
            });
            light.at(((x - from - 120.0 * z) * k) as f32, ((y - 52.0 * z - 130.0 * z) * k) as f32);
            g.paint(&stand, 60.0, 80.0, k as f32, |p| {
                let (x, y) = (30.0, 66.0);
                let mut f = Path::default();
                f.go(x - 9.0 * z, y - 40.0 * z).to(x + 9.0 * z, y - 40.0 * z).to(x + 13.0 * z, y + 12.0).to(x - 13.0 * z, y + 12.0);
                let c = rgb(10, 6, 8, 1.0);
                p.polys(&f.l, (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
                let mut f = Path::default();
                f.go(x - 23.0 * z, y - 54.0 * z).to(x + 23.0 * z, y - 54.0 * z).bow(x + 18.0 * z, y - 38.0 * z, x, y - 37.0 * z).bow(x - 18.0 * z, y - 38.0 * z, x - 23.0 * z, y - 54.0 * z);
                p.polys(&f.l, (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
                p.line(&[[(x - 23.0 * z) as f32, (y - 54.0 * z) as f32], [(x + 23.0 * z) as f32, (y - 54.0 * z) as f32]], 1.4, GOLD.a(0.7));
                p.fill(rect(x as f32 - 2.0, (y - 55.0 * z) as f32 - 2.0, 4.0, 4.0), 2.0, rgb(255, 110, 50, 0.4));
            });
            stand.at(((x - from - 30.0) * k) as f32, ((y - 66.0) * k) as f32);
            let sparks = (0..4).map(|_| v(false)).collect();
            Torch { x, y, z, a: 0.0, on: false, there: false, stand, light, flame, sparks, shown: usize::MAX }
        }).collect();
        let marks = crate::marks::Marks::new(g, &layer, k, from, 1);
        let mut dice = Dice(4242);
        let sparks = (0..MOST).map(|_| { let v = v(false); v.at(-9000.0, 0.0); Spark { v, x: from + dice.one() * wide, y: dice.one() * 900.0, s: dice.to(1.2, 0.3), p: dice.to(TAU, 0.0), kind: (dice.one() * 3.99) as usize, look: 99 } }).collect();
        let mut e = Ember { k, from, wide, look: Look::default(), layer, fire, fire_at: None, rings: vec![], dial, dial_key: "new".into(), tip, pic, pic_of: String::new(), windows, fog: fogs, torches, frames, bits, sparks, dice, beat: 0, fresh: true, marks };
        e.turn(g, look, tasks);
        for t in &mut e.torches { t.a = if t.on { 1.0 } else { 0.0 } }
        e.step(g, 40.0, 0.0, look);
        e
    }
    unsafe fn flame_sheets(g: &Gfx, k: f64) -> Vec<Com> {
        let f: Vec<Com> = flames().iter().filter_map(|p| g.bitmap(p)).collect();
        (0..f.len()).map(|i| g.sheet(FW as f32, FH as f32, k as f32, |p| {
            p.image(&f[i], rect(0.0, 0.0, FW as f32, FH as f32), 1.0);
            p.image(&f[(i + 37) % f.len()], rect(FW as f32 * 0.14, FH as f32 * 0.335, FW as f32 * 0.72, FH as f32 * 0.65), 0.35); // a second, smaller one in it
        })).collect()
    }
    fn at(&self, v: &Visual, x: f64, y: f64) { unsafe { v.at(((x - self.from) * self.k) as f32, (y * self.k) as f32) } }
    fn away(v: &Visual) { unsafe { v.at(-9000.0, 0.0) } }
    unsafe fn clock(&mut self, g: &Gfx, t: f64) {
        let mut d: windows_sys::Win32::Foundation::SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        let m = d.wMinute as f64 + (d.wSecond as f64 + d.wMilliseconds as f64 / 1000.0) / 60.0;
        let h = d.wHour as usize % 12;
        let burns = !self.rings.is_empty();
        let key = if burns { format!("{h} {}", m as u32) } else { format!("{h} {}", (m * 12.0) as u32) };
        let k = self.k as f32;
        if key != self.dial_key {
            self.dial_key = key;
            g.face.set("Georgia");
            g.paint(&self.dial, 400.0, 400.0, k, |p| dial(p, h, m, burns, None));
            g.face.set("");
            self.at(&self.dial, 620.0, 100.0);
        }
        if burns {
            let b = &self.rings[(t * FPS) as usize % self.rings.len()];
            self.fire_at.get_or_insert_with(|| g.sheet(380.0, 380.0, k, |_| {}));
            let s = self.fire_at.as_ref().unwrap();
            g.again(s, k, |p| p.fan(b, rect(0.0, 0.0, 380.0, 380.0), 280.0, m as f32 / 60.0));
            self.fire.show(s);
            self.at(&self.fire, 630.0, 110.0);
        }
        let a = m / 60.0 * TAU - FRAC_PI_2;
        self.at(&self.tip, 820.0 + 126.0 * a.cos() - 46.0, 300.0 + 126.0 * a.sin() - 46.0);
    }
}
impl Scene for Ember {
    /// on: fire around the clock, torches, embers in the air, fog
    unsafe fn turn(&mut self, g: &Gfx, look: &Look, tasks: &[bool]) {
        self.marks.turn(g, look.on[5], look.moves, tasks);
        let l = lit(tasks);
        for (t, l) in self.torches.iter_mut().zip(l) {
            t.there = look.on[1] && l.is_some();
            t.on = l == Some(true);
            if !look.moves { t.a = if t.on { 1.0 } else { 0.0 } }
        }
        if look.ring == 2 && self.pic_of != look.pic {
            self.pic_of = look.pic.clone();
            if let Some(b) = picture(std::path::Path::new(&look.pic)).and_then(|p| g.plain(&p)) { g.paint(&self.pic, 234.0, 234.0, self.k as f32, |p| p.image(&b, rect(0.0, 0.0, 234.0, 234.0), 1.0)) }
        }
        let burns = look.ring == 1 && look.on[0];
        if burns && self.rings.is_empty() {
            self.rings = ring_fire().iter().filter_map(|p| g.bitmap(p)).collect();
        } else if !burns { self.rings.clear(); self.fire_at = None } // its memory goes with it
        self.look = look.clone();
        self.dial_key = "new".into();
        self.fresh = true;
        if look.ring == 2 && !look.pic.is_empty() { self.at(&self.pic, 707.0, 181.0) } else { Self::away(&self.pic) }
        if look.ring != 1 { Self::away(&self.dial); Self::away(&self.tip) }
        if !burns { Self::away(&self.fire) }
        if !look.on[3] { for f in &self.fog { Self::away(f) } }
        for t in &self.torches { for v in [&t.stand, &t.light, &t.flame].into_iter().chain(&t.sparks) { if !t.there { Self::away(v) } } if t.there { self.at(&t.stand, t.x - 30.0, t.y - 66.0); self.at(&t.light, t.x - 120.0 * t.z, t.y - 182.0 * t.z) } }
    }
    unsafe fn step(&mut self, g: &Gfx, t: f64, dt: f32, look: &Look) {
        let still = !look.moves;
        let t = if still { 40.0 } else { t };
        self.marks.step(t, dt as f64, still);
        if look.ring == 1 { self.clock(g, t) }
        if still && !self.fresh { return; }
        self.fresh = false;
        self.beat = self.beat.wrapping_add(1);
        let gr = grain();
        if self.beat % 3 == 1 {
            for (i, w) in self.windows.iter().enumerate() { w.opacity(((0.27 + 0.16 * gr.at(t * 1.6 + i as f64 * 7.0, i as f64)) / 0.45) as f32) }
        }
        if look.on[3] {
            self.at(&self.fog[0], self.from - 240.0 + 110.0 * (t * 0.07).sin(), 600.0);
            self.at(&self.fog[1], self.from - 240.0 - 120.0 * (t * 0.05 + 1.0).sin(), 690.0);
        }
        for i in 0..self.torches.len() {
            let q = &mut self.torches[i];
            if !q.there { continue; }
            q.a = (q.a + if q.on { dt * 1.4 } else { -dt * 2.0 }).clamp(0.0, 1.0);
            let (x, y, z, a) = (q.x, q.y - 52.0 * q.z, q.z, q.a as f64);
            let fr = ((t + i as f64 * 0.71) * FPS) as usize % self.frames.len().max(1);
            let new = q.shown != fr;
            q.shown = fr;
            let q = &self.torches[i];
            if a <= 0.0 { for v in [&q.light, &q.flame].into_iter().chain(&q.sparks) { Self::away(v) } continue; }
            if new { if let Some(f) = self.frames.get(fr) { q.flame.show(f) } }
            let s = z / 1.05 * (0.3 + 0.7 * a);
            q.flame.scale(s as f32, s as f32);
            q.flame.opacity((a * 3.0).min(1.0) as f32 * 0.95);
            self.at(&q.flame, x - FW * s / 2.0, y - FH * s * 0.955);
            self.at(&q.light, x - 120.0 * z, y - 130.0 * z);
            q.light.opacity((a * (0.90 + 0.10 * gr.at(t * 2.2, x))) as f32);
            for (j, v) in q.sparks.iter().enumerate() {
                let q0 = t * (0.5 + 0.13 * (j % 3) as f64) + j as f64 * 0.37 + i as f64 * 0.2;
                let (f, n) = (q0.fract(), q0.floor() * 7.0 + j as f64 * 3.0);
                v.show(&self.bits[4 + ((1.0 - f) * a * 3.99) as usize]);
                self.at(v, x + (gr.at(n, 1.5) - 0.5) * FW * s * 0.7 + (f * 7.0 + j as f64).sin() * 4.0 * z * (1.0 + f) - 14.0, y - FH * s * (0.35 + f * 1.15) - 14.0);
            }
        }
        // what flies through the air: more of it the harder the PC works
        let heat = load();
        let n = if look.on[2] { ((50.0 + heat * 130.0) * self.wide / 1600.0) as usize } else { 0 }.min(MOST);
        for (i, s) in self.sparks.iter_mut().enumerate() {
            if i >= n { if s.look != 99 { s.look = 99; Self::away(&s.v) } continue; }
            s.y -= (28.0 + 60.0 * heat) * s.s * dt as f64;
            s.x += ((t * 0.8 + s.p).sin() * 14.0 + 9.0) * dt as f64;
            if s.y < -14.0 { (s.y, s.x) = (910.0, self.from + self.dice.one() * self.wide) }
            if s.x > self.from + self.wide + 14.0 { s.x -= self.wide + 28.0 }
            let l = s.kind * 4 + ((0.5 + 0.5 * (t * 4.0 + s.p).sin()) * 3.99) as usize;
            if l != s.look { s.look = l; s.v.show(&self.bits[l]) }
            s.v.at(((s.x - 14.0 - self.from) * self.k) as f32, ((s.y - 14.0) * self.k) as f32);
        }
        let _ = &self.layer;
    }
}
/// How hard the PC works, 0 - 1, if someone reads it anyway
pub fn load() -> f64 { let n = crate::readings::now(); let l = [n.cpu, n.gpu].into_iter().flatten().fold(0f32, f32::max); if n.cpu.is_none() && n.gpu.is_none() { 0.35 } else { (l as f64 / 100.0).clamp(0.0, 1.0) } }

/// The clock around the eclipse, 400 wide; pic: yours in the middle
pub unsafe fn dial(p: &Pen, h: usize, m: f64, burns: bool, pic: Option<&Com>) {
    let at = |a: f64, r: f64| { let a = a - FRAC_PI_2; (200.0 + r * a.cos(), 200.0 + r * a.sin()) };
    for j in m.ceil() as i32..60 { let (x, y) = at(j as f64 / 60.0 * TAU, 134.0); p.fill(rect(x as f32 - 1.7, y as f32 - 1.7, 3.4, 3.4), 1.7, rgb(255, 160, 80, 0.5)) }
    if !burns { for (w, c) in [(16.0, rgb(255, 140, 60, 0.16)), (8.0, rgb(255, 170, 90, 0.3)), (3.6, rgb(255, 220, 160, 1.0))] { p.ring(200.0, 200.0, 128.0, w, m as f32 / 60.0, c) } }
    p.fill(rect(85.5, 81.5, 235.0, 235.0), 117.5, rgb(13, 9, 12, 1.0));
    if let Some(b) = pic { p.image(b, rect(85.5, 81.5, 235.0, 235.0), 1.0) }
    for i in 1..=12usize {
        let ((x, y), on) = (at(i as f64 / 12.0 * TAU, 176.0), i <= if h == 0 { 12 } else { h });
        if on { glow(p, x, y, 20.0, rgb(255, 150, 70, 1.0), 0.6) }
        gem(p, x, y, if i % 3 == 0 { 8.0 } else { 5.0 }, Some(if on { rgb(255, 196, 110, 1.0) } else { rgb(27, 16, 18, 1.0) }), Some(if on { rgb(255, 240, 204, 1.0) } else { GOLD }));
    }
    if pic.is_some() { return; }
    p.text(["XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI"][h], rect(84.0, 148.0, 240.0, 104.0), 76.0, false, rgb(217, 168, 96, 0.92), Al::C);
}
// ---------------------------------------------------------------- your picture in the eclipse, as if it were made of glowing coal
pub fn picture(f: &std::path::Path) -> Option<Pix> {
    let p = unsafe { pixels(f, 700, 700) }?;
    let (l, a, z) = crate::tone::figure(&p, 1.0);
    let g = grain();
    let at = |i: i64| i >= 0 && a.get(i as usize).copied().unwrap_or(false);
    let n = z as i64;
    Some(dots(z as u32, z as u32, |u, v| {
        let (i, j) = ((u * z as f64).round() as i64, (v * z as f64).round() as i64);
        let (q, r) = (j * n + i, (u * 2.0 - 1.0).hypot(v * 2.0 - 1.0));
        if r > 1.0 { return ([0.0; 3], 0.0); }
        let edge = clamp((1.0 - r) * n as f64 / 3.0);
        if !at(q) { // the dark around the figure, a thin glowing line where it begins
            let s = if at(q + 5) || at(q - 5) || at(q + n * 5) || at(q - n * 5) { 1.0 } else { 0.0 };
            let k = (-((1.0 - r) / 0.16).powi(2)).exp() * 0.5;
            return ([16.0 + s * 215.0 + k * 170.0, 9.0 + s * 92.0 + k * 62.0, 12.0 + s * 28.0 + k * 20.0], edge);
        }
        let k = l[q as usize] as f64 * (0.8 + 0.4 * g.fbm(u * 26.0, v * 26.0, 3)) * (1.0 - r.powi(8) * 0.6);
        (ramp(&[(0.0, [12.0, 6.0, 10.0]), (0.16, [52.0, 15.0, 14.0]), (0.42, [172.0, 62.0, 24.0]), (0.68, [250.0, 150.0, 58.0]), (1.0, [255.0, 238.0, 196.0])], clamp(k * 1.12)), edge)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn torches_are_your_tasks() {
        assert_eq!(lit(&[]), [Some(true); 4]);
        assert_eq!(lit(&[true, false]), [Some(true), Some(false), None, None]);
        assert_eq!(lit(&[true, true, true, false, false, false]), [Some(true), Some(true), Some(false), Some(false)]);
        assert_eq!(lit(&[true; 9]), [Some(true); 4]);
    }
    /// No flicker: from one picture to the next, the last and the first too, the light stays nearly the same
    #[test]
    fn the_fire_is_calm() {
        let n = std::time::Instant::now();
        let f = flames();
        println!("flames {:?}", n.elapsed());
        let sum: Vec<f64> = f.iter().map(|p| p.d.chunks(4).map(|c| c[2] as f64 + c[1] as f64).sum()).collect();
        let mid = sum.iter().sum::<f64>() / sum.len() as f64;
        assert!(mid > 100_000.0);
        for i in 0..sum.len() { let d = (sum[i] - sum[(i + 1) % sum.len()]).abs() / mid; assert!(d < 0.06, "{i} {d}") }
        assert!(f.iter().all(|p| p.d.chunks(4).all(|c| c[0] <= c[3] && c[1] <= c[3] && c[2] <= c[3])));
        assert_eq!(tiny().len(), 96 * 54 * 4);
    }
}
