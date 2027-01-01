//! INK: a river between mountains, brushed on old paper, a red sun over it. The scene for stage.rs. Everything is measured on a sheet of 1600 x 900; a wider screen shows more at its sides.
use crate::{ember::air, gfx::*, stage::*};
use std::{f64::consts::{FRAC_PI_2, PI, TAU}, mem::zeroed};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

pub const RED: Color = Color(0.733, 0.184, 0.157, 1.0);
pub const BLACK: Color = Color(0.125, 0.114, 0.118, 1.0);
const H: f64 = 900.0;
thread_local! { static NIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// The dark sheet, for all this thread draws from here on
pub fn set_night(on: bool) { NIGHT.set(on) }
pub fn night() -> bool { NIGHT.get() }
/// On the dark sheet ink is pale and paper is dark; what is red or orange stays
fn shade(c: Color) -> Color {
    let (hi, lo) = (c.0.max(c.1).max(c.2), c.0.min(c.1).min(c.2));
    if !night() || hi > 0.4 && (hi - lo) / hi > 0.39 { return c; }
    let n = 1.0 - (c.0 + c.1 + c.2) / 3.0;
    Color(0.07 + 0.86 * n, 0.075 + 0.825 * n, 0.105 + 0.725 * n, c.3)
}
pub fn rgb(r: i32, g: i32, b: i32, a: f64) -> Color { shade(crate::stage::rgb(r, g, b, a)) }
pub fn black() -> Color { shade(BLACK) }
pub fn red() -> Color { if night() { Color(0.91, 0.33, 0.27, 1.0) } else { RED } }
fn clamp(v: f64) -> f64 { v.clamp(0.0, 1.0) }
fn paper(u: f64, v: f64, night: bool) -> C {
    let g = air();
    let e = clamp((u - 0.5).hypot(v - 0.5) * 1.5 - 0.55);
    if night { return mix(mix([27.0, 29.0, 40.0], [15.0, 15.0, 22.0], g.fbm(u * 3.0, v * 3.0, 4) * 0.7 + e * 0.7), [46.0, 48.0, 62.0], clamp(g.fbm(u * 60.0, v * 60.0, 3) - 0.55) * 0.7); }
    mix(mix([243.0, 234.0, 212.0], [226.0, 210.0, 176.0], g.fbm(u * 3.0, v * 3.0, 4) * 0.7 + e * 0.7), [200.0, 180.0, 142.0], clamp(g.fbm(u * 60.0, v * 60.0, 3) - 0.55) * 0.7)
}
/// 96 x 54 dots of the whole, for the colours that come out of it
pub fn tiny(night: bool) -> Vec<u8> {
    dots(96, 54, |u, v| {
        let r = ((u - 0.5) * 16.0 / 9.0).hypot(v - 0.306);
        (if r < 0.15 { [187.0, 47.0, 40.0] } else if u > 0.6 && u < 0.76 && (0.35..0.75).contains(&v) { [206.0, 96.0, 90.0] } else { mix(paper(u, v, night), if night { [92.0, 98.0, 116.0] } else { [110.0, 104.0, 98.0] }, if v > 0.45 { 0.35 } else { 0.0 }) }, 1.0)
    }).d
}
pub unsafe fn one(p: &Pen, f: &Path, c: Color) { for l in &f.l { p.polys(std::slice::from_ref(l), (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]) } }
pub unsafe fn round(p: &Pen, x: f64, y: f64, r: f64, c: Color) { p.fill(rect((x - r) as f32, (y - r) as f32, r as f32 * 2.0, r as f32 * 2.0), r as f32, c) }
fn egg(x: f64, y: f64, a: f64, b: f64, an: f64) -> Vec<[f32; 2]> {
    let (s, c) = an.sin_cos();
    (0..=24).map(|i| { let (q, w) = (i as f64 / 24.0 * TAU).sin_cos(); [(x + w * a * c - q * b * s) as f32, (y + w * a * s + q * b * c) as f32] }).collect()
}
unsafe fn flower(p: &Pen, a: f64, b: f64, r: f64, o: f64, c: Color) {
    for i in 0..5 { let an = o + i as f64 * TAU / 5.0; let (s, k) = an.sin_cos(); one(p, &Path { l: vec![egg(a + r * 0.75 * s, b - r * 0.75 * k, r * 0.5, r * 0.72, an)] }, c) }
    round(p, a, b, r * 0.2, rgb(124, 28, 26, 1.0));
}
unsafe fn mist(p: &Pen, d: &mut Dice, from: f64, wide: f64, y: f64, a: f64) {
    for _ in 0..(26.0 * wide / 1600.0) as usize {
        let (q, r, y) = (from + d.one() * wide, d.to(320.0, 150.0), y + d.to(30.0, -10.0));
        let c = if night() { crate::stage::rgb(34, 38, 52, 1.0) } else { rgb(240, 230, 208, 1.0) };
        p.glow(rect((q - r) as f32, (y - r * 0.17) as f32, r as f32 * 2.0, r as f32 * 0.34), &[(0.0, c.a(a as f32 * 0.55)), (1.0, c.a(0.0))]);
    }
}
/// The colour of the paper at one spot
pub fn paper_at(u: f64, v: f64) -> C { paper(u, v, night()) }
pub fn paper_pix(w: u32, h: u32, from: f64, to: f64) -> Pix { let n = night(); dots(w, h, |u, v| (paper((from + (to - from) * u) / 1600.0, v, n), 1.0)) }
/// All that stands still. sky: the paper, stretched over from - to
pub unsafe fn paint(p: &Pen, sky: &Com, from: f64, to: f64) {
    let (g, wide) = (air(), to - from);
    let mut d = Dice(11);
    p.image(sky, rect(from as f32, 0.0, wide as f32, H as f32), 1.0);
    for i in 0..420 { // fibres in the paper
        let w = d.to(1.2, 0.4);
        let (a, b) = (from + d.one() * wide, d.one() * H);
        let q = (a + d.to(20.0, -20.0), b + d.to(9.0, -9.0), a + d.to(50.0, -50.0), b + d.to(16.0, -16.0));
        let mut f = Path::default();
        f.go(a, b).bow(q.0, q.1, q.2, q.3);
        p.line(&f.l[0], w as f32, if i % 3 > 0 { rgb(183, 159, 115, 0.22) } else { rgb(255, 248, 230, 0.22) });
    }
    if night() { // drops of white ink for stars, and the sun shines
        for _ in 0..(230.0 * wide / 1600.0) as usize { let q = d.one(); round(p, from + d.one() * wide, d.one() * 520.0, 0.5 + q * q * q * 1.5, crate::stage::rgb(236, 230, 214, 0.15 + 0.6 * q * q)) }
        glow(p, 800.0, 275.0, 330.0, crate::stage::rgb(214, 54, 42, 1.0), 0.42);
    }
    sun(p, &mut d, 800.0, 275.0);
    let hill = |d: &mut Dice, base: f64, amp: f64, f: f64, sh: &dyn Fn(f64) -> f64, al: f64, off: f64| {
        let mut l: Vec<(f64, f64)> = vec![];
        let mut i = (from / 3.0).floor() * 3.0;
        while i <= to + 3.0 { let n = 1.0 - (g.fbm(i * f + off, off, 6) * 2.0 - 1.0).abs(); l.push((i, base - amp * n.powf(2.1) * sh(i / 1600.0))); i += 3.0 }
        let mut o = Path::default();
        o.go(from, H);
        for q in &l { o.to(q.0, q.1); }
        o.to(to + 3.0, H);
        p.polys(&o.l, (0.0, (base - amp) as f32), (0.0, base as f32 + 30.0), &if night() { [(0.0, crate::stage::rgb(92, 100, 122, al)), (0.55, crate::stage::rgb(50, 55, 72, al * 0.7)), (1.0, crate::stage::rgb(30, 33, 45, 0.0))] } else { [(0.0, rgb(38, 36, 38, al)), (0.55, rgb(70, 66, 64, al * 0.55)), (1.0, rgb(90, 84, 78, 0.0))] });
        p.inside(&o.l, || for _ in 0..(900.0 * wide / 1600.0) as usize {
            let q = l[(d.one() * (l.len() - 2) as f64) as usize];
            let h = base - q.1;
            if h < 40.0 { continue; }
            let e = d.one();
            let (a, b) = (q.0 + d.to(20.0, -20.0), q.1 + h * e * 0.75);
            let (s, w) = (al * d.to(0.34, 0.05) * (1.0 - e), d.to(5.0, 0.8));
            let t = (a + d.to(26.0, -26.0), b + d.to(24.0, 6.0), a + d.to(44.0, -44.0), b + d.to(60.0, 20.0));
            let mut f = Path::default();
            f.go(a, b).bow(t.0, t.1, t.2, t.3);
            p.line(&f.l[0], w as f32, rgb(24, 22, 24, s));
        });
        for i in 1..l.len() { // the ridge, thick and thin
            let h = base - l[i].1;
            if h < 30.0 { continue; }
            let i0 = l[i].0 / 3.0;
            p.line(&[[l[i - 1].0 as f32, l[i - 1].1 as f32], [l[i].0 as f32, l[i].1 as f32]], 1.0 + 5.0 * g.at(i0 * 0.05, off + 4.0) as f32, rgb(22, 20, 22, al * clamp(h / amp * 1.3) * (0.35 + 0.65 * g.at(i0 * 0.09, off))));
        }
    };
    let bell = |u: f64, at: f64, w: f64| (-((u - at) / w).powi(2)).exp();
    hill(&mut d, 600.0, 400.0, 0.0042, &|u| 0.3 + 0.62 * bell(u, 0.31, 0.1), 0.42, 3.3);
    mist(p, &mut d, from, wide, 560.0, 0.8);
    hill(&mut d, 660.0, 430.0, 0.0054, &|u| 0.2 + 0.9 * bell(u, 0.64, 0.13), 0.66, 14.2);
    mist(p, &mut d, from, wide, 640.0, 0.95);
    hill(&mut d, 735.0, 330.0, 0.0072, &|u| 0.1 + bell(u, 0.96, 0.17) + 0.5 * bell(u, 0.05, 0.13), 0.95, 27.7);
    mist(p, &mut d, from, wide, 725.0, 0.7);
    for i in 0..34 { // the river
        let (b, a) = (752.0 + i as f64 * 4.4, from - 60.0 + d.one() * (wide - 40.0));
        let (al, w) = (d.to(0.32, 0.06), d.to(2.6, 0.6));
        let q = (b + d.to(5.0, -5.0), a + d.to(330.0, 120.0), b + d.to(3.0, -3.0));
        let mut f = Path::default();
        f.go(a, b).bow(a + 120.0, q.0, q.1, q.2);
        p.line(&f.l[0], w as f32, rgb(60, 58, 60, al));
    }
    for i in 0..14 { let x = 800.0 - d.to(100.0, 40.0); p.fill(rect(x as f32, 752.0 + i as f32 * 8.0, d.to(190.0, 90.0) as f32, 2.4), 0.0, rgb(187, 47, 40, 0.13)) }
    let (mut fl, mut d) = (vec![], Dice(1232455066)); // this branch was chosen: the same one on every screen
    p.shift((to - 1600.0).max(0.0) as f32, || { // from the right edge of the screen
        branch(p, &mut d, &mut fl, 1640.0, 330.0, 215.0, 2.95, 32.0);
        for (a, b) in &fl {
            if d.one() > 0.2 { continue; }
            let (r, o) = (d.to(9.5, 5.0), d.to(TAU, 0.0));
            let c = if d.one() > 0.4 { rgb(206, 86, 82, 0.9) } else { rgb(232, 148, 138, 0.92) };
            flower(p, *a, *b, r, o, c);
        }
    });
}
#[allow(clippy::too_many_arguments)]
/// Its middle is x, y
pub unsafe fn sun(p: &Pen, d: &mut Dice, x: f64, y: f64) {
    // the sun, 375 wide, with the dry marks of the brush
    let (z, sx, sy) = (1.25, x - 187.5, y - 187.5);
    let g = air();
    let mut f = Path::default();
    for a in 0..=80 { let (s, k) = (a as f64 / 80.0 * TAU).sin_cos(); let r = 112.0 + 2.4 * (g.fbm(k * 4.0 + 5.0, s * 4.0 + 5.0, 5) - 0.5); let (x, y) = (sx + z * (150.0 + r * k), sy + z * (150.0 + r * s)); if a == 0 { f.go(x, y); } else { f.to(x, y); } }
    one(p, &f, RED);
    p.inside(&f.l, || for _ in 0..150 {
        let (al, w) = (d.to(0.45, 0.05), d.to(2.4, 0.4));
        let (b, a) = (d.to(262.0, 120.0), d.to(200.0, 20.0));
        let q = (b + d.to(5.0, -5.0), a + d.to(140.0, 40.0), b + d.to(5.0, -5.0));
        let mut f = Path::default();
        f.go(sx + z * a, sy + z * b).bow(sx + z * (a + 50.0), sy + z * q.0, sx + z * q.1, sy + z * q.2);
        p.line(&f.l[0], (w * z) as f32, rgb(238, 226, 200, al));
    });
}
unsafe fn branch(p: &Pen, d: &mut Dice, fl: &mut Vec<(f64, f64)>, a: f64, b: f64, l: f64, an: f64, w: f64) {
    if l < 13.0 { return; }
    let (mut x, mut y) = (a, b);
    for i in 0..5 {
        let (s, c) = (an + d.to(0.4, -0.4)).sin_cos();
        let (u, v) = (x + c * l / 5.0, y + s * l / 5.0);
        let t = w * (1.0 - i as f64 / 5.0 * 0.35) * d.to(1.15, 0.8);
        p.line(&[[x as f32, y as f32], [u as f32, v as f32]], t as f32, black());
        for (x, y) in [(x, y), (u, v)] { round(p, x, y, t / 2.0, black()) }
        (x, y) = (u, v);
        if w < 9.0 && d.one() > 0.35 { let q = d.to(9.0, -9.0); fl.push((x + q, y + d.to(9.0, -9.0))) }
    }
    let (l1, a1) = (l * d.to(0.8, 0.62), an + d.to(0.62, 0.15));
    branch(p, d, fl, x, y, l1, a1, w * 0.62);
    let (l2, a2) = (l * d.to(0.8, 0.55), an - d.to(0.62, 0.15));
    branch(p, d, fl, x, y, l2, a2, w * 0.58);
    if d.one() > 0.5 { let a3 = an + d.to(1.1, -1.1); branch(p, d, fl, x, y, l * 0.5, a3, w * 0.4) }
}

// ---------------------------------------------------------------- the cranes
/// How many pictures one beat of the wings has, and how many strengths of it (gliding ... beating hard)
const BEAT: usize = 30;
const DEEP: usize = 7;
const BIG: f64 = 1.3;
const BX: f64 = 46.0; // the middle of a bird in its picture
const BY: f64 = 62.0;
unsafe fn crane(p: &Pen, f: f64, deep: f64) {
    let (a, w) = (0.13 + 0.87 * deep, f + 0.38 * f.sin());
    let a1 = 0.2 + 0.98 * a * w.sin();
    let a2 = 0.16 + 0.55 * a1 + 1.02 * a * (w - 1.05).sin();
    let (k, cr) = (if night() { crate::stage::rgb(104, 110, 128, 1.0) } else { crate::stage::rgb(31, 28, 29, 1.0) }, crate::stage::rgb(248, 241, 223, 1.0));
    let (lift, nk, lg) = (2.8 * a * w.cos(), 1.2 * a * (w + 0.8).sin(), 1.6 * a * (w - 1.6).sin());
    let (sn, cs) = (-0.05 - 0.035 * a * w.cos() + (1.0 - a) * 0.03).sin_cos();
    let put = |f: &Path| Path { l: f.l.iter().map(|l| l.iter().map(|q| { let (x, y) = (q[0] as f64, q[1] as f64); [(BX + x * cs - y * sn) as f32, (BY + lift + x * sn + y * cs) as f32] }).collect()).collect() };
    let fill = |f: &Path, c: Color| one(p, &put(f), c);
    let line = |f: &Path, w: f32, c: Color| for l in &put(f).l { p.line(l, w, c) };
    let wing = |ox: f64, sh: f64, far: bool| {
        let ((s1, c1), (s2, c2)) = ((a1 * sh).sin_cos(), (a2 * sh).sin_cos());
        let (l, t) = ((11.0 + ox, -3.0), (-10.0 + ox, 0.0));
        let (wl, wt) = ((7.0 + ox - 2.0 * c1, -4.0 - 23.0 * s1), (-13.0 + ox - 3.0 * c1, -1.0 - 19.0 * s1));
        let (tip, end) = ((wl.0 - 13.0 - 8.0 * c2, wl.1 - 29.0 * s2), (wt.0 - 10.0 * c2 - 2.0, wt.1 - 8.0 * s2));
        let dark = if far { crate::stage::rgb(74, 69, 67, 1.0) } else { k };
        for i in (0..8).rev() {
            let q = i as f64 / 7.0;
            let (bx, by) = (wl.0 + (wt.0 - wl.0) * q * 0.9, wl.1 + (wt.1 - wl.1) * q * 0.9);
            let (ex, ey) = (tip.0 + (end.0 - tip.0) * q.powf(0.8), tip.1 + (end.1 - tip.1) * q.powf(1.25));
            let (dx, dy) = (ex - bx, ey - by);
            let n = dx.hypot(dy).max(0.01);
            let (nx, ny) = (-dy / n * 2.5, dx / n * 2.5);
            let (mx, my) = (bx + dx * 0.55 + if s2 > 0.0 { 3.0 } else { -1.0 }, by + dy * 0.55 - 2.2 * c2);
            let mut f = Path::default();
            f.go(bx + nx, by + ny).bow(mx + nx * 1.2, my + ny * 1.2, ex, ey).bow(mx - nx * 1.2, my - ny * 1.2, bx - nx, by - ny);
            fill(&f, dark);
        }
        for i in 0..5 {
            let q = i as f64 / 4.0;
            let (bx, by) = (wt.0 + (t.0 - wt.0) * q, wt.1 + (t.1 - wt.1) * q);
            let mut f = Path::default();
            f.go(bx + 5.0, by - 2.4).bow(bx - 4.0, by - 1.5, bx - 9.0 + q * 3.0, by + 2.5).bow(bx - 3.0, by + 3.4, bx + 5.0, by + 2.2);
            fill(&f, dark);
        }
        let mut f = Path::default();
        f.go(l.0, l.1).bow((l.0 + wl.0) / 2.0 + 4.0, (l.1 + wl.1) / 2.0 - 2.0, wl.0, wl.1).bow(wl.0 - 6.0, wl.1 - 1.5 * c1 + 0.5, wt.0, wt.1).bow((wt.0 + t.0) / 2.0 - 2.0, (wt.1 + t.1) / 2.0 + 1.5, t.0, t.1).to(l.0, l.1);
        fill(&f, if far { crate::stage::rgb(217, 206, 180, 1.0) } else { cr });
        line(&f, 1.15, dark);
        for i in 1..4 { let q = i as f64 / 4.0; let mut f = Path::default(); f.go(l.0 + (t.0 - l.0) * q, l.1 + (t.1 - l.1) * q).to(wl.0 + (wt.0 - wl.0) * q, wl.1 + (wt.1 - wl.1) * q); line(&f, 0.7, crate::stage::rgb(60, 54, 52, 0.35)) }
    };
    wing(4.5, 0.93, true);
    let mut f = Path::default();
    f.go(-13.0, 1.0).bow(-25.0, 2.0 + lg * 0.4, -41.0, 3.0 + lg).go(-13.0, 2.0).bow(-24.0, 4.0 + lg * 0.4, -39.0, 5.5 + lg * 1.1);
    line(&f, 1.4, k);
    let mut f = Path::default();
    f.go(-10.0, -3.0).bow(-20.0, -3.0, -24.0, 2.0 + lg * 0.3).bow(-16.0, 5.0, -8.0, 3.0);
    fill(&f, k);
    let mut f = Path::default();
    f.go(-17.0, 1.0).bow(-4.0, -8.0, 9.0, -4.0).bow(19.0, -3.0 + nk * 0.4, 29.0, -7.0 + nk).to(31.0, -4.0 + nk).bow(20.0, 2.0 + nk * 0.4, 9.0, 4.0).bow(-5.0, 8.0, -17.0, 1.0);
    fill(&f, cr);
    line(&f, 1.15, k);
    let mut f = Path::default();
    f.go(15.0, -0.8 + nk * 0.3).bow(22.0, -2.0 + nk * 0.6, 29.0, -5.0 + nk);
    line(&f, 2.7, k);
    let head = Path { l: vec![egg(31.0, -6.0 + nk, 3.6, 2.7, -0.2)] };
    fill(&head, cr);
    line(&head, 1.0, k);
    fill(&Path { l: vec![egg(31.5, -8.0 + nk, 2.6, 1.4, 0.1)] }, crate::stage::rgb(194, 47, 40, 1.0));
    let mut f = Path::default();
    f.go(34.0, -7.4 + nk).to(44.0, -5.0 + nk).to(34.0, -4.6 + nk);
    fill(&f, k);
    wing(0.0, 1.0, false);
}
unsafe fn boat(p: &Pen) { // its corner is 610, 704 of the sheet
    let o = |f: &mut Path| for l in &mut f.l { for q in l { q[0] -= 610.0; q[1] -= 704.0 } };
    let k = rgb(29, 27, 28, 1.0);
    let mut f = Path::default();
    f.go(620.0, 776.0).bow(690.0, 802.0, 782.0, 770.0).bow(740.0, 798.0, 690.0, 797.0).bow(645.0, 797.0, 620.0, 776.0).go(702.0, 752.0).to(726.0, 734.0).to(750.0, 752.0);
    o(&mut f);
    one(p, &f, k);
    for (w, mut f) in [(4.0, { let mut f = Path::default(); f.go(722.0, 786.0).bow(718.0, 762.0, 726.0, 752.0); f }), (1.6, { let mut f = Path::default(); f.go(728.0, 764.0).to(796.0, 712.0).to(800.0, 776.0); f })] { o(&mut f); p.line(&f.l[0], w, k) }
}
unsafe fn lantern(p: &Pen, on: bool) { // its middle is 30, 34
    let (c, c2) = if on { (rgb(222, 58, 40, 1.0), rgb(255, 176, 84, 1.0)) } else { (rgb(176, 164, 142, 1.0), rgb(140, 128, 110, 1.0)) };
    let (x, y) = (30.0, 34.0);
    let mut f = Path::default();
    f.go(x - 10.0, y - 18.0).bow(x - 23.0, y, x - 10.0, y + 18.0).to(x + 10.0, y + 18.0).bow(x + 23.0, y, x + 10.0, y - 18.0);
    p.polys(&f.l, (0.0, 16.0), (0.0, 52.0), &[(0.0, c), (0.75, c2), (1.0, c)]);
    for v in [-9.0f64, 0.0, 9.0] { let q = 15.0 - v.abs() * 0.12; let mut f = Path::default(); f.go(x - q, y + v).bow(x, y + v + 4.0, x + q, y + v); p.line(&f.l[0], 1.2, BLACK.a(0.8)) }
    p.fill(rect(19.0, 13.0, 22.0, 4.0), 0.0, black());
    p.fill(rect(19.0, 51.0, 22.0, 4.0), 0.0, black());
    p.fill(rect(29.2, 6.0, 1.6, 7.0), 0.0, black());
    if on { p.fill(rect(29.2, 55.0, 1.6, 15.0), 0.0, RED) }
}

// ---------------------------------------------------------------- the scene
struct Lamp { label: Visual, broad: f64, name: String, v: Visual, off: Visual, on: Visual, light: Visual, below: Visual, ring: Visual, up: f64, a: f64, there: bool, done: bool }
struct Leaf { v: Visual, x: f64, y: f64, s: f64, p: f64, look: usize }
/// Rain or snow: three sheets that repeat
struct Fall { tint: Visual, l: Vec<(Vec<Visual>, f64)>, kind: u8 }
pub struct Ink { k: f64, from: f64, wide: f64, pic: Visual, pic_of: String, dial: Visual, key: String, bloom: Visual, bloom_at: usize, fog: [Visual; 2], boat: Visual, under: Visual, waves: [Visual; 2], birds: Vec<Visual>, wings: Vec<Option<Com>>, lamps: Vec<Lamp>, threads: Vec<Visual>, leaves: Vec<Leaf>, bits: Vec<Com>, sky: Visual, fall: Option<Fall>, dice: Dice, fresh: bool }
const LAMPS: [(f64, f64, f64, f64); 7] = [(325.0, 762.0, 65.0, 550.0), (445.0, 822.0, 25.0, 470.0), (555.0, 762.0, -5.0, 280.0), (845.0, 830.0, -125.0, 269.0), (950.0, 762.0, -10.0, 205.0), (1085.0, 822.0, 0.0, 385.0), (1205.0, 762.0, -65.0, 520.0)]; // on the water, then how far it flies
const FLOCK: [(f64, f64, f64, f64); 5] = [(-64.0, -52.0, 0.72, 2.6), (-196.0, -26.0, 0.78, 1.2), (-312.0, 20.0, 0.84, 3.9), (-118.0, 46.0, 1.02, 0.7), (0.0, 0.0, BIG, 0.0)];
const TILE: f64 = 800.0;
impl Ink {
    pub unsafe fn new(g: &Gfx, root: &Visual, w: f32, h: f32, look: &Look, tasks: &[bool]) -> Ink {
        let k = h as f64 / H;
        let wide = w as f64 / k;
        let from = 800.0 - wide / 2.0;
        let u = k as f32;
        set_night(look.more == 1);
        let dark = night();
        let v = |o: &Visual, fade: bool| { let mut v = g.visual(); if fade { g.fade(&mut v) } o.add(&v); v };
        let back = v(root, false);
        if let Some(sky) = g.bitmap(&paper_pix((wide * 0.5) as u32, 450, from, from + wide)) { g.paint(&back, wide as f32, H as f32, u, |p| p.shift(-from as f32, || paint(p, &sky, from, from + wide))) }
        let (pic, dial, bloom) = (v(root, false), v(root, false), v(root, false));
        g.paint(&bloom, 44.0, 44.0, u, |p| flower(p, 22.0, 22.0, 13.0, 0.0, RED));
        let gr = air();
        let fog = [v(root, true), v(root, true)];
        if let Some(b) = g.bitmap(&dots(400, 55, |u, v| (if dark { [74.0, 82.0, 106.0] } else { [246.0, 238.0, 218.0] }, clamp((gr.fbm(u * 6.0 + 2.0, v * 1.8 + 3.0, 6) - 0.4) * 3.2) * (PI * v).sin() * (PI * u).sin() * 215.0 / 255.0))) {
            let s = g.sheet(800.0, 110.0, 1.0, |p| p.image(&b, rect(0.0, 0.0, 800.0, 110.0), 1.0));
            for (f, (w, h)) in fog.iter().zip([(1330.0, 190.0), (2080.0, 150.0)]) { f.show(&s); f.opacity(0.8); f.scale((w * wide / 1600.0 * k / 800.0) as f32, (h * k / 110.0) as f32) }
        }
        let (under, ship) = (v(root, true), v(root, false));
        let s = g.sheet(200.0, 100.0, u, |p| boat(p));
        under.show(&s);
        under.opacity(0.13);
        under.scale(1.0, -1.0);
        ship.show(&s);
        let waves = [v(root, true), v(root, true)];
        let s = g.sheet(56.0, 16.0, u, |p| p.line(&egg(28.0, 8.0, 26.0, 6.5, 0.0), 1.2, rgb(50, 48, 50, 0.35)));
        for w in &waves { w.show(&s) }
        let birds = FLOCK.iter().map(|_| v(root, false)).collect();
        let (off, on) = (g.sheet(60.0, 72.0, u, |p| lantern(p, false)), g.sheet(60.0, 72.0, u, |p| lantern(p, true)));
        let light = g.sheet(148.0, 148.0, u, |p| glow(p, 74.0, 74.0, 74.0, rgb(255, 150, 70, 1.0), 0.55));
        let below = g.sheet(92.0, 92.0, u, |p| glow(p, 46.0, 46.0, 46.0, rgb(232, 110, 60, 1.0), 0.3));
        let ring = g.sheet(52.0, 12.0, u, |p| p.line(&egg(26.0, 6.0, 24.0, 4.0, 0.0), 1.2, rgb(50, 48, 50, 0.4)));
        // a red thread from each lit lantern to the next
        let cord = g.sheet(200.0, 34.0, u, |p| { let mut f = Path::default(); f.go(0.0, 4.0).bow(100.0, 48.0, 200.0, 4.0); p.line(&f.l[0], 1.8, red()) });
        let threads = (1..LAMPS.len()).map(|_| { let s = v(root, true); s.show(&cord); s.opacity(0.0); s }).collect();
        let lamps = LAMPS.iter().map(|_| {
            let (r, b, l, h) = (v(root, true), v(root, true), v(root, true), v(root, false));
            let (o, i) = (v(&h, true), v(&h, true));
            r.show(&ring); b.show(&below); l.show(&light); o.show(&off); i.show(&on);
            Lamp { label: v(root, false), broad: 0.0, name: "\0".into(), v: h, off: o, on: i, light: l, below: b, ring: r, up: 0.0, a: 0.0, there: false, done: false }
        }).collect();
        let sky = v(root, false);
        // a petal in 16 directions, lying more or less flat
        let bits = (0..80).map(|i| g.sheet(20.0, 20.0, u, |p| one(p, &Path { l: vec![egg(10.0, 10.0, 8.0, 5.0 * (0.2 + 0.18 * (i % 5) as f64), (i / 5) as f64 / 16.0 * PI)] }, rgb(210, 96, 90, 0.88)))).collect();
        let mut dice = Dice(4242);
        let leaves = (0..(46.0 * wide / 1600.0) as usize).map(|_| Leaf { v: v(root, false), x: from + dice.one() * wide, y: dice.one() * H, s: dice.to(1.0, 0.4), p: dice.to(TAU, 0.0), look: 99 }).collect();
        let mut e = Ink { k, from, wide, pic, pic_of: String::new(), dial, key: String::new(), bloom, bloom_at: 0, fog, boat: ship, under, waves, birds, wings: (0..BEAT * DEEP).map(|_| None).collect(), lamps, threads, leaves, bits, sky, fall: None, dice, fresh: true };
        e.turn(g, look, tasks);
        for l in &mut e.lamps { (l.a, l.up) = if l.done { (1.0, 1.0) } else { (0.0, 0.0) } }
        e.step(g, 40.0, 0.0, look);
        e
    }
    fn at(&self, v: &Visual, x: f64, y: f64) { unsafe { v.at(((x - self.from) * self.k) as f32, (y * self.k) as f32) } }
    fn away(v: &Visual) { unsafe { v.at(-19000.0, 0.0) } }
    /// The minute as one stroke of a brush, the hours as flowers
    unsafe fn clock(&mut self, g: &Gfx, t: f64) {
        let mut d: windows_sys::Win32::Foundation::SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        let h = if d.wHour % 12 == 0 { 12 } else { d.wHour as usize % 12 };
        let key = format!("{h} {} {}", d.wMinute, d.wSecond / 15);
        if self.key != key {
            self.key = key;
            let m = (d.wMinute as f64 + d.wSecond as f64 / 60.0) / 60.0;
            g.paint(&self.dial, 460.0, 460.0, self.k as f32, |p| dial(p, h, m, false));
            self.at(&self.dial, 570.0, 45.0);
            self.bloom_at = h;
        }
        let (s, k) = (self.bloom_at as f64 / 12.0 * TAU - FRAC_PI_2).sin_cos();
        let c = (22.0 * self.k) as f32;
        self.bloom.turn(1.0 + (t * 2.0).sin() as f32 * 0.077, self.bloom_at as f32, c, c);
        self.at(&self.bloom, 800.0 + 202.0 * k - 22.0, 275.0 + 202.0 * s - 22.0);
    }
    /// Rain (1) or snow (2) over everything
    unsafe fn weather(&mut self, g: &Gfx, kind: u8) {
        if self.fall.as_ref().map_or(0, |f| f.kind) == kind { return; }
        if let Some(f) = self.fall.take() { self.sky.remove(&f.tint); for v in f.l.iter().flat_map(|l| &l.0) { self.sky.remove(v) } }
        if kind == 0 { return; }
        let u = self.k as f32;
        let tint = g.visual();
        self.sky.add(&tint);
        tint.show(&g.sheet(8.0, 8.0, 1.0, |p| p.fill(rect(0.0, 0.0, 8.0, 8.0), 0.0, if night() { crate::stage::rgb(8, 10, 18, 0.24) } else if kind == 1 { rgb(74, 78, 88, 0.26) } else { rgb(222, 230, 240, 0.36) })));
        tint.scale((self.wide * 1.5 * self.k / 8.0) as f32, (H * 1.5 * self.k / 8.0) as f32);
        self.at(&tint, self.from - self.wide / 4.0, -H / 4.0);
        let mut d = Dice(909);
        let l = [0.7, 0.92, 1.14].map(|s| {
            let sheet = g.sheet(TILE as f32, H as f32, u, |p| for _ in 0..34 {
                let (x, y) = (d.one() * TILE, d.one() * H);
                for (a, b) in [(0.0, 0.0), (TILE, 0.0), (0.0, -H), (TILE, -H), (-TILE, 0.0)] { // goes on in the next one
                    if kind == 1 { p.line(&[[(x + a) as f32, (y + b) as f32], [(x + a - 9.0) as f32, (y + b + 42.0 * s) as f32]], 1.5, rgb(30, 34, 44, 0.42)) } else { round(p, x + a, y + b, 3.4 * s, crate::stage::rgb(255, 255, 255, 0.95)) }
                }
            });
            ((0..((self.wide / TILE).ceil() as usize + 1) * 2).map(|_| { let v = g.visual(); v.show(&sheet); self.sky.add(&v); v }).collect(), s)
        });
        self.fall = Some(Fall { tint, l: l.into(), kind });
    }
}
impl Scene for Ink {
    /// on: the birds, the lanterns, the boat, the mist, the petals. pick: rain, snow
    unsafe fn turn(&mut self, g: &Gfx, look: &Look, tasks: &[bool]) {
        set_night(look.more == 1);
        let names = names();
        for (i, l) in self.lamps.iter_mut().enumerate() {
            // nothing to do: four of them fly, without a name
            let q = if tasks.is_empty() { [1, 2, 4, 5].contains(&i).then_some(true) } else { tasks.get(i).copied() };
            let (name, done) = (names.get(i).cloned().unwrap_or_default(), q == Some(true));
            let new = l.name != name || l.done != done;
            (l.there, l.done, l.name) = (look.on[1] && q.is_some(), done, name);
            if !l.there || l.name.is_empty() { Self::away(&l.label); l.broad = 0.0 } else if new || l.broad == 0.0 { l.broad = crate::marks::label(g, &l.label, 2, &l.name, done, self.k as f32) }
            if !look.moves { (l.a, l.up) = if l.done { (1.0, 1.0) } else { (0.0, 0.0) } }
            if !l.there { for v in [&l.v, &l.light, &l.below, &l.ring] { Self::away(v) } }
        }
        if look.ring == 2 && self.pic_of != look.pic {
            self.pic_of = look.pic.clone();
            if let Some(b) = picture(std::path::Path::new(&look.pic)).and_then(|p| g.plain(&p)) { g.paint(&self.pic, 272.0, 272.0, self.k as f32, |p| p.image(&b, rect(0.0, 0.0, 272.0, 272.0), 1.0)) }
        }
        if look.ring == 2 && !look.pic.is_empty() { self.at(&self.pic, 664.0, 139.0) } else { Self::away(&self.pic) }
        self.key.clear();
        if look.ring != 1 { Self::away(&self.dial); Self::away(&self.bloom) }
        if !look.on[0] { for b in &self.birds { Self::away(b) } self.wings.iter_mut().for_each(|w| *w = None) }
        if !look.on[2] { for v in [&self.boat, &self.under, &self.waves[0], &self.waves[1]] { Self::away(v) } }
        if !look.on[3] { for f in &self.fog { Self::away(f) } }
        if !look.on[4] || look.pick > 0 { for l in &self.leaves { Self::away(&l.v) } }
        self.weather(g, look.pick);
        self.fresh = true;
    }
    unsafe fn step(&mut self, g: &Gfx, t: f64, dt: f32, look: &Look) {
        let t = if look.moves { t } else { 40.0 };
        if look.ring == 1 { self.clock(g, t) }
        if !look.moves && !self.fresh { return; }
        self.fresh = false;
        let (dt, w) = (dt as f64, self.wide / 1600.0);
        if look.on[3] {
            self.at(&self.fog[0], self.from - 300.0 * w + 90.0 * (t * 0.05).sin(), 470.0);
            self.at(&self.fog[1], self.from - 240.0 * w - 130.0 * (t * 0.04 + 2.0).sin(), 610.0);
        }
        if look.on[2] {
            let (bx, by) = (26.0 * (t * 0.09).sin(), 2.5 * (t * 0.9).sin());
            self.boat.turn(1.0, 0.018 * (t * 0.7).sin() as f32, (90.0 * self.k) as f32, (81.0 * self.k) as f32);
            self.at(&self.boat, 610.0 + bx, 704.0 + by);
            self.at(&self.under, 610.0 + bx, 888.0 - by);
            for (i, v) in self.waves.iter().enumerate() {
                let f = (t * 0.35 + i as f64 * 0.5).fract();
                let s = (4.0 + 22.0 * f) / 26.0;
                v.scale(s as f32, s as f32);
                v.opacity(1.0 - f as f32);
                self.at(v, 800.0 + bx - 28.0 * s, 778.0 - 8.0 * s);
            }
        }
        if look.on[0] {
            for (i, (dx, dy, z, ph)) in FLOCK.into_iter().enumerate() {
                let round = self.wide + 460.0;
                let d = t * 30.0 + 660.0 + dx + 26.0 * (t * 0.23 + ph * 1.7).sin();
                let (x, y) = (self.from + d.rem_euclid(round) - 230.0, 186.0 + dy + 15.0 * (t * 0.31 + ph).sin() + 7.0 * (t * 0.73 + ph * 2.1).sin());
                let g0 = clamp(0.62 + 1.5 * (t * 0.5 + ph * 1.9).sin());
                let deep = ((g0 * g0 * (3.0 - 2.0 * g0)) * (DEEP - 1) as f64).round() as usize;
                let beat = ((t * 5.6 + ph * 2.3) / TAU * BEAT as f64).round() as usize % BEAT;
                let n = deep * BEAT + beat;
                if self.wings[n].is_none() { self.wings[n] = Some(g.sheet(93.0, 108.0, (self.k * BIG) as f32, |p| crane(p, beat as f64 / BEAT as f64 * TAU, deep as f64 / (DEEP - 1) as f64))) }
                let b = &self.birds[i];
                if let Some(s) = &self.wings[n] { b.show(s) }
                b.scale((z / BIG) as f32, (z / BIG) as f32);
                self.at(b, x - BX * z, y - BY * z);
            }
        }
        let mut tops = [(0.0, 0.0, 0.0); LAMPS.len()];
        for i in 0..self.lamps.len() {
            let l = &mut self.lamps[i];
            if !l.there { continue; }
            l.a = clamp(l.a + if l.done { dt * 2.4 } else { -dt * 5.0 });
            l.up = clamp(l.up + if l.done { dt / 4.0 } else { -dt / 1.5 });
            let (s, on) = (l.up * l.up * (3.0 - 2.0 * l.up), l.a);
            let (x0, y0, fx, fy) = LAMPS[i];
            let n = i as f64;
            let (x, y) = (x0 + fx * s + 7.0 * (t * 0.6 + n * 2.0).sin() * (0.3 + s), y0 - fy * s + 3.0 * (t * 1.1 + n).sin());
            let l = &self.lamps[i];
            l.off.opacity(if on >= 1.0 { 0.0 } else { 1.0 });
            l.on.opacity(on as f32);
            l.v.turn(1.0, 0.05 * (t * 0.8 + n).sin() as f32, (30.0 * self.k) as f32, (34.0 * self.k) as f32);
            self.at(&l.v, x - 30.0, y - 34.0);
            l.light.opacity(on as f32);
            self.at(&l.light, x - 74.0, y - 74.0);
            l.below.opacity((on * (1.0 - s)) as f32);
            self.at(&l.below, x - 46.0, y0 + 18.0 - 46.0);
            if l.broad > 0.0 { self.at(&l.label, x - l.broad / 2.0, y + 33.0) }
            tops[i] = (x, y - 27.0, if l.done { clamp(s * 3.0 - 2.0) } else { 0.0 });
            l.ring.opacity((1.0 - s * 20.0).max(0.0) as f32);
            self.at(&l.ring, x - 26.0, y + 13.0);
        }
        for (i, v) in self.threads.iter().enumerate() {
            let (a, b) = (tops[i], tops[i + 1]);
            v.opacity((a.2.min(b.2) * 0.85) as f32);
            v.matrix([((b.0 - a.0) / 200.0) as f32, ((b.1 - a.1) / 200.0) as f32, 0.0, 1.0, ((a.0 - self.from) * self.k) as f32, ((a.1 - 4.0) * self.k) as f32]);
        }
        if look.on[4] && look.pick == 0 {
            for i in 0..self.leaves.len() {
                let l = &mut self.leaves[i];
                l.y += 32.0 * l.s * dt;
                l.x -= (26.0 + 18.0 * (t + l.p).sin()) * l.s * dt;
                if l.y > H + 10.0 || l.x < self.from - 12.0 { l.y = -10.0 - self.dice.to(60.0, 0.0); l.x = self.from + self.dice.one() * (self.wide + 300.0) }
                let flat = ((0.55 + 0.4 * (t * 1.6 + l.p).sin() - 0.2) / 0.18).round().clamp(0.0, 4.0) as usize;
                let n = ((t * 0.9 * l.s + l.p) / PI * 16.0).round() as usize % 16 * 5 + flat;
                if n != l.look { l.look = n; l.v.show(&self.bits[n]); l.v.scale(l.s as f32, l.s as f32) }
                let l = &self.leaves[i];
                self.at(&l.v, l.x - 10.0 * l.s, l.y - 10.0 * l.s);
            }
        }
        if let Some(f) = &self.fall {
            for (n, (l, s)) in f.l.iter().enumerate() {
                let (dx, dy) = if f.kind == 1 { (-230.0 * s * t, 1050.0 * s * t) } else { (18.0 * (t * 0.8 + n as f64 * 2.0).sin(), 52.0 * s * t) };
                let (ox, oy) = (dx.rem_euclid(TILE) - TILE, dy.rem_euclid(H) - H);
                for (i, v) in l.iter().enumerate() { self.at(v, self.from + ox + (i / 2) as f64 * TILE, oy + (i % 2) as f64 * H) }
            }
        }
    }
}

/// The clock around the sun, 460 wide
pub unsafe fn dial(p: &Pen, h: usize, m: f64, plain: bool) { // plain: dots in place of the flowers
    let gr = air();
    let c = 230.0;
    let r = 169.0;
    p.ring(c as f32, c as f32, r as f32, 2.0, 1.0, black().a(0.14));
    let n = ((150.0 * m) as usize).max(6);
    let mut f = Path::default();
    for (i, s) in (0..=n).map(|i| (i, 1.0)).chain((0..=n).rev().map(|i| (i, -1.0))) {
        let q = i as f64 / n as f64;
        let w = (5.5 + 7.0 * gr.at(i as f64 * 0.045, 3.0) + 5.0 * (-q * 9.0).exp()) * (1.0 - 0.45 * q) * (0.35 + q * 14.0).min(1.0);
        let r = r + s * w + 2.0 * (gr.at(i as f64 * 0.12, s + 7.0) - 0.5);
        let (sn, cs) = (q * m * TAU - FRAC_PI_2).sin_cos();
        if f.l.is_empty() { f.go(c + r * cs, c + r * sn); } else { f.to(c + r * cs, c + r * sn); }
    }
    one(p, &f, rgb(29, 26, 27, 0.94));
    for i in 0..5 { // where the brush runs dry
        let a1 = m * TAU - FRAC_PI_2;
        let a0 = a1 - (m * TAU * 0.6).min(0.25 + gr.at(i as f64 * 3.0, 1.0) * 1.1);
        let r = r - 6.0 + i as f64 * 3.0;
        let l: Vec<[f32; 2]> = (0..=24).map(|j| { let (s, k) = (a0 + (a1 - a0) * j as f64 / 24.0).sin_cos(); [(c + r * k) as f32, (c + r * s) as f32] }).collect();
        p.line(&l, 1.3, rgb(243, 234, 212, 0.6));
    }
    for i in 1..=12usize {
        let (s, k) = (i as f64 / 12.0 * TAU - FRAC_PI_2).sin_cos();
        let (x, y) = (c + 202.0 * k, c + 202.0 * s);
        if plain && i <= h { round(p, x, y, if i == h { 8.0 } else { 5.0 }, RED) } else if i < h { flower(p, x, y, 8.5, i as f64, rgb(214, 98, 92, 0.95)) } else if i > h { round(p, x, y, if i % 3 == 0 { 4.5 } else { 3.0 }, rgb(43, 39, 41, 1.0)) }
    }
}
/// The flower of this hour, on the same sheet as dial()
pub unsafe fn bloom(p: &Pen, h: usize) { let (s, k) = (h as f64 / 12.0 * TAU - FRAC_PI_2).sin_cos(); flower(p, 230.0 + 202.0 * k, 230.0 + 202.0 * s, 13.0, 0.0, RED) }
// ---------------------------------------------------------------- your picture in the sun, as a print of ink
pub fn picture(f: &std::path::Path) -> Option<Pix> {
    let (l, a, z) = crate::tone::figure(&unsafe { pixels(f, 700, 700) }?, 1.0);
    let g = air();
    let n = z as i64;
    Some(dots(z as u32, z as u32, |u, v| {
        let (i, j) = ((u * z as f64).round() as i64, (v * z as f64).round() as i64);
        let q = (j * n + i) as usize;
        let r = (u * 2.0 - 1.0).hypot(v * 2.0 - 1.0) + 0.05 * (g.fbm(u * 9.0, v * 9.0, 3) - 0.5);
        if r > 0.985 || !a.get(q).copied().unwrap_or(false) { return ([0.0; 3], 0.0); }
        let s = clamp(l[q] as f64 * 1.08 + (g.fbm(u * 8.0 + 4.0, v * 8.0, 4) - 0.5) * 0.16 + (g.fbm(u * 70.0, v * 18.0, 2) - 0.5) * 0.07);
        let s = 0.42 * s + 0.58 * (s * 4.0).round() / 4.0;
        let at = |i: i64, j: i64| l[(j * n + i) as usize] as f64;
        let ed = if i > 2 && i < n - 3 && j > 2 && j < n - 3 { clamp(((at(i + 2, j) - at(i - 2, j)).abs() + (at(i, j + 2) - at(i, j - 2)).abs() - 0.13) * 2.6) } else { 0.0 };
        (mix(mix([34.0, 30.0, 33.0], [249.0, 241.0, 222.0], s.powf(0.62)), [24.0, 21.0, 23.0], ed * 0.75), clamp((0.985 - r) * 60.0))
    }))
}
