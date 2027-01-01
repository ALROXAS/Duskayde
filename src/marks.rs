//! Your tasks in the sky of a theme, each with its name, as the stars of GALAXY: small eclipses (EMBER), flowers of glass (STAINED), stars on a string (UPROAR).
//! Done = it wakes up, and joins the next one that is done. The lanterns of INK are its own, only their labels are made here.
use crate::{gfx::*, ink::{one, round}, stage::*};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub const COUNT: usize = 7;
const SIDE: f64 = 120.0; // each picture; its middle is 60, 60
const M: f64 = SIDE / 2.0;
/// Where they stand on the sheet of 1600 x 900: beside the clock, and clear of the places where the boxes begin
fn places(kind: u8) -> [(f64, f64); COUNT] {
    match kind {
        3 => [(450.0, 335.0), (400.0, 210.0), (560.0, 115.0), (1080.0, 115.0), (1240.0, 210.0), (1180.0, 335.0), (1300.0, 450.0)],
        4 => [(370.0, 440.0), (470.0, 320.0), (360.0, 200.0), (540.0, 90.0), (1240.0, 110.0), (1290.0, 250.0), (1250.0, 400.0)],
        _ => [(450.0, 350.0), (400.0, 225.0), (550.0, 115.0), (1090.0, 115.0), (1240.0, 225.0), (1170.0, 345.0), (1270.0, 460.0)],
    }
}
/// The name on a plate of the theme. Back comes how wide it is
pub unsafe fn label(g: &Gfx, v: &Visual, kind: u8, name: &str, done: bool, u: f32) -> f64 {
    let mut t: String = name.chars().take(22).collect();
    if name.chars().count() > 22 { t.push('\u{2026}') }
    if kind == 4 { t = t.to_uppercase() }
    let (face, z) = match kind { 2 => (crate::pixel::paper::FACE, 13.0), 3 => ("Palatino Linotype", 15.0), 4 => ("Impact", 15.0), _ => ("Georgia", 14.0) };
    let w = g.width_in(face, &t, z, false) as f64 + 28.0;
    g.paint(v, w as f32 + 12.0, 38.0, u, |p| {
        let r = rect(6.0, 6.0, w as f32, 26.0);
        let c = match kind {
            2 => {
                use crate::ink;
                p.fill(r, 0.0, ink::rgb(250, 243, 226, 0.93));
                p.fill(rect(3.0, 5.0, w as f32 + 6.0, 2.4), 1.2, ink::black());
                p.fill(rect(6.0, 31.4, w as f32 - 8.0, 1.6), 0.8, ink::black());
                if done { ink::red() } else { ink::black() }
            }
            3 => { p.fill(rect(5.0, 5.0, w as f32 + 2.0, 28.0), 9.0, rgb(150, 182, 255, 0.55)); p.fill(r, 8.0, rgb(12, 18, 66, 1.0)); if done { rgb(255, 226, 158, 1.0) } else { rgb(214, 224, 255, 1.0) } }
            4 => {
                use crate::uproar::{poly, BLACK, PAPER, RED};
                poly(p, &[5.0, 9.0, w + 8.0, 4.0, w + 4.0, 31.0, 8.0, 34.0], if done { RED } else { PAPER }, Some((BLACK, 2.2)));
                if done { PAPER } else { BLACK }
            }
            _ => { p.fill(rect(5.0, 5.0, w as f32 + 2.0, 28.0), 0.0, rgb(196, 154, 86, 0.6)); p.fill(r, 0.0, rgb(18, 11, 14, 1.0)); if done { rgb(255, 200, 118, 1.0) } else { rgb(226, 208, 176, 1.0) } }
        };
        p.edged(face, &t, rect(6.0, 5.0, w as f32, 26.0), z, false, c, Al::C, 0.0, c)
    });
    w + 12.0
}
unsafe fn petals(p: &Pen, n: usize, far: f64, c: impl Fn(usize) -> Color, edge: Color) {
    for i in 0..n {
        let (s, k) = (i as f64 / n as f64 * TAU - FRAC_PI_2).sin_cos();
        let at = |a: f64, b: f64| (M + a * k - b * s, M + a * s + b * k);
        let q = [at(5.0, 0.0), at(far * 0.45, far * 0.36), at(far, 0.0), at(far * 0.45, -far * 0.36)];
        let mut f = Path::default();
        f.go(q[0].0, q[0].1).bow(q[1].0, q[1].1, q[2].0, q[2].1).bow(q[3].0, q[3].1, q[0].0, q[0].1);
        one(p, &f, c(i));
        p.bent(&f.l[0], 1.6, edge);
    }
}
/// What it looks like: asleep, awake, and the two that turn behind it
unsafe fn sprites(g: &Gfx, kind: u8, i: usize, u: f32) -> [Com; 4] {
    let make = |f: &dyn Fn(&Pen)| g.sheet(SIDE as f32, SIDE as f32, u, |p| f(p));
    match kind {
        3 => {
            const GLASS: [(i32, i32, i32); 7] = [(255, 190, 84), (240, 96, 140), (92, 170, 255), (92, 222, 172), (178, 120, 255), (255, 142, 92), (110, 214, 240)];
            let (a, b) = (GLASS[i % 7], GLASS[(i + 3) % 7]);
            let lead = rgb(12, 12, 34, 1.0);
            let flower = |p: &Pen, on: bool| {
                let c = |q: (i32, i32, i32), l: f64| if on { rgb((q.0 as f64 * l) as i32, (q.1 as f64 * l) as i32, (q.2 as f64 * l) as i32, 0.96) } else { rgb(58 + q.0 / 8, 68 + q.1 / 8, 124 + q.2 / 10, 0.85) };
                petals(p, 7, 31.0, |i| c(a, if i % 2 > 0 { 0.82 } else { 1.0 }), lead);
                petals(p, 7, 17.0, |_| c(b, 1.0), lead);
                round(p, M, M, 6.5, lead);
                round(p, M, M, 5.0, if on { rgb(255, 246, 214, 1.0) } else { rgb(120, 134, 190, 1.0) });
            };
            let rays = |n: usize, far: f64, al: f64| make(&|p| for j in 0..n {
                let (s, c) = ((j as f64 + 0.5) / n as f64 * TAU).sin_cos();
                let l = [[(M + 20.0 * c - 3.0 * s) as f32, (M + 20.0 * s + 3.0 * c) as f32], [(M + far * c) as f32, (M + far * s) as f32], [(M + 20.0 * c + 3.0 * s) as f32, (M + 20.0 * s - 3.0 * c) as f32]].to_vec();
                p.polys(&[l], (0.0, 0.0), (0.0, 1.0), &[(0.0, rgb(255, 244, 214, al)), (1.0, rgb(255, 244, 214, al))]);
            });
            [make(&|p| flower(p, false)), make(&|p| flower(p, true)), rays(14, 50.0, 0.42), rays(7, 58.0, 0.3)]
        }
        4 => {
            use crate::uproar::{star, BLACK, PAPER, RED};
            let burst = make(&|p| { star(p, M, M, 47.0, 13, 0.66, 0.0, BLACK); star(p, M, M, 42.0, 13, 0.66, 0.0, PAPER) });
            let shade = make(&|_| {});
            let one = |on: bool| make(&|p| {
                star(p, M, M + 1.0, 32.0, 5, 0.48, 0.12, BLACK);
                star(p, M, M + 1.0, 28.0, 5, 0.48, 0.12, PAPER);
                star(p, M, M + 1.0, 21.5, 5, 0.48, 0.12, if on { RED } else { BLACK });
                round(p, M, M, 3.4, if on { BLACK } else { PAPER }); // the pin that holds the string
            });
            [one(false), one(true), burst, shade]
        }
        _ => {
            let gold = crate::ember::GOLD;
            let disc = |on: bool| make(&|p| {
                round(p, M, M, 19.5, if on { rgb(255, 214, 140, 1.0) } else { gold.a(0.75) });
                round(p, M, M, 17.6, rgb(13, 9, 12, 1.0));
                p.ring(M as f32, M as f32, 12.5, 1.0, 1.0, if on { rgb(255, 190, 110, 0.8) } else { gold.a(0.35) });
                crate::ember::gem(p, M, M, 5.0, Some(if on { rgb(255, 205, 122, 1.0) } else { rgb(44, 28, 26, 1.0) }), Some(gold));
            });
            // tongues of fire, each a little different
            let fire = |seed: u64, n: usize, c: Color| make(&|p| {
                let mut d = Dice(seed);
                for j in 0..n {
                    let a = (j as f64 + d.to(0.35, -0.35)) / n as f64 * TAU;
                    let (far, w) = (d.to(38.0, 25.0), d.to(0.2, 0.12));
                    let at = |a: f64, r: f64| { let (s, c) = a.sin_cos(); (M + r * c, M + r * s) };
                    let (q0, q1, tip, q2, q3) = (at(a - w, 16.0), at(a - w * 0.4, far * 0.75), at(a + 0.26, far), at(a + w * 1.3, far * 0.7), at(a + w, 16.0));
                    let mut f = Path::default();
                    f.go(q0.0, q0.1).bow(q1.0, q1.1, tip.0, tip.1).bow(q2.0, q2.1, q3.0, q3.1);
                    one(p, &f, c);
                }
            });
            [disc(false), disc(true), fire(77 + i as u64 * 31, 17, rgb(255, 106, 26, 0.85)), fire(501 + i as u64 * 17, 13, rgb(255, 196, 84, 0.9))]
        }
    }
}

struct Mark { halo: Visual, spin: [Visual; 2], off: Visual, on: Visual, label: Visual, wide: f64, a: f64, pop: f64, done: bool, there: bool, name: String }
struct Link { v: Visual, spark: Visual, m: (f64, f64) }
pub struct Marks { kind: u8, k: f64, from: f64, at: [(f64, f64); COUNT], l: Vec<Mark>, links: Vec<Link>, first: bool, fresh: bool }
unsafe fn away(v: &Visual) { v.matrix([1.0, 0.0, 0.0, 1.0, -19000.0, 0.0]) }
impl Marks {
    pub unsafe fn new(g: &Gfx, root: &Visual, k: f64, from: f64, kind: u8) -> Marks {
        let (u, at) = (k as f32, places(kind));
        let v = |fade: bool| { let mut v = g.visual(); if fade { g.fade(&mut v) } root.add(&v); away(&v); v };
        let c = if kind == 3 { [150.0, 190.0, 255.0] } else { [255.0, 140.0, 60.0] };
        let links = at.windows(2).map(|q| {
            let (a, b) = (q[0], q[1]);
            // over the clock in one high bow, the others nearly straight
            let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + if kind == 4 { 14.0 } else if b.0 - a.0 > 400.0 { -70.0 } else { 0.0 });
            let m = if kind == 4 { m } else { (m.0 + (b.1 - a.1) * 0.12, m.1) };
            let (x, y) = (a.0.min(b.0).min(m.0) - 12.0, a.1.min(b.1).min(m.1) - 12.0);
            let (x1, y1) = (a.0.max(b.0).max(m.0) + 12.0, a.1.max(b.1).max(m.1) + 12.0);
            let s = v(true);
            g.paint(&s, (x1 - x) as f32, (y1 - y) as f32, u, |p| {
                let mut f = Path::default();
                f.go(a.0 - x, a.1 - y).bow(m.0 - x, m.1 - y, b.0 - x, b.1 - y);
                let l: &[(f32, Color)] = &match kind { 4 => [(6.0, crate::uproar::BLACK), (3.0, crate::uproar::PAPER)], 3 => [(7.0, rgb(150, 190, 255, 0.16)), (1.8, rgb(226, 236, 255, 0.85))], _ => [(7.0, rgb(255, 120, 40, 0.18)), (1.6, rgb(255, 188, 104, 0.85))] };
                for (w, c) in l { p.line(&f.l[0], *w, *c) }
            });
            s.opacity(0.0);
            s.matrix([1.0, 0.0, 0.0, 1.0, ((x - from) * k) as f32, (y * k) as f32]);
            let spark = v(true);
            if kind != 4 { spark.show(&lamp(g, 28.0 * k, [255.0, 226.0, 180.0], 0.9)) }
            Link { v: s, spark, m }
        }).collect();
        let l = (0..COUNT).map(|i| {
            let halo = v(true);
            if kind != 4 { halo.show(&lamp(g, 170.0 * k, c, if kind == 3 { 0.55 } else { 0.75 })) }
            let s = sprites(g, kind, i, u);
            let m = Mark { halo, spin: [v(true), v(true)], off: v(true), on: v(true), label: v(false), wide: 0.0, a: 0.0, pop: 0.0, done: false, there: false, name: "\0".into() };
            for (v, s) in [&m.off, &m.on, &m.spin[0], &m.spin[1]].into_iter().zip(&s) { v.show(s) }
            m
        }).collect();
        Marks { kind, k, from, at, l, links, first: true, fresh: true }
    }
    pub unsafe fn turn(&mut self, g: &Gfx, on: bool, moves: bool, tasks: &[bool]) {
        let names = names();
        for (i, m) in self.l.iter_mut().enumerate() {
            let there = on && i < tasks.len();
            let (name, done) = (names.get(i).cloned().unwrap_or_default(), tasks.get(i) == Some(&true));
            let same = m.name == name;
            if there && m.there && same && done && !m.done && !self.first && moves { m.pop = 0.001 } // finished just now
            if self.first || !moves || !same { m.a = done as u8 as f64 }
            let new = !same || m.done != done || m.there != there;
            (m.there, m.done, m.name) = (there, done, name);
            if !new { continue; }
            if there { m.wide = label(g, &m.label, self.kind, &m.name, done, self.k as f32) } else { for v in [&m.halo, &m.spin[0], &m.spin[1], &m.off, &m.on, &m.label] { away(v) } }
        }
        self.first = false;
        self.fresh = true;
    }
    pub unsafe fn step(&mut self, t: f64, dt: f64, still: bool) {
        if still && !self.fresh { return; }
        self.fresh = false;
        let k = self.k;
        let m = (M * k, M * k);
        for (i, q) in self.l.iter_mut().enumerate() {
            if !q.there { continue; }
            let want = q.done as u8 as f64;
            q.a = if still { want } else { q.a + (want - q.a) * (dt * 4.0).min(1.0) };
            if q.pop > 0.0 { q.pop += dt / 0.7; if q.pop >= 1.0 { q.pop = 0.0 } }
            let (n, o) = (i as f64, q.a);
            let kick = 0.55 * (PI * q.pop).sin();
            let (x, y) = ((self.at[i].0 - self.from) * k, (self.at[i].1 + 3.0 * (t * 0.7 + n * 1.9).sin()) * k);
            let beat = 1.0 + 0.05 * (t * 2.2 + n * 2.0).sin();
            // cut-out paper jumps, glass and fire glide
            let turn = if self.kind == 4 { (t * 4.0 + n).floor() * 0.12 } else { t * 0.3 + n };
            let z = if self.kind == 3 { 0.62 + 0.38 * o } else { 0.85 + 0.15 * o } + kick;
            let lean = match self.kind { 3 => 0.12 * (t * 0.5 + n).sin(), 4 => 0.05 * (t * 0.9 + n).sin(), _ => 0.0 };
            q.halo.opacity((o * (0.85 + 0.15 * (t * 1.7 + n).sin())) as f32);
            lay(&q.halo, (85.0 * k, 85.0 * k), 0.0, beat + kick, beat + kick, x, y);
            for (j, s) in q.spin.iter().enumerate() {
                s.opacity(o as f32);
                let z = (0.4 + 0.6 * o + kick) * if j == 0 { beat } else { 2.0 - beat };
                lay(s, m, if j == 0 { turn } else { -turn * 0.7 }, z, z, x, y);
            }
            q.off.opacity((1.0 - o) as f32);
            q.on.opacity(o as f32);
            for v in [&q.off, &q.on] { lay(v, m, lean, z, z, x, y) }
            q.label.matrix([1.0, 0.0, 0.0, 1.0, (x - q.wide * k / 2.0) as f32, ((self.at[i].1 + if self.kind == 4 { 41.0 } else { 35.0 }) * k) as f32]);
        }
        for (i, l) in self.links.iter().enumerate() {
            let (a, b) = (&self.l[i], &self.l[i + 1]);
            let o = if a.there && b.there { a.a.min(b.a) } else { 0.0 };
            l.v.opacity(o as f32);
            l.spark.opacity(if still { 0.0 } else { o as f32 });
            let (f, p, q) = ((t * 0.22 + i as f64 * 0.3) % 1.0, self.at[i], self.at[i + 1]);
            let e = 1.0 - f;
            let (x, y) = (e * e * p.0 + 2.0 * e * f * l.m.0 + f * f * q.0, e * e * p.1 + 2.0 * e * f * l.m.1 + f * f * q.1);
            lay(&l.spark, (14.0 * k, 14.0 * k), 0.0, 1.0, 1.0, (x - self.from) * k, y * k);
        }
    }
}
