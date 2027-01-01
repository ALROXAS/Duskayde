//! Clock and readings on the desktop. Drag it anywhere, pull any edge or corner to size it.
use crate::{gfx::*, loads::{self, Load}, panel::{keep_on_screen, visible}, readings::{self, Now}, scale, scene::Scene, store::{Store, Theme}};
use std::{mem::zeroed, ptr::{null, null_mut}, sync::atomic::Ordering::Relaxed};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime}, UI::WindowsAndMessaging::*};

const W: f32 = 340.0;
const DAYS: [&str; 7] = ["SUNDAY", "MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY"];
const MONTHS: [&str; 12] = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"];
const WHITE: Color = Color(1.0, 1.0, 1.0, 1.0);

pub struct Widget {
    pub h: HWND, _target: Com, root: Visual, bg: Visual, scene: Scene, line: Visual, gauge: Visual, load: Visual, fill: Visual, back: Visual, clock: Visual, body: Visual,
    k: f32, high: f32, rel: f32, pub seen: bool, now: [f32; 3], to: [f32; 3], flip: f32, was: f64, minute: String, // gauges on their way, the new minute that comes in
    coming: Option<Load>, at: f32, part: f32, la: f32, pic: Option<(std::path::PathBuf, Option<Com>)>, wide: f32, // a download beside the time: where its place begins, how far its bar is, how visible
    shown: [String; 3], // what each picture shows now: only a change is drawn
}

pub fn bytes(v: f64) -> String {
    let (mut v, mut i) = (v, 0);
    while v >= 1000.0 && i < 4 { v /= 1024.0; i += 1 }
    format!("{v:.*} {}", (i > 0 && v < 100.0) as usize, ["B", "KB", "MB", "GB", "TB"][i])
}

/// A sign for the kind of file
pub fn glyph(n: &str) -> char {
    match n.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" => '\u{E714}', "mp3" | "m4a" | "flac" | "wav" | "ogg" => '\u{E767}', "jpg" | "jpeg" | "png" | "gif" | "webp" => '\u{EB9F}',
        "zip" | "rar" | "7z" | "gz" | "iso" | "exe" | "msi" | "msix" | "apk" => '\u{E7B8}', "pdf" | "doc" | "docx" | "txt" => '\u{E8A5}', _ => '\u{E896}',
    }
}

impl Widget {
    pub unsafe fn new(g: &Gfx, s: &Store, t: Theme, class: &[u16]) -> Widget {
        readings::start();
        loads::start(&s.dir);
        let c: Vec<f32> = s.set.get("clock").map_or("", |x| x).split(' ').filter_map(|x| x.parse().ok()).collect();
        let (x, y) = if c.len() == 3 { (c[0] as i32, c[1] as i32) } else { (40, 20) };
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), wide("Duskayde Clock").as_ptr(),
            WS_POPUP | WS_THICKFRAME, x, y, 340, 370, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        crate::own(h);
        let rel = if c.len() == 3 { c[2].clamp(0.5, 4.0) } else { 1.0 };
        let v = || g.visual();
        let (root, bg, scene, back, mut clock, body, line, gauge, mut load, fill) = (v(), v(), Scene::new(g, h), v(), v(), v(), v(), v(), v(), v());
        g.fade(&mut load);
        load.opacity(0.0);
        load.add(&fill);
        g.fade(&mut clock);
        for x in [&bg, &scene.root, &back, &clock, &line, &gauge, &load, &body] { root.add(x) }
        let mut w = Widget { h, _target: g.attach(h, &root), root, bg, scene, line, gauge, load, fill, coming: None, at: 0.0, part: 0.0, la: 0.0, pic: None, wide: 1.0, back, clock, body, now: [0.0; 3], to: [0.0; 3], flip: 1.0, was: 0.0, minute: String::new(), k: 0.0, high: 0.0, rel, seen: true, shown: Default::default() };
        w.fit(g, s, t);
        if c.len() != 3 { // first time: top right corner of the main screen
            let r = GetSystemMetrics(SM_CXSCREEN) - ((W + 20.0) * w.k) as i32;
            SetWindowPos(h, null_mut(), r, (20.0 * w.k) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        keep_on_screen(h);
        SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
        w.second(g, s, t);
        w
    }

    /// Height of the content with the parts that are on.
    fn height(s: &Store, n: &Now) -> f32 {
        let disks = if s.on("w_disks") { n.disks.len() as f32 * 36.0 } else { 0.0 };
        122.0 + 108.0 + if s.on("w_net") { 26.0 } else { 0.0 } + disks + 6.0
    }
    /// The window takes the size of its content.
    pub unsafe fn fit(&mut self, g: &Gfx, s: &Store, t: Theme) {
        self.high = Self::height(s, &readings::now());
        let k = scale(self.h) * self.rel;
        SetWindowPos(self.h, null_mut(), 0, 0, (W * k).round() as i32, (self.high * k).round() as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        self.k = k;
        self.redraw(g, s, t);
    }
    pub unsafe fn sized(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let mut r: RECT = zeroed();
        GetClientRect(self.h, &mut r);
        let k = r.right as f32 / W;
        if (k - self.k).abs() > 0.0005 && r.right > 0 { self.k = k; self.redraw(g, s, t) }
    }
    /// Whole picture again: another size, colours or parts.
    pub unsafe fn redraw(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let (k, h) = (self.k, self.high);
        g.round_clip(&self.root, W * k, h * k, 14.0 * k);
        let solid = 1.0 - s.clear("w_scene");
        g.paint(&self.bg, 8.0, 8.0, 1.0, |p| p.fill(rect(-4.0, -4.0, 16.0, 16.0), 0.0, t.bg.a(solid)));
        self.bg.scale(W * k / 8.0, h * k / 8.0);
        self.scene.set(g, s, "w_scene", s.num("w_light", 60.0) / 100.0, t, W, h, k);
        if s.on("w_line") {
            self.line.at(20.0 * k, 106.0 * k);
            g.paint(&self.line, W - 40.0, 6.0, k, |p| { p.gradient(rect(0.0, 0.0, W - 40.0, 6.0), 3.0, (0.0, 0.0), (W - 40.0, 0.0), &[(0.0, t.steel.a(0.0)), (1.0, t.red.a(0.35))]); p.gradient(rect(0.0, 2.0, W - 40.0, 2.0), 1.0, (0.0, 0.0), (W - 40.0, 0.0), &[(0.0, t.steel), (1.0, t.red)]) });
        } else { self.line.at(-9000.0, 0.0) }
        g.paint(&self.back, W, h, k, |p| {
            p.gradient(rect(0.0, 0.0, W, h), 0.0, (0.0, 0.0), (0.0, h), &[(0.0, t.bg.a(0.30 * solid)), (0.35, t.bg.a(0.45 * solid)), (1.0, t.bg.a(0.50 * solid))]); // so you can read it on any background
            p.gradient(rect(0.0, 0.0, W, 3.0), 0.0, (0.0, 0.0), (W, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
            p.stroke(rect(0.0, 0.0, W, h), 14.0, WHITE.a(0.09), 1.0);
        });
        self.shown = Default::default();
        self.second(g, s, t);
    }

    /// Once a second: draws the time and the readings that changed.
    pub unsafe fn second(&mut self, g: &Gfx, s: &Store, t: Theme) {
        self.seen = visible(self.h);
        readings::WANT.store(self.seen, Relaxed);
        loads::WANT.store(self.seen && s.on("w_down"), Relaxed);
        let n = readings::now();
        if Self::height(s, &n) != self.high { self.fit(g, s, t); return; } // a drive came or went
        if self.seen || self.shown[0].is_empty() { self.draw_clock(g, s, t); self.draw_body(g, s, t, &n); self.draw_load(g, s, t); if !(s.on("anim") && s.on("w_glide")) { self.now = self.to; self.gauges(g, s, t) } if !s.on("anim") { self.seconds() } g.commit() }
        let mut d: SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        SetTimer(self.h, 1, 1005 - d.wMilliseconds as u32, None); // right after the next second begins
    }

    unsafe fn draw_clock(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let mut d: SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        let full = s.on("w_24h");
        let time = if full { format!("{:02}:{:02}", d.wHour, d.wMinute) } else { format!("{}:{:02}", (d.wHour + 11) % 12 + 1, d.wMinute) };
        let sec = if s.on("w_seconds") { format!("{:02}", d.wSecond) } else { String::new() };
        let half = if full { "" } else if d.wHour < 12 { "AM" } else { "PM" };
        let play = s.on("w_game") && !s.playing.is_empty();
        let date = if play { s.playing.clone() } else { format!("{}  {} {} {}", DAYS[d.wDayOfWeek as usize % 7], d.wDay, MONTHS[(d.wMonth as usize + 11) % 12], d.wYear) };
        let key = format!("{time} {sec} {half} {date}");
        if self.shown[0] == key { return; }
        self.shown[0] = key;
        if self.minute != time { if !self.minute.is_empty() && s.on("motion") && s.on("anim") { self.flip = 0.0 } self.minute.clone_from(&time) }
        let tw = g.width(&time, 58.0, true);
        self.at = 20.0 + tw + 10.0 + if sec.is_empty() { g.width(half, 20.0, true) } else { g.width(&sec, 34.0, true).max(g.width(half, 18.0, true)) } + 14.0;
        if (self.at / 8.0).ceil() * 8.0 < W - 100.0 { self.at = (self.at / 8.0).ceil() * 8.0 } // it does not move with every second
        g.paint(&self.clock, W, 116.0, self.k, |p| {
            p.glow(rect(-10.0, -14.0, tw + 60.0, 110.0), &[(0.0, t.red.a(0.30)), (1.0, t.red.a(0.0))]);
            p.text(&time, rect(20.0, 12.0, 260.0, 68.0), 58.0, true, t.text, Al::L);
            let x = 20.0 + tw + 10.0;
            if sec.is_empty() { p.text(half, rect(x, 22.0, 60.0, 24.0), 20.0, true, t.dim, Al::L) } else {
                p.text(&sec, rect(x, 16.0, 70.0, 38.0), 34.0, true, t.steel, Al::L);
                p.text(half, rect(x, 50.0, 60.0, 22.0), 18.0, true, t.dim, Al::L);
            }
            p.text(&date, rect(22.0, 84.0, W - 40.0, 20.0), 14.5, false, if play { t.steel } else { t.dim }, Al::L);
        });
    }

    /// The free place beside the time: what is being downloaded. More than one take turns.
    unsafe fn draw_load(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let l = if s.on("w_down") { loads::now() } else { vec![] };
        let i = (crate::shell::utc() / 4) as usize % l.len().max(1);
        let Some(d) = l.get(i) else { self.coming = None; if !s.on("anim") { self.la = 0.0; self.load.opacity(0.0) } return };
        let left = if d.done { "DONE".to_string() } else { d.left.map_or_else(|| crate::updates::big(d.got as u64), loads::left) };
        let big = if d.done { "100%".into() } else { d.part.map_or("...".to_string(), |p| format!("{:.0}%", (p * 100.0).floor())) };
        if self.coming.as_ref().is_none_or(|c| c.name != d.name) { self.part = d.part.unwrap_or(0.0) } // another one: its bar is there at once
        let key = format!("{}|{left}|{big}|{}|{}|{}", d.name, l.len(), self.at, d.pic.as_ref().or(d.icon.as_ref()).map(|p| p.display().to_string()).unwrap_or_default());
        let art = d.pic.as_ref().or(d.icon.as_ref());
        self.coming = Some(d.clone());
        let (x, w) = (self.at, W - 18.0 - self.at);
        if !s.on("anim") { self.la = 1.0; self.part = d.part.unwrap_or(0.0); self.load.opacity(1.0); self.load.at(0.0, 0.0); self.fill.clip(rect(0.0, 0.0, w * self.part * self.k, 5.0 * self.k)) }
        if self.shown[2] == key { return; }
        self.shown[2] = key;
        if let Some(f) = art { if self.pic.as_ref().is_none_or(|p| p.0 != *f) { let b = pixels(f, 120, 180).and_then(|p| Some((g.bitmap(&p)?, p.w as f32 / p.h as f32))); self.wide = b.as_ref().map_or(1.0, |b| b.1); self.pic = Some((f.clone(), b.map(|b| b.0))) } }
        g.paint(&self.load, W, 84.0, self.k, |p| {
            p.text(&d.name, rect(x, 13.0, w, 18.0), 12.5, true, t.text, Al::L);
            let r = rect(x, 33.0, 36.0, 36.0);
            match self.pic.as_ref().filter(|q| art == Some(&q.0)).and_then(|q| q.1.as_ref()) {
                Some(b) => { // filled, nothing squeezed
                    let (iw, ih) = if self.wide > 1.0 { (36.0 * self.wide, 36.0) } else { (36.0, 36.0 / self.wide) };
                    p.clip(r, || p.image(b, rect(r.l - (iw - 36.0) / 2.0, r.t - (ih - 36.0) * 0.3, iw, ih), 1.0));
                    if d.pic.is_some() { p.stroke(r, 2.0, WHITE.a(0.18), 1.0) }
                }
                None => { p.fill(r, 8.0, t.steel.a(0.20)); p.icon(glyph(&d.name), r, 18.0, t.text) }
            }
            p.text(&big, rect(x + 43.0, 32.0, w - 43.0, 22.0), 18.0, true, if d.done { t.red } else { t.text }, Al::L);
            p.text(&if l.len() > 1 && !d.done { format!("{left}  +{}", l.len() - 1) } else { left.clone() }, rect(x + 43.0, 52.0, w - 43.0, 17.0), 12.0, false, t.steel, Al::L);
            p.fill(rect(x, 75.0, w, 5.0), 2.5, WHITE.a(0.12));
        });
        self.fill.at((x * self.k).round(), (75.0 * self.k).round());
        g.paint(&self.fill, w, 5.0, self.k, |p| p.gradient(rect(0.0, 0.0, w, 5.0), 2.5, (0.0, 0.0), (w, 0.0), &[(0.0, t.steel), (1.0, t.red)]));
    }
    /// Its bar glides, the whole thing comes and goes softly
    unsafe fn move_load(&mut self, time: f64, dt: f32) {
        let on = self.coming.is_some();
        if !on && self.la == 0.0 { return; }
        self.la = (self.la + if on { dt } else { -dt } / 0.45).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - self.la).powi(3);
        self.load.opacity(e);
        self.load.at((1.0 - e) * 14.0 * self.k, 0.0);
        let w = (W - 18.0 - self.at) * self.k;
        let h = 5.0 * self.k;
        match self.coming.as_ref().map(|c| c.part) {
            Some(Some(to)) => { self.part += (to - self.part) * (1.0 - (-dt * 3.0).exp()); self.fill.clip(rect(0.0, 0.0, w * self.part, h)) }
            Some(None) => { let a = ((time * 1.4).sin() as f32 * 0.5 + 0.5) * w * 0.7; self.fill.clip(rect(a, 0.0, w * 0.3, h)) } // nobody knows how big it is
            None => {}
        }
    }

    unsafe fn draw_body(&mut self, g: &Gfx, s: &Store, t: Theme, n: &Now) {
        let num = |v: Option<f32>| v.map_or("--".to_string(), |v| format!("{v:.0}"));
        let temp = |v: Option<f32>| v.filter(|_| s.on("w_temps")).map_or(String::new(), |v| format!("{v:.0}°"));
        let rows = [("CPU", n.cpu, n.cpu_temp, t.red), ("RAM", n.ram, None, t.steel), ("GPU", n.gpu, n.gpu_temp, t.red)];
        let net = n.net.unwrap_or((0.0, 0.0));
        let key = format!("{:?}{}{}{:?}", rows.map(|r| num(r.1) + &temp(r.2)), bytes(net.0), bytes(net.1), n.disks.iter().map(|d| (d.name, d.free >> 28)).collect::<Vec<_>>());
        self.to = [n.cpu, n.ram, n.gpu].map(|v| v.unwrap_or(0.0).clamp(0.0, 100.0));
        if self.shown[1] == key { return; }
        self.shown[1] = key;
        self.body.at(0.0, (118.0 * self.k).round());
        g.paint(&self.body, W, self.high - 118.0, self.k, |p| {
            let bar = |y: f32, v: f32, c: Color| {
                p.fill(rect(22.0, y, W - 40.0, 5.0), 2.5, WHITE.a(0.10));
                if v > 0.0 { p.fill(rect(22.0, y, ((W - 40.0) * v / 100.0).clamp(5.0, W - 40.0), 5.0), 2.5, c) }
            };
            let mut y = 4.0;
            for (i, (name, v, tp, c)) in rows.into_iter().enumerate() {
                let (tp, c) = (temp(tp), c.a(0.0)); // what they show: gauges()
                if s.on("w_rings") {
                    let x = 22.0 + (W - 40.0) * (2 * i + 1) as f32 / 6.0;
                    p.ring(x, y + 37.0, 34.0, 6.0, 1.0, WHITE.a(0.10));
                    p.text(&num(v), rect(x - 30.0, y + 22.0, 60.0, 30.0), 18.0, true, t.text, Al::C);
                    p.text(&format!("{name}  {tp}"), rect(x - 48.0, y + 78.0, 96.0, 18.0), 12.5, false, t.dim, Al::C);
                } else {
                    let y = y + i as f32 * 35.0;
                    p.text(name, rect(22.0, y, 40.0, 18.0), 13.5, false, t.dim, Al::L);
                    p.text(&tp, rect(62.0, y, 60.0, 18.0), 13.5, false, t.steel, Al::L);
                    p.text(&format!("{}%", num(v)), rect(W - 98.0, y, 80.0, 18.0), 13.5, true, t.text, Al::R);
                    bar(y + 20.0, v.unwrap_or(0.0), c);
                }
            }
            y += 108.0;
            if s.on("w_net") {
                p.text("NET", rect(22.0, y, 60.0, 18.0), 13.5, false, t.dim, Al::L);
                for (right, a, v) in [(W - 112.0, "↓", net.0), (W - 18.0, "↑", net.1)] {
                    let v = format!("{}/s", bytes(v));
                    let w = g.width(&v, 13.5, false);
                    p.text(a, rect(right - w - 15.0, y, 14.0, 18.0), 13.5, true, t.steel, Al::L);
                    p.text(&v, rect(right - w - 2.0, y, w + 2.0, 18.0), 13.5, false, t.text, Al::R);
                }
                y += 26.0;
            }
            if s.on("w_disks") {
                for d in &n.disks {
                    let full = d.used >= 90.0; // nearly full: in the main colour
                    p.text(&format!("{}:", d.name), rect(22.0, y, 24.0, 18.0), 13.5, false, t.dim, Al::L);
                    p.text(&format!("{} free", bytes(d.free as f64)), rect(44.0, y, 140.0, 18.0), 13.5, false, t.steel, Al::L);
                    p.text(&format!("{:.0}%", d.used), rect(W - 98.0, y, 80.0, 18.0), 13.5, true, if full { t.red } else { t.text }, Al::R);
                    bar(y + 20.0, d.used, if full { t.red } else { t.steel.a(0.8) });
                    y += 36.0;
                }
            }
        });
    }

    /// How far the rings or bars are filled, a picture of its own: the numbers stay as they are while it glides
    unsafe fn gauges(&self, g: &Gfx, s: &Store, t: Theme) {
        self.gauge.at(0.0, (118.0 * self.k).round());
        g.paint(&self.gauge, W, 104.0, self.k, |p| {
            for (i, (v, c)) in self.now.into_iter().zip([t.red, t.steel, t.red]).enumerate() {
                if s.on("w_rings") { p.ring(22.0 + (W - 40.0) * (2 * i + 1) as f32 / 6.0, 41.0, 34.0, 6.0, v / 100.0, c) }
                else if v > 0.0 { p.fill(rect(22.0, 24.0 + i as f32 * 35.0, ((W - 40.0) * v / 100.0).clamp(5.0, W - 40.0), 5.0), 2.5, c) }
            }
        });
    }
    unsafe fn seconds(&self) {
        let mut d: SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        let f = (d.wSecond as f32 + d.wMilliseconds as f32 / 1000.0) / 60.0;
        self.line.clip(rect(0.0, 0.0, (W - 40.0) * f * self.k, 6.0 * self.k));
    }
    /// Everything that moves in it. The caller commits.
    pub unsafe fn drift(&mut self, g: &Gfx, s: &Store, t: Theme, time: f64, flow: f64) {
        let dt = (time - self.was).clamp(0.0, 0.1) as f32;
        self.was = time;
        self.scene.mend();
        if self.scene.fresh() || (self.seen && s.on("w_move")) { self.scene.step(g, flow) }
        if !self.seen { return; }
        self.move_load(time, dt);
        if s.on("w_line") { self.seconds() }
        if self.now != self.to && s.on("w_glide") {
            let q = 1.0 - (-dt * 7.0).exp();
            for (v, to) in self.now.iter_mut().zip(self.to) { *v += (to - *v) * q; if (to - *v).abs() < 0.25 { *v = to } }
            self.gauges(g, s, t);
        }
        if self.flip < 1.0 || dt == 0.0 {
            self.flip = (self.flip + dt / 0.45).min(1.0);
            let e = 1.0 - (1.0 - self.flip).powi(3);
            self.clock.at(0.0, (e - 1.0) * 16.0 * self.k);
            self.clock.opacity(e);
        }
    }

    /// While an edge is pulled: keeps the shape, the opposite side stays where it is.
    pub unsafe fn pull(&self, edge: u32, r: &mut RECT) {
        let a = self.high / W;
        let side = !matches!(edge, 3 | 6);
        let k = scale(self.h);
        let w = if side { (r.right - r.left) as f32 } else { (r.bottom - r.top) as f32 / a }.clamp(W * k * 0.5, W * k * 4.0);
        if matches!(edge, 1 | 4 | 7) { r.left = r.right - w.round() as i32 } else { r.right = r.left + w.round() as i32 }
        if matches!(edge, 3 | 4 | 5) { r.top = r.bottom - (w * a).round() as i32 } else { r.bottom = r.top + (w * a).round() as i32 }
    }
    pub unsafe fn moved(&mut self, s: &mut Store) {
        self.rel = self.k / scale(self.h);
        keep_on_screen(self.h);
        let mut r: RECT = zeroed();
        GetWindowRect(self.h, &mut r);
        s.set.insert("clock".into(), format!("{} {} {}", r.left, r.top, self.rel));
        s.save();
    }
}
