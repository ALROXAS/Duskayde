//! Living backgrounds. Every picture is drawn once, the graphics card only shifts them: a new size or a new second
//! costs no drawing at all.
use crate::{fx::{Fx, FX}, gfx::*, photo::Photo, store::{Store, Theme}};
use std::{cell::Cell, f32::consts::TAU, mem::zeroed};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

/// key, name
pub const KINDS: [(&str, &str); 16] = [("nebula", "NEBULA"), ("north", "NORTHERN LIGHTS"), ("hole", "BLACK HOLE"), ("liquid", "LIQUID"), ("warp", "HYPERSPACE"), ("grid", "NEON GRID"), ("hexa", "HEXAGONS"), ("rain", "NEON RAIN"), ("fire", "FIRE"),
    ("silk", "SILK"), ("aurora", "AURORA"), ("stars", "DEEP SPACE"), ("embers", "EMBERS"), ("soft", "SOFT LIGHTS"), ("auto", "ANOTHER EVERY HOUR"), ("mine", "MY PICTURE / GIF")];
/// The same for the clock, which can also look like the panel
pub const KINDS2: [(&str, &str); 17] = { let mut l = [("", "SAME AS THE PANEL"); 17]; let mut i = 0; while i < 16 { l[i + 1] = KINDS[i]; i += 1 } l };
/// Takes a copy of your picture for one place, so you may move or delete yours. None: Windows can't open it.
pub fn keep(dir: &std::path::Path, key: &str, f: &std::path::Path) -> Option<String> {
    if !unsafe { crate::photo::opens(f) } { return None; }
    let d = dir.join("Backgrounds");
    std::fs::create_dir_all(&d).ok()?;
    let n = format!("{key}-{}.{}", crate::shell::utc(), f.extension()?.to_string_lossy().to_lowercase());
    if d.join(&n) != f { std::fs::copy(f, d.join(&n)).ok()?; }
    for e in std::fs::read_dir(&d).ok()?.flatten() { // the one this place had before
        let o = e.file_name().to_string_lossy().to_string();
        if o != n && o.starts_with(&format!("{key}-")) { let _ = std::fs::remove_file(e.path()); }
    }
    Some(n)
}
/// Which one it is right now
fn now(kind: &str) -> &'static str {
    if kind == "auto" { return FX[(crate::shell::utc() / 3600) as usize % FX.len()].0; }
    KINDS.iter().find(|x| x.0 == kind).unwrap_or(&KINDS[0]).0
}

/// One picture that moves. It holds two (or 2 x 2) equal tiles, so it can run on forever.
struct Layer { v: Visual, w: f32, h: f32, z: f32, sx: f32, sy: f32, bob: (f32, f32, f32), glow: (f32, f32, f32), way: Way }
#[derive(Clone, Copy, PartialEq)]
enum Way { Across, Up, Float(f32, f32, f32, f32), Shoot }

pub struct Scene { pub root: Visual, dim: Visual, l: Vec<Layer>, run: Vec<(Visual, Visual)>, made: String, w: f32, h: f32, k: f32, light: f32, clear: f32, pub quiet: bool, fx: Option<Fx>, photo: Option<Photo>, win: HWND, follow: bool, lean: (f32, f32), drawn: Cell<bool> } // quiet: behind a list you read

struct Dice(u32);
impl Dice { fn next(&mut self) -> f32 { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); (self.0 >> 8) as f32 / 16_777_216.0 } }

fn mix(a: Color, b: Color, t: f32) -> Color { Color(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t, 1.0) }
const WHITE: Color = Color(1.0, 1.0, 1.0, 1.0);

impl Scene {
    pub unsafe fn new(g: &Gfx, win: HWND) -> Scene {
        let (root, mut dim) = (g.visual(), g.visual());
        g.fade(&mut dim);
        root.add(&dim);
        Scene { root, dim, l: vec![], run: vec![], made: String::new(), w: 1.0, h: 1.0, k: 1.0, light: 1.0, clear: 0.0, quiet: false, fx: None, photo: None, win, follow: false, lean: (0.0, 0.0), drawn: Cell::new(false) }
    }

    /// Another look, other colours, another size. Draws only when the look or the colours changed.
    /// key = the place: scene, w_scene, st_look. An empty one looks like the panel.
    pub unsafe fn set(&mut self, g: &Gfx, s: &Store, key: &str, light: f32, t: Theme, w: f32, h: f32, k: f32) {
        (self.w, self.h, self.k, self.light, self.follow) = (w, h, k, light, s.on("scene_mouse"));
        self.clear = s.clear(key);
        let most = ["scene", "w_scene", "st_look"].iter().map(|p| s.clear(p)).fold(0.0, f32::max);
        g.shade.set(((most - 0.15) * 1.6).clamp(0.0, 1.0));
        self.drawn.set(false);
        if let Some(f) = &mut self.fx { f.size(w * k, h * k, k) }
        let key = if s.text(key).is_empty() { "scene" } else { key };
        let kind = now(s.text(key));
        let file = if kind == "mine" { s.dir.join("Backgrounds").join(s.text(&format!("{key}_file"))) } else { Default::default() };
        // your picture is read as big as the window needs it, in steps of 400 dots
        let (pw, ph) = ((w * k / 400.0).ceil() * 400.0, (h * k / 400.0).ceil() * 400.0);
        let now = format!("{kind} {:?} {:?} {} {}", t.red, t.steel, s.on("edgelight"), if kind == "mine" { format!("{} {pw} {ph}", file.display()) } else { String::new() });
        if now == self.made { return; }
        self.made = now;
        for l in self.l.drain(..) { self.dim.remove(&l.v) }
        for r in self.run.drain(..) { self.root.remove(&r.0) }
        if let Some(f) = self.fx.take() { self.dim.remove(&f.v) }
        if let Some(p) = self.photo.take() { self.dim.remove(&p.v) }
        if kind == "mine" {
            let p = Photo::new(g, file, pw, ph);
            self.dim.add(&p.v);
            self.photo = Some(p);
            if s.on("edgelight") { self.edge(g, t) }
            return;
        }
        self.fx = Fx::new(g, kind, (t.red, t.steel));
        // an old graphics card shows silk in place of the new ones
        if let Some(f) = &mut self.fx { f.size(w * k, h * k, k); self.dim.add(&f.v) } else { self.make(g, t, if FX.iter().any(|x| x.0 == kind) { "silk" } else { kind }) }
        for l in &self.l { self.dim.add(&l.v) }
        if s.on("edgelight") { self.edge(g, t) }
    }

    unsafe fn layer(&mut self, g: &Gfx, w: f32, h: f32, way: Way, speed: (f32, f32), bob: (f32, f32, f32), glow: (f32, f32, f32), f: impl FnOnce(&Pen)) {
        let mut v = g.visual();
        g.fade(&mut v);
        let (pw, ph) = match way { Way::Across => (w * 2.0, h), Way::Up => (w, h * 2.0), _ => (w, h) };
        g.paint(&v, pw, ph, 1.0, f);
        self.l.push(Layer { v, w, h, z: 1.0, sx: speed.0, sy: speed.1, bob, glow, way });
    }
    /// A soft round light that floats around.
    unsafe fn soft(&mut self, g: &Gfx, c: Color, a: f32, size: f32, at: (f32, f32), speed: (f32, f32)) {
        self.layer(g, 128.0, 128.0, Way::Float(size, at.0, at.1, 0.0), speed, (0.0, 0.0, 0.0), (1.0, 0.0, 0.0),
            |p| p.glow(rect(0.0, 0.0, 128.0, 128.0), &[(0.0, c.a(a)), (0.45, c.a(a * 0.42)), (1.0, c.a(0.0))]));
    }

    unsafe fn make(&mut self, g: &Gfx, t: Theme, kind: &str) {
        let (red, steel) = (t.red, t.steel);
        match kind {
            "soft" => {
                self.soft(g, red, 0.34, 1.15, (0.10, 0.15), (0.21, 0.17));
                self.soft(g, steel, 0.26, 1.0, (0.85, 0.80), (0.16, 0.23));
                self.soft(g, red, 0.20, 0.8, (0.55, 0.40), (0.12, 0.19));
            }
            "silk" => { // ribbons of fine glowing threads that flow through each other
                self.soft(g, red, 0.22, 1.1, (0.15, 0.85), (0.11, 0.09));
                self.soft(g, steel, 0.16, 1.0, (0.85, 0.15), (0.09, 0.12));
                const P: f32 = 1024.0;
                for (n, (mid, wave, twist, speed, a)) in [(300.0, 92.0, 1.0f32, 0.016, 0.30), (350.0, 120.0, 2.0, -0.024, 0.34), (260.0, 70.0, 2.0, 0.034, 0.26)].into_iter().enumerate() {
                    let ph = n as f32 * 2.1;
                    self.layer(g, P, 640.0, Way::Across, (speed, 0.0), (0.035, 0.13 + 0.05 * n as f32, ph), (0.82, 0.18, 0.21 + 0.04 * n as f32), |p| {
                        for i in 0..22 {
                            let f = i as f32 / 21.0;
                            let l: Vec<[f32; 2]> = (0..=256).map(|j| {
                                let x = j as f32 * 8.0;
                                let u = x / P * TAU;
                                // the threads run apart and come together again along the ribbon
                                let fan = (f - 0.5) * (34.0 + 118.0 * (0.5 + 0.5 * (u + ph * 1.3).sin()));
                                [x, mid + (u + ph).sin() * wave + (u * twist + ph + f * 1.5).sin() * 34.0 + fan]
                            }).collect();
                            let c = mix(steel, red, (f + n as f32 * 0.25).min(1.0));
                            let edge = (f * std::f32::consts::PI).sin();
                            if i % 7 == 3 { p.line(&l, 5.0, c.a(a * 0.16)) }
                            p.line(&l, if i % 7 == 3 { 1.5 } else { 0.9 }, if i % 7 == 3 { mix(c, WHITE, 0.35).a(a * 1.5) } else { c.a(a * (0.25 + 0.75 * edge)) });
                        }
                    });
                }
            }
            "stars" => { // three depths of stars, clouds of colour behind them, now and then one falls
                self.soft(g, red, 0.26, 1.3, (0.20, 0.75), (0.07, 0.05));
                self.soft(g, steel, 0.24, 1.2, (0.80, 0.25), (0.05, 0.06));
                self.soft(g, mix(red, steel, 0.5), 0.16, 0.8, (0.50, 0.50), (0.06, 0.08));
                let mut d = Dice(77);
                for (n, (count, size, speed, a)) in [(120, 0.9, 0.0035, 0.5), (60, 1.5, 0.008, 0.75), (18, 2.4, 0.017, 0.95)].into_iter().enumerate() {
                    let star: Vec<(f32, f32, f32, f32, bool)> = (0..count).map(|_| (12.0 + d.next() * 1000.0, d.next() * 640.0, size * (0.6 + 0.8 * d.next()), a * (0.35 + 0.65 * d.next()), d.next() > 0.6)).collect();
                    self.layer(g, 1024.0, 640.0, Way::Across, (-speed, 0.0), (0.0, 0.0, 0.0), (0.85, 0.15, 0.5 + 0.23 * n as f32), |p| {
                        for tile in [0.0, 1024.0] { for (x, y, r, a, tint) in &star {
                            let c = mix(WHITE, if *tint { steel } else { red }, 0.35);
                            let x = x + tile;
                            if n > 0 { let q = r * 6.0; p.glow(rect(x - q, y - q, q * 2.0, q * 2.0), &[(0.0, c.a(a * 0.45)), (0.3, c.a(a * 0.12)), (1.0, c.a(0.0))]) }
                            if n == 2 { for (w, h) in [(r * 9.0, 0.7), (0.7, r * 9.0)] { p.fill(rect(x - w / 2.0, y - h / 2.0, w, h), 0.3, c.a(a * 0.35)) } }
                            p.fill(rect(x - r / 2.0, y - r / 2.0, *r, *r), r / 2.0, c.a(*a));
                        } }
                    });
                }
                self.layer(g, 190.0, 110.0, Way::Shoot, (0.0, 0.0), (0.0, 0.0, 0.0), (1.0, 0.0, 0.0), |p| {
                    for i in 0..48 {
                        let f = i as f32 / 47.0;
                        let (x, y) = (4.0 + f * 180.0, 4.0 + f * 100.0);
                        let r = 0.5 + f * f * 2.0;
                        p.fill(rect(x - r, y - r, r * 2.0, r * 2.0), r, mix(steel, WHITE, f).a(f * f * 0.6));
                    }
                    p.glow(rect(174.0, 94.0, 20.0, 20.0), &[(0.0, WHITE.a(0.9)), (0.3, steel.a(0.35)), (1.0, steel.a(0.0))]);
                });
            }
            "embers" => { // sparks rise out of a glow at the bottom
                self.soft(g, red, 0.46, 1.5, (0.35, 1.15), (0.13, 0.05));
                self.soft(g, mix(red, steel, 0.45), 0.28, 1.2, (0.80, 1.10), (0.10, 0.06));
                let mut d = Dice(5);
                for (n, (count, size, speed, a)) in [(64, 1.6, 0.020, 0.45), (40, 2.6, 0.036, 0.65), (15, 4.2, 0.060, 0.85)].into_iter().enumerate() {
                    let l: Vec<(f32, f32, f32, f32, f32)> = (0..count).map(|_| (20.0 + d.next() * 984.0, 16.0 + d.next() * 608.0, size * (0.5 + 0.7 * d.next()), a * (0.3 + 0.7 * d.next()), d.next())).collect();
                    self.layer(g, 1024.0, 640.0, Way::Up, (0.0, -speed), (0.018 + 0.008 * n as f32, 0.27 + 0.1 * n as f32, n as f32 * 1.9), (0.85, 0.15, 0.9 + 0.5 * n as f32), |p| {
                        for tile in [0.0, 640.0] { for (x, y, r, a, hot) in &l {
                            let (c, y) = (mix(red, if *hot > 0.75 { steel } else { Color(1.0, 0.72, 0.36, 1.0) }, hot * 0.7), y + tile);
                            let q = r * 4.5;
                            p.glow(rect(x - q, y - q, q * 2.0, q * 2.0), &[(0.0, c.a(a * 0.6)), (0.35, c.a(a * 0.18)), (1.0, c.a(0.0))]);
                            p.fill(rect(x - r / 2.0, y - r * 0.7, *r, r * 1.4), r / 2.0, mix(c, WHITE, 0.45).a(*a));
                        } }
                    });
                }
            }
            _ => { // aurora: curtains of light that sway past each other
                self.soft(g, steel, 0.20, 1.3, (0.75, 0.05), (0.06, 0.05));
                self.soft(g, red, 0.22, 1.2, (0.20, 0.10), (0.08, 0.06));
                for (n, (speed, a, c1, c2)) in [(0.010, 0.52, steel, red), (-0.016, 0.58, red, mix(red, steel, 0.6)), (0.027, 0.36, mix(steel, WHITE, 0.15), steel)].into_iter().enumerate() {
                    let ph = n as f32 * 1.7;
                    self.layer(g, 1024.0, 512.0, Way::Across, (speed, 0.0), (0.05, 0.11 + 0.05 * n as f32, ph), (0.74, 0.26, 0.17 + 0.07 * n as f32), |p| {
                        for i in 0..1024 {
                            let x = i as f32 * 2.0;
                            let u = x / 1024.0 * TAU;
                            // fine rays in wide folds, the same on both tiles
                            let fold = 0.5 + 0.5 * (u * 2.0 + ph + (u + ph).sin() * 1.4).sin();
                            let rays = 0.62 + 0.20 * (u * 23.0 + ph).sin() * (u * 7.0).cos() + 0.18 * (u * 41.0 + ph * 3.0).sin();
                            let b = a * (0.10 + 0.90 * fold * fold) * rays.max(0.0);
                            let low = 250.0 + 78.0 * (u + ph).sin() + 34.0 * (u * 3.0 + ph * 2.0).sin(); // the bright lower hem
                            let top = low - 190.0 - 70.0 * (u * 2.0 + ph).cos();
                            let c = mix(c1, c2, 0.5 + 0.5 * (u + ph * 2.0).sin());
                            let end = low + 120.0;
                            p.gradient(rect(x, top, 2.0, end - top), 0.0, (0.0, top), (0.0, end), &[(0.0, c.a(0.0)), (0.45, c.a(b * 0.38)), (0.66, mix(c, WHITE, 0.22).a(b)), (0.78, c.a(b * 0.5)), (1.0, c.a(0.0))]);
                        }
                    });
                }
            }
        }
    }

    /// A light that runs along the edges: four thin strips, each shows its part of it.
    unsafe fn edge(&mut self, g: &Gfx, t: Theme) {
        for i in 0..8 {
            let (strip, light) = (g.visual(), g.visual());
            let c = if i < 4 { t.red } else { t.steel };
            g.paint(&light, 256.0, 256.0, 1.0, |p| p.glow(rect(0.0, 0.0, 256.0, 256.0), &[(0.0, mix(c, WHITE, 0.65)), (0.25, c), (0.6, c.a(0.35)), (1.0, c.a(0.0))]));
            strip.add(&light);
            self.root.add(&strip);
            self.run.push((strip, light));
        }
    }

    /// Nobody saw it yet: it has to be drawn even if nothing moves
    pub unsafe fn mend(&mut self) { if let Some(f) = self.fx.as_mut().filter(|f| f.changed()) { f.size(self.w * self.k, self.h * self.k, self.k) } }
    pub fn fresh(&self) -> bool { !self.drawn.get() }
    /// Where everything is at this second.
    pub unsafe fn step(&mut self, g: &Gfx, time: f64) {
        let (w, h) = (self.w * self.k, self.h * self.k);
        if self.follow && self.drawn.get() { // the picture leans a little to where the mouse is, softly
            let (mut p, mut r): (POINT, RECT) = (zeroed(), zeroed());
            GetCursorPos(&mut p);
            GetWindowRect(self.win, &mut r);
            let to = |a: i32, b: i32, p: i32| ((p - (a + b) / 2) as f32 / (b - a).max(1) as f32).clamp(-1.0, 1.0);
            let ((x, y), (a, b)) = (self.lean, (to(r.left, r.right, p.x), -to(r.top, r.bottom, p.y)));
            self.lean = (x + (a - x) * 0.05, y + (b - y) * 0.05);
        } else if !self.follow { self.lean = (0.0, 0.0) }
        if let Some(f) = &self.fx {
            f.mouse.set(self.lean);
            if self.clear < 0.995 { f.step(time, !self.drawn.get()) } // seen through: nothing to draw
        }
        if let Some(p) = &mut self.photo {
            p.step(g);
            // covers the window; a little bigger when it follows the mouse
            let (pw, ph) = p.fit(g, w, h, if self.follow { 1.05 } else { 1.0 });
            let (rx, ry) = (w - pw, h - ph);
            let (x, y) = if self.follow { (self.lean.0.clamp(-1.0, 1.0) * w * 0.025, -self.lean.1.clamp(-1.0, 1.0) * h * 0.025) } else { (0.0, 0.0) };
            p.v.at(rx / 2.0 - x, ry / 2.0 - y);
        }
        self.drawn.set(true);
        self.dim.opacity(self.light.min(1.0) * if self.quiet { 0.5 } else { 1.0 } * (1.0 - self.clear));
        let s = |a: f64, b: f32| ((time * a + b as f64) % std::f64::consts::TAU).sin() as f32;
        for l in &self.l {
            let glow = (l.glow.0 + l.glow.1 * s(l.glow.2 as f64, l.bob.2)).clamp(0.0, 1.0);
            match l.way {
                Way::Across | Way::Up => {
                    // wide windows see a whole tile, narrow ones a part of it: never squeezed
                    let z = (w / l.w).max(h / l.h) * 1.12 * l.z;
                    let (tw, th) = (l.w * z, l.h * z);
                    let f = |v: f32, full: f32| ((time * v as f64).rem_euclid(1.0) as f32 - 1.0) * full;
                    l.v.scale(z, z);
                    let bob = s(l.bob.1 as f64, l.bob.2) * l.bob.0;
                    let (x, y) = if l.way == Way::Across { (f(l.sx, tw), (h - th) / 2.0 + bob * h) } else { ((w - tw) / 2.0 + bob * w, f(l.sy, th)) };
                    l.v.at(x, y);
                    l.v.opacity(glow);
                }
                Way::Float(size, x, y, _) => {
                    let m = w.max(h) * size;
                    l.v.scale(m / l.w, m / l.h * 0.8);
                    l.v.at(w * (x + 0.24 * s(l.sx as f64, x * 9.0)) - m / 2.0, h * (y + 0.30 * s(l.sy as f64, y * 7.0)) - m * 0.4);
                }
                Way::Shoot => { // once in 11 seconds, for one second, each time from another place
                    let n = (time / 11.0).floor();
                    let f = ((time - n * 11.0) / 1.1) as f32;
                    let (x, y) = ((n * 0.618).fract() as f32, (n * 0.377).fract() as f32);
                    let z = self.k * 0.9;
                    l.v.scale(z, z);
                    l.v.at(w * (x * 0.7 - 0.1) + f * w * 0.5, h * (y * 0.45 - 0.2) + f * w * 0.5 * 0.555);
                    l.v.opacity(if f < 1.0 { (f * std::f32::consts::PI).sin().max(0.0) } else { 0.0 });
                }
            }
        }
        let (q, th) = ((150.0 * self.k).min(w.min(h) * 0.5), 2.4 * self.k);
        let all = (w + h) * 2.0;
        for (i, (strip, light)) in self.run.iter().enumerate() {
            let at = ((time * 0.055 + (i / 4) as f64 * 0.5).fract()) as f32 * all;
            light.scale(q * 2.0 / 256.0, q * 2.0 / 256.0);
            // how far the light is from the start of this side, going round
            let (r, from) = match i % 4 { 0 => (rect(0.0, 0.0, w, th), 0.0), 1 => (rect(w - th, 0.0, th, h), w), 2 => (rect(0.0, h - th, w, th), w + h), _ => (rect(0.0, 0.0, th, h), w * 2.0 + h) };
            let mut d = at - from;
            if d < -q * 1.5 { d += all }
            let (x, y) = match i % 4 { 0 => (d, 0.0), 1 => (w, d), 2 => (w - d, h), _ => (0.0, h - d) };
            strip.clip(r);
            light.at(x - q, y - q);
        }
    }
}
