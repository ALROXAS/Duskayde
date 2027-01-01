//! The living light of the taskbar: soft waves with the sound, a light that goes with the mouse, and one under the program in front.
//! All of it lies under the icons and never leaves its box. While nothing moves nothing is drawn.
use crate::gfx::*;
use windows_sys::Win32::Foundation::HWND;
use std::f32::consts::{PI, TAU};

const WIDE: f32 = 190.0; // the light at the mouse
const UNDER: f32 = 104.0; // the one under a program
fn near(a: &[Color; 2], b: &[Color; 2]) -> bool { a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() < 0.04) }

/// A light that stays inside one box
struct Lamp { all: Visual, dot: Visual, cage: [i32; 4], c: Option<([Color; 2], f32)>, a: f32, x: f32, y: f32, was: (i32, i32, i32) }
impl Lamp {
    unsafe fn new(g: &Gfx, on: &Visual) -> Lamp {
        let (all, mut dot) = (g.visual(), g.visual());
        g.fade(&mut dot);
        dot.opacity(0.0);
        all.add(&dot);
        on.add(&all);
        Lamp { all, dot, cage: [0; 4], c: None, a: 0.0, x: -1.0, y: 0.0, was: (0, 0, 0) }
    }
    /// Its picture, z = how wide and high
    unsafe fn dress(&mut self, g: &Gfx, c: [Color; 2], k: f32, z: (f32, f32), high: f32) {
        if self.c.as_ref().is_some_and(|x| near(&x.0, &c) && x.1 == k) { return; }
        self.c = Some((c, k));
        g.paint(&self.dot, z.0, z.1, k, |p| p.glow(rect(0.0, 0.0, z.0, z.1), &[(0.0, c[1].a(high)), (0.35, c[1].a(high * 0.5)), (0.7, c[0].a(high * 0.14)), (1.0, c[0].a(0.0))]));
    }
    unsafe fn keep_in(&mut self, g: &Gfx, b: [i32; 4], round: f32) {
        if self.cage == b { return; }
        self.cage = b;
        self.all.at(b[0] as f32, b[1] as f32);
        g.round_clip(&self.all, (b[2] - b[0]) as f32, (b[3] - b[1]) as f32, round);
    }
    /// Puts it there; true: something moved
    unsafe fn put(&mut self, z: (f32, f32), k: f32) -> bool {
        let now = (((self.x - z.0 / 2.0 * k) * 2.0) as i32, ((self.y - z.1 / 2.0 * k) * 2.0) as i32, (self.a * 100.0) as i32);
        if now == self.was { return false; }
        self.was = now;
        self.dot.at(now.0 as f32 / 2.0 - self.cage[0] as f32, now.1 as f32 / 2.0 - self.cage[1] as f32);
        self.dot.opacity(now.2 as f32 / 100.0);
        true
    }
}
struct Water { v: Visual, s: Com, b: [i32; 4], full: bool }
/// Where the lights are, on one taskbar
pub struct Shine { all: Visual, water: Vec<Water>, k: f32, at: [f32; crate::listen::BANDS], turn: f32, last: std::time::Instant, mouse: Option<Lamp>, front: Option<Lamp> }
/// What it needs to know
pub struct Now<'a> { pub still: f32, pub soft: f32, pub over: Vec<(f32, f32, f32)>, pub words: bool, pub l: &'a [[i32; 4]], pub k: f32, pub c: [Color; 2], pub round: f32, pub square: bool, pub loud: Option<[f32; crate::listen::BANDS]>, pub mouse: Option<Option<(f32, f32)>>, pub front: Option<Option<(i32, i32)>> } // words: the last box has writing in it, there the waves stay low and faint; Some(None): switched on, but there is nothing right now
impl Shine {
    pub unsafe fn new(g: &Gfx, on: &Visual) -> Shine { let all = g.visual(); on.add(&all); Shine { all, water: vec![], k: 0.0, at: [0.0; crate::listen::BANDS], turn: 0.0, last: std::time::Instant::now(), mouse: None, front: None } }
    pub unsafe fn off(self, on: &Visual) { on.remove(&self.all) }
    /// One step. Back: more to come, something changed
    pub unsafe fn step(&mut self, g: &Gfx, n: &Now) -> (bool, bool) {
        let (mut more, mut new) = (false, false);
        if self.k != n.k { // another size: all of it anew
            for w in self.water.drain(..) { self.all.remove(&w.v) }
            for l in [self.mouse.take(), self.front.take()].into_iter().flatten() { self.all.remove(&l.all) }
            self.k = n.k;
        }
        let k = n.k;
        let find = |x: f32| n.l.iter().find(|b| x >= b[0] as f32 && x < b[2] as f32).copied();
        // under the program in front: it glides to the next one
        if n.front.is_none() { if let Some(l) = self.front.take() { self.all.remove(&l.all); new = true } }
        if let Some(f) = n.front {
            let place = f.and_then(|(a, b)| { let x = (a + b) as f32 / 2.0; find(x).map(|c| (x, c)) });
            if self.front.is_none() && place.is_some() { self.front = Some(Lamp::new(g, &self.all)) }
            if let Some(l) = &mut self.front {
                l.dress(g, n.c, k, (UNDER, 44.0), 0.85);
                if let Some((x, b)) = place {
                    if l.a < 0.02 || l.cage != b && (l.cage[2] < b[0] || l.cage[0] > b[2]) { l.x = x } // from another box: there at once
                    l.x += (x - l.x) * 0.24;
                    if (x - l.x).abs() < 0.4 { l.x = x } else { more = true }
                    l.y = b[3] as f32 - 1.0 * k;
                    l.keep_in(g, b, n.round * k);
                }
                let goal = if place.is_some() { n.soft } else { 0.0 };
                l.a += (goal - l.a) * 0.18;
                if (goal - l.a).abs() < 0.015 { l.a = goal } else { more = true }
                new |= l.put((UNDER, 44.0), k);
            }
        }
        // at the mouse
        if n.mouse.is_none() { if let Some(l) = self.mouse.take() { self.all.remove(&l.all); new = true } }
        if let Some(m) = n.mouse {
            let place = m.and_then(|m| find(m.0).map(|b| (m, b)));
            if self.mouse.is_none() && place.is_some() { self.mouse = Some(Lamp::new(g, &self.all)) }
            if let Some(l) = &mut self.mouse {
                l.dress(g, n.c, k, (WIDE, 120.0), 0.55);
                if let Some((m, b)) = place {
                    let f = if l.a < 0.02 || l.cage != b { 1.0 } else { 0.38 };
                    l.x += (m.0 - l.x) * f;
                    l.y += (m.1 - l.y) * f;
                    l.keep_in(g, b, n.round * k);
                    more = true; // it may move at any moment
                }
                let goal = if place.is_some() { n.soft } else { 0.0 };
                l.a += (goal - l.a) * 0.2;
                if (goal - l.a).abs() < 0.015 { l.a = goal } else { more = true }
                new |= l.put((WIDE, 120.0), k);
            }
        }
        // the waves
        let loud = n.loud.unwrap_or([0.0; crate::listen::BANDS]);
        // still: while nothing plays a low swell goes on, slowly. All by the clock: a late step goes further instead of looking stuck
        let by = (self.last.elapsed().as_secs_f32()).min(0.25);
        self.last = std::time::Instant::now();
        for (a, b) in self.at.iter_mut().zip(loud) {
            let b = b.max(n.still);
            *a += (b - *a) * (1.0 - (if b > *a { 0.584f32 } else { 0.9 }).powf(by / 0.033));
            if (b - *a).abs() < 0.008 { *a = b }
        }
        let on = self.at.iter().any(|v| *v > 0.0);
        more |= self.at.iter().any(|v| *v != n.still);
        self.turn += by * (0.7 + self.at[..5].iter().sum::<f32>() * 0.3);
        if on || self.water.iter().any(|w| w.full) {
            while self.water.len() > n.l.len() { let w = self.water.pop().unwrap(); self.all.remove(&w.v) }
            for (i, b) in n.l.iter().enumerate() {
                let (w, h) = ((b[2] - b[0]) as f32 / k, (b[3] - b[1]) as f32 / k);
                if w < 20.0 || h < 8.0 { continue; }
                let size = |b: &[i32; 4]| (b[2] - b[0], b[3] - b[1]);
                if self.water.get(i).is_none_or(|x| size(&x.b) != size(b)) { // made once for each size
                    let v = g.visual();
                    let s = g.sheet(w, h, k, |_| {});
                    v.show(&s);
                    self.all.add(&v);
                    let x = Water { v, s, b: [0; 4], full: false };
                    if i < self.water.len() { self.all.remove(&self.water[i].v); self.water[i] = x } else { self.water.push(x) }
                }
                let q = &mut self.water[i];
                if q.b != *b { q.b = *b; q.v.at(b[0] as f32, b[1] as f32) }
                if !on && !q.full { continue; }
                g.again(&q.s, k, |p| if on { waves(p, w, h, &self.at, self.turn + i as f32 * 1.7, n.c, n.square, if n.words && i + 1 == n.l.len() { 0.42 } else { 1.0 }, &n.over) });
                q.full = on;
                new = true;
            }
        }
        (more, new)
    }
}
/// Three of them, one behind the other: the low tones the big one at the back, the high ones small and quick in front
unsafe fn waves(p: &Pen, w: f32, h: f32, at: &[f32], turn: f32, c: [Color; 2], square: bool, calm: f32, over: &[(f32, f32, f32)]) {
    let mid = |a: usize, b: usize| at[a..b].iter().sum::<f32>() / (b - a) as f32;
    let (step, low) = (4.0, h - 1.0);
    let edge = 9.0f32.min(w * 0.1); // away from the round corners
    let n = ((w - edge * 2.0) / step).ceil().max(2.0) as usize;
    // the bands without steps between them
    let here = |f: f32| {
        let x = f * (at.len() - 3) as f32;
        let soft = |i: usize| (at[i.saturating_sub(1)] + at[i] * 2.0 + at[(i + 1).min(at.len() - 1)]) / 4.0;
        let (i, t) = (x as usize, x.fract());
        let t = t * t * (3.0 - 2.0 * t);
        soft(i) * (1.0 - t) + soft(i + 1) * t
    };
    for (i, (v, long, fast, tall, a)) in [(mid(0, 6), 170.0, 1.1, 1.12, 0.30), (mid(5, 13), 112.0, -1.6, 0.90, 0.32), (mid(12, 20), 74.0, 2.1, 0.68, 0.36)].into_iter().enumerate() {
        if v < 0.004 { continue; }
        let (tall, a) = (tall * (0.4 + calm * 0.6), a * calm);
        let long = if w > 1200.0 { long * 2.1 } else { long }; // calmer hills over the whole width
        let l: Vec<[f32; 2]> = (0..=n).map(|j| {
            let f = j as f32 / n as f32;
            let x = edge + (w - edge * 2.0) * f;
            let side = if !over.is_empty() || w > 1200.0 { ((f * PI).sin().max(0.0) * 3.0).min(1.0).powf(0.8) } else { (f * PI).sin().max(0.0).powf(0.6) }; // a long one stays high almost to its ends
            let side = over.iter().fold(side, |s, (a, b, low)| { let d = (a - x).max(x - b).max(0.0) / 90.0; s.min(side * (low + (1.0 - low) * d.min(1.0))) }); // low under the writing and the icons
            let own = here((f - 0.5).abs() * 2.0); // what is loud right here
            let o = 0.58 + 0.30 * (x / long * TAU + turn * fast).sin() + 0.14 * (x / long * 2.3 * TAU - turn * fast * 1.4 + i as f32).sin();
            let y = low - (h - 4.0) * tall * side * (v * 0.7 + own * 0.45).min(1.0).powf(0.62) * o;
            [x, if square { (y / 2.0).round() * 2.0 } else { y }]
        }).collect();
        let l = if square { l.windows(2).flat_map(|q| [q[0], [q[1][0], q[0][1]]]).collect() } else { l };
        let mut f = l.clone();
        f.extend([[w - edge, low], [edge, low]]);
        let (x, y) = if i == 1 { (c[1], c[0]) } else { (c[0], c[1]) };
        p.polys(&[f], (edge, 0.0), (w - edge, 0.0), &[(0.0, x.a(a)), (1.0, y.a(a))]);
        p.line(&l, 1.2, Color((x.0 + y.0) / 2.0, (x.1 + y.1) / 2.0, (x.2 + y.2) / 2.0, 1.0).a(a * 1.5));
    }
}
/// The mouse, from the corner of this taskbar; None when it is somewhere else
pub unsafe fn mouse(bar: HWND) -> Option<(f32, f32)> {
    use windows_sys::Win32::{Foundation::{POINT, RECT}, UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect}};
    let (mut p, mut r): (POINT, RECT) = (std::mem::zeroed(), std::mem::zeroed());
    GetWindowRect(bar, &mut r);
    if let Some(d) = crate::tune::test() { // on paper
        let t = std::fs::read_to_string(d.join("mouse.txt")).ok()?;
        return t.trim().split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
    }
    if GetCursorPos(&mut p) == 0 || p.x < r.left || p.x >= r.right || p.y < r.top || p.y >= r.bottom { return None; }
    Some(((p.x - r.left) as f32, (p.y - r.top) as f32))
}
