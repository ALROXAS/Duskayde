//! FIRST STEPS: the few questions right after the very first start, once also for who had Duskayde before, one page after the other, in the window of the settings. What you pick is there at
//! once behind it, so you see what it is. Closed in the middle it does not come again; GENERAL opens it once more.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use crate::{gfx::*, panel::*, settings::SetWin, sound::Ev, store::{hex, Store, Theme, OPTS}};

/// From the left to what you read, and the lines above and below it
pub const SIDE: f32 = 30.0;
pub const TOP: f32 = HEAD + 70.0;
pub const FOOT: f32 = 70.0;
const PAGES: [(&str, &str); 5] = [
    ("WELCOME TO DUSKAYDE", "A few short questions, then it is yours. Nothing here is final"),
    ("HOW SHOULD IT LOOK?", "One click and your desktop changes. Try as many as you like"),
    ("WHAT DO YOU WANT ON YOUR DESKTOP?", "What you leave off does not run"),
    ("AND WHILE YOU PLAY AND TALK?", "These stay out of the way until you need them"),
    ("ALMOST DONE", "The rest is in the settings, whenever you feel like it"),
];
pub const LAST: usize = PAGES.len() - 1;
/// Its switch, name, and what it is for somebody who never saw it
const PARTS: [&[(&str, &str, &str)]; 2] = [
    &[("panel", "GAMES PANEL", "Your games and apps in one place"), ("widget", "CLOCK", "The time and how your PC is doing"), ("bar", "TASKBAR", "In place of Windows' own"),
      ("notch", "NOTCH", "At the top: audio, files and a timer"), ("st", "START MENU", "Opens with the Windows key")],
    &[("ov", "PERFORMANCE OVERLAY", "FPS and heat in the corner of your game"), ("tr", "GAME TRANSLATOR", "Reads the game's text in your language"),
      ("mic", "MIC FILTER", "Your voice clear, without the noise around"), ("ear", "HEADPHONES", "An equalizer for all you hear")],
];
const ENDS: &[(&str, &str, &str)] = &[("autostart", "START WITH WINDOWS", "Opens by itself when the PC starts"), ("selfup", "DUSKAYDE UPDATES", "Tells you, and you press UPDATE"), ("sound", "SOUNDS", "A small sound when you click")];
fn parts(step: usize) -> &'static [(&'static str, &'static str, &'static str)] { match step { 2 | 3 => PARTS[step - 2], _ => ENDS } }
fn opt(k: &str) -> usize { OPTS.iter().position(|o| o.0 == k).unwrap_or(0) }
/// Duskayde was here before this start: then it is a look around, with everything as it is now
pub static KNOWN: AtomicBool = AtomicBool::new(false);
/// Never seen: from the beginning. Begun and not finished: on at that page. Seen once: never again, whatever update comes
pub fn due(s: &Store) -> Option<usize> { match s.text("hello") { "" => Some(0), t => t.parse().ok().map(|n: usize| n.min(LAST)) } }

/// What is good to know at the end, only about what you have: sign, name, line
fn tips(s: &Store) -> Vec<(char, &'static str, String)> {
    let key = |k: &str| key_of(s, k);
    let mut v = vec![('\u{E713}', "SETTINGS", "The icon by the clock, behind the small arrow".to_string())];
    if s.on("notch") { v.push(('\u{E90D}', "NOTCH", "Point at the top of the screen and it opens".into())) }
    if s.on("st") { v.push(('\u{E71D}', "START MENU", "Press the Windows key".into())) }
    if let Some(k) = key("k_tr").filter(|_| s.on("tr")) { v.push(('\u{E8C1}', "GAME TRANSLATOR", format!("In the game press {k}"))) }
    if crate::guide::shown() { v.push(('\u{E897}', "GUIDE", "In the settings: everything explained, step by step".into())) }
    v
}
fn key_of(s: &Store, k: &str) -> Option<String> { crate::store::KEYS.iter().position(|x| x.0 == k).filter(|_| s.on(k)).and_then(|i| { let (m, k) = s.hotkey(i); key_name(m, k) }) }

impl SetWin {
    /// The buttons below: back, go on
    fn feet(&self) -> [(Hit, Rect); 2] {
        let y = self.ht - FOOT + 16.0;
        [(Hit::HelloBack, rect(SIDE, y, 130.0, 38.0)), (Hit::HelloNext, rect(self.w - SIDE - 170.0, y, 170.0, 38.0))]
    }
    pub fn hello_at(&self, x: f32, y: f32) -> Option<Hit> {
        if y < self.ht - FOOT { return None; }
        Some(self.feet().into_iter().find(|(_, r)| x >= r.l && x < r.r && y >= r.t && y < r.b).map_or(Hit::None, |f| f.0))
    }
}

impl Panel {
    /// Opens it, at this page
    pub unsafe fn hello(&mut self, at: usize) {
        self.settings(0);
        if let Some(x) = &mut self.set { x.step = Some(at.min(LAST)) }
        self.s.put("hello", at.to_string());
        self.set_layout();
    }
    unsafe fn hello_to(&mut self, at: usize) {
        let Some(x) = &mut self.set else { return };
        let from = x.step.unwrap_or(0);
        x.step = Some(at);
        x.scroll = Glide::new(0.0);
        if self.s.on("motion") { x.slide = Glide { v: if at > from { 90.0 } else { -90.0 }, to: 0.0 } }
        self.s.put("hello", at.to_string());
        self.play(Ev::Tab);
        self.set_layout();
        self.look();
    }
    /// Closed, or something else of the settings was opened: it is over
    pub fn hello_over(&mut self) { if self.set.as_mut().is_some_and(|x| x.step.take().is_some()) { self.s.put("hello", "done".into()) } }
    pub unsafe fn hello_click(&mut self, hit: Hit) {
        let at = self.set.as_ref().and_then(|x| x.step).unwrap_or(0);
        match hit {
            Hit::HelloAgain => self.hello(0),
            Hit::HelloBack if at > 0 => self.hello_to(at - 1),
            Hit::HelloNext if at < LAST => self.hello_to(at + 1),
            _ => { self.play(Ev::On); self.set_close() }
        }
    }

    pub fn hello_controls(&self, x: &SetWin, step: usize) -> Vec<(Hit, Rect)> {
        let w = x.w - SIDE * 2.0;
        let room = x.ht - TOP - FOOT - 14.0;
        let grid = |n: usize, m: usize, least: f32, most: f32, from: f32| {
            let (tw, rows) = ((w + 12.0) / m as f32, n.div_ceil(m));
            let high = ((room - from + 12.0) / rows as f32 - 12.0).clamp(least, most);
            (0..n).map(move |i| rect((i % m) as f32 * tw, from + (i / m) as f32 * (high + 12.0), tw - 12.0, high)).collect::<Vec<_>>()
        };
        let wide = w > 720.0;
        match step {
            0 => {
                let y = ((room - 300.0) / 2.0).max(0.0);
                let b = ((w - 14.0) / 2.0).min(250.0);
                vec![(Hit::HelloSign, rect(0.0, y, w, 190.0)), (Hit::Choice(62, 2), rect(w / 2.0 - b - 7.0, y + 210.0, b, 64.0)), (Hit::Choice(62, 1), rect(w / 2.0 + 7.0, y + 210.0, b, 64.0))]
            }
            1 => {
                let (n, m) = (crate::themes::COUNT, if w > 800.0 { 4 } else if wide { 3 } else { 2 });
                let high = ((w + 12.0) / m as f32 - 28.0) * 9.0 / 16.0 + 52.0; // the pictures as a screen is
                let spare = (room - n.div_ceil(m) as f32 * (high + 12.0) + 12.0).max(0.0);
                grid(n, m, 132.0, high.max(132.0), (spare / 2.0).min(40.0)).into_iter().enumerate().map(|(i, r)| (Hit::Card(i), r)).collect()
            }
            2 | 3 => {
                let l = parts(step);
                grid(l.len(), if wide && step == 2 { 3 } else { 2 }, 158.0, 230.0, 0.0).into_iter().zip(l).map(|(r, p)| (Hit::Opt(opt(p.0)), r)).collect()
            }
            _ => {
                let m = if wide { 3 } else { 1 };
                let tw = (w + 12.0) / m as f32;
                let mut v: Vec<_> = ENDS.iter().enumerate().map(|(i, k)| (Hit::Opt(opt(k.0)), rect((i % m) as f32 * tw, (i / m) as f32 * 72.0, tw - 12.0, 62.0))).collect();
                let y = ENDS.len().div_ceil(m) as f32 * 72.0 + 14.0;
                v.push((Hit::Head("GOOD TO KNOW"), rect(4.0, y, w, 22.0)));
                v.extend((0..tips(&self.s).len()).map(|i| (Hit::HelloTip(i), rect(0.0, y + 32.0 + i as f32 * 52.0, w, 46.0))));
                v
            }
        }
    }
    pub unsafe fn hello_draw(&self, p: &Pen, x: &SetWin, step: usize, hit: Hit, r: Rect) {
        let t = self.t;
        let hot = x.hit == hit;
        let (w, mid) = (r.r - r.l, (r.l + r.r) / 2.0);
        let switch = |s: Rect, on: bool| {
            p.fill(s, 11.0, if on { t.red } else { WHITE.a(0.13) });
            p.fill(rect(if on { s.r - 19.0 } else { s.l + 3.0 }, s.t + 3.0, 16.0, 16.0), 8.0, if on { WHITE } else { t.dim });
        };
        match hit {
            Hit::HelloSign => {
                p.neon(mid, r.t + 62.0, 112.0, &t, true);
                p.text("Your desktop, the way you like it", rect(r.l, r.t + 138.0, w, 26.0), 17.0, true, t.text, Al::C);
                p.text("Which language do you want?", rect(r.l, r.t + 166.0, w, 20.0), 13.0, false, t.dim, Al::C);
            }
            Hit::Choice(_, j) => {
                let on = crate::ar::on() == (j == 2);
                p.fill(r, 14.0, if on { t.red.a(0.22) } else { WHITE.a(if hot { 0.10 } else { 0.045 }) });
                p.stroke(r, 14.0, if on { t.red } else if hot { t.red.a(0.7) } else { WHITE.a(0.1) }, if on { 2.0 } else { 1.0 });
                p.text(if j == 2 { "العربية" } else { "\u{2060}English" }, r, 19.0, true, if on || hot { t.text } else { t.dim }, Al::C);
            }
            Hit::Card(i) => {
                let me = i == self.suit();
                p.fill(r, 12.0, if me { t.red.a(0.16) } else { WHITE.a(if hot { 0.10 } else { 0.045 }) });
                let b = rect(r.l + 8.0, r.t + 8.0, w - 16.0, r.b - r.t - 44.0);
                let z = ((b.r - b.l) / 250.0).min(1.0); // the small desktops are made for wide cards
                p.straight(b, || p.within((b.l, b.t), z, || crate::themes::art(p, i, rect(0.0, 0.0, (b.r - b.l) / z, (b.b - b.t) / z), t, &x.arts, me)));
                p.stroke(r, 12.0, if me { t.red } else if hot { t.red.a(0.7) } else { WHITE.a(0.1) }, if me { 2.0 } else { 1.0 });
                p.text(crate::themes::name(i), rect(r.l + 14.0, r.b - 34.0, w - 60.0, 32.0), 14.5, true, if me || hot { t.text } else { t.dim }, Al::L);
                if me { p.icon('\u{E73E}', rect(r.r - 40.0, r.b - 34.0, 30.0, 32.0), 15.0, t.red) }
            }
            Hit::Opt(i) => {
                let on = self.s.on(OPTS[i].0);
                p.fill(r, 12.0, if on { t.red.a(0.13) } else { WHITE.a(if hot { 0.09 } else { 0.045 }) });
                let card = parts(step).iter().find(|q| q.0 == OPTS[i].0);
                let Some(&(_, name, what)) = card else { return };
                let y = r.b - 52.0;
                if step != LAST {
                    let b = rect(r.l + 8.0, r.t + 8.0, w - 16.0, r.b - r.t - 66.0);
                    p.straight(b, || p.clip(b, || {
                        crate::themes::wall_art(p, self.suit(), fit(b), t, &x.arts);
                        p.fill(b, 0.0, Color(0.0, 0.0, 0.0, if on { 0.28 } else { 0.62 }));
                        scene(p, OPTS[i].0, b, &t, if on { 1.0 } else { 0.5 });
                    }));
                }
                p.stroke(r, 12.0, if on { t.red } else if hot { t.red.a(0.7) } else { WHITE.a(0.08) }, if on { 1.6 } else { 1.0 });
                p.text(name, rect(r.l + 14.0, y, w - 80.0, 20.0), 14.0, true, if on { t.text } else { t.dim }, Al::L);
                p.text(what, rect(r.l + 14.0, y + 21.0, w - 80.0, 18.0), 11.5, false, t.dim, Al::L);
                switch(rect(r.r - 56.0, y + 9.0, 42.0, 22.0), on);
            }
            Hit::HelloTip(i) => {
                let Some((sign, name, line)) = tips(&self.s).into_iter().nth(i) else { return };
                p.fill(r, 10.0, WHITE.a(0.035));
                p.icon(sign, rect(r.l + 8.0, r.t, 40.0, 46.0), 18.0, t.red);
                p.text(name, rect(r.l + 56.0, r.t, 180.0, 46.0), 13.5, true, t.text, Al::L);
                p.text(&line, rect(r.l + 240.0, r.t, w - 252.0, 46.0), 13.0, false, t.dim, Al::L);
            }
            Hit::Head(s) => p.text(s, r, 13.5, true, t.steel, Al::L),
            _ => {}
        }
    }
    /// What stands around it: the question above, the way on below
    pub unsafe fn hello_chrome(&self, p: &Pen, x: &SetWin, step: usize) {
        let (t, w) = (self.t, x.w);
        p.text(PAGES[step].0, rect(SIDE, HEAD - 6.0, w - SIDE * 2.0, 36.0), 25.0, true, t.text, Al::L);
        let say = if step == 0 && KNOWN.load(Relaxed) { "Your settings stay as they are. A quick look at all there is" } else { PAGES[step].1 };
        p.text(say, rect(SIDE, HEAD + 31.0, w - SIDE * 2.0, 22.0), 13.5, false, t.dim, Al::L);
        p.fill(rect(0.0, x.ht - FOOT, w, 1.0), 0.0, WHITE.a(0.07));
        let [(back, a), (next, b)] = x.feet();
        let hot = x.hit == back;
        p.fill(a, 12.0, WHITE.a(if hot { 0.13 } else { 0.06 }));
        p.text(if step == 0 { "SKIP" } else { "BACK" }, a, 13.5, true, if hot { t.text } else { t.dim }, Al::C);
        p.fill(b, 12.0, if x.hit == next { t.red } else { t.red.a(0.82) });
        p.text(if step == LAST { "START" } else { "NEXT" }, b, 14.5, true, WHITE, Al::C);
        let mut l = w / 2.0 - (PAGES.len() as f32 * 16.0 + 16.0) / 2.0;
        for i in 0..PAGES.len() { // where you are
            let z = if i == step { 24.0 } else { 8.0 };
            p.fill(rect(l, (a.t + a.b) / 2.0 - 4.0, z, 8.0), 4.0, if i <= step { t.red.a(if i == step { 1.0 } else { 0.5 }) } else { WHITE.a(0.16) });
            l += z + 8.0;
        }
    }
}
/// The whole picture over this box, its middle
fn fit(b: Rect) -> Rect { let (w, h) = (b.r - b.l, b.b - b.t); let high = (w * 9.0 / 16.0).max(h); let wide = high * 16.0 / 9.0; rect((b.l + b.r - wide) / 2.0, (b.t + b.b - high) / 2.0, wide, high) }

/// A small screen with only this part on it, where it really stands
unsafe fn scene(p: &Pen, k: &str, b: Rect, t: &Theme, a: f32) {
    let (w, h, mx) = (b.r - b.l, b.b - b.t, (b.l + b.r) / 2.0);
    let glass = Color(t.bg.0, t.bg.1, t.bg.2, 0.92 * a);
    let pane = |r: Rect, z: f32| { p.fill(r, z, glass); p.stroke(r, z, t.red.a(0.9 * a), 1.3) };
    let dots = [0xFF6A3D, 0x6C7BFF, 0x4FC3F7, 0xE27155, 0x7BE495, 0xFFD166].map(|c| hex(c).a(a));
    let line = |x: f32, y: f32, w: f32, c: Color| p.fill(rect(x, y, w, 4.0), 2.0, c);
    let dim = WHITE.a(0.30 * a);
    match k {
        "panel" => {
            let (pw, ph) = ((w * 0.62).min(190.0), h - 22.0);
            let r = rect(mx - pw / 2.0, b.t + 11.0, pw, ph);
            pane(r, 8.0);
            p.gradient(rect(r.l + 7.0, r.t + 7.0, pw - 14.0, ph * 0.36), 5.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.red.a(0.85 * a)), (1.0, t.steel.a(0.5 * a))]);
            let z = ((pw - 14.0 - 5.0 * 6.0) / 6.0).min((ph * 0.64 - 26.0) / 2.0);
            for i in 0..12 { p.fill(rect(r.l + 7.0 + (i % 6) as f32 * (pw - 14.0 - z) / 5.0, r.t + ph * 0.36 + 14.0 + (i / 6) as f32 * (z + 5.0), z, z), 4.0, dots[(i * 5 + i / 6) % 6]) }
        }
        "widget" => {
            let r = rect(b.r - 118.0, b.t + 12.0, 106.0, h - 24.0);
            pane(r, 9.0);
            p.text("12:45", rect(r.l, r.t + 3.0, 106.0, (r.b - r.t) * 0.46), 24.0, true, WHITE.a(a), Al::C);
            let y = r.t + (r.b - r.t) * 0.54;
            for (i, v) in [0.42, 0.70, 0.55].into_iter().enumerate() { let y = y + i as f32 * (r.b - y - 5.0) / 3.0; line(r.l + 13.0, y, 80.0, WHITE.a(0.14 * a)); line(r.l + 13.0, y, 80.0 * v, if i == 1 { t.steel.a(a) } else { t.red.a(a) }) }
        }
        "bar" => {
            let r = rect(b.l + 14.0, b.b - 34.0, w - 28.0, 24.0);
            pane(r, 8.0);
            for (i, c) in dots.into_iter().enumerate() { p.fill(rect(mx - 62.0 + i as f32 * 22.0, r.t + 5.5, 13.0, 13.0), 4.0, c) }
            p.neon(r.l + 15.0, r.t + 12.0, 14.0, &Theme { red: t.red.a(a), ..*t }, false);
            p.text("12:45", rect(r.r - 48.0, r.t, 42.0, 24.0), 10.5, true, WHITE.a(a), Al::C);
        }
        "notch" => {
            let (nw, nh) = ((w * 0.60).min(210.0), h * 0.62);
            let r = rect(mx - nw / 2.0, b.t - 12.0, nw, nh + 12.0);
            pane(r, 13.0);
            let z = (nh - 24.0).min(nw * 0.27);
            p.gradient(rect(r.l + 12.0, b.t + 11.0, z, z), 7.0, (r.l, b.t), (r.l + z, b.t + z), &[(0.0, t.red.a(a)), (1.0, t.steel.a(a))]);
            let x = r.l + z + 24.0;
            line(x, b.t + 15.0, nw * 0.28, WHITE.a(0.85 * a));
            line(x, b.t + 25.0, nw * 0.20, dim);
            line(x, b.t + nh - 20.0, r.r - x - 14.0, WHITE.a(0.14 * a));
            line(x, b.t + nh - 20.0, (r.r - x - 14.0) * 0.55, t.red.a(a));
            for i in 0..5 { let q = [8.0, 15.0, 11.0, 18.0, 9.0][i]; p.fill(rect(r.r - 40.0 + i as f32 * 6.0, b.t + 24.0 - q / 2.0, 3.0, q), 1.5, t.red.a(a)) }
        }
        "st" => {
            let (pw, ph) = ((w * 0.52).min(160.0), h - 30.0);
            let r = rect(mx - pw / 2.0, b.t + 10.0, pw, ph);
            pane(r, 8.0);
            p.fill(rect(r.l + 9.0, r.t + 9.0, pw - 18.0, 13.0), 6.5, WHITE.a(0.12 * a));
            p.icon('\u{E721}', rect(r.l + 11.0, r.t + 9.0, 13.0, 13.0), 7.0, WHITE.a(0.7 * a));
            let rows = (((ph - 34.0) / 19.0) as usize).clamp(1, 4);
            for i in 0..rows * 5 { p.fill(rect(r.l + 11.0 + (i % 5) as f32 * (pw - 22.0 - 13.0) / 4.0, r.t + 30.0 + (i / 5) as f32 * 19.0, 13.0, 13.0), 4.0, dots[(i * 5 + i / 5) % 6]) }
            p.fill(rect(b.l, b.b - 12.0, w, 12.0), 0.0, Color(0.0, 0.0, 0.0, 0.55 * a));
        }
        "ov" => {
            for (i, (s, v, c)) in [("144", 0.9, t.red), ("62%", 0.62, t.steel), ("58\u{b0}", 0.58, t.red)].into_iter().enumerate() {
                let (x, y) = (b.l + 36.0 + i as f32 * 56.0, b.t + 36.0);
                p.fill(rect(x - 23.0, y - 23.0, 46.0, 46.0), 23.0, Color(0.0, 0.0, 0.0, 0.45 * a));
                p.ring(x, y, 20.0, 3.5, 1.0, WHITE.a(0.16 * a));
                p.ring(x, y, 20.0, 3.5, v, c.a(a));
                p.text(s, rect(x - 20.0, y - 15.0, 40.0, 20.0), 12.0, true, WHITE.a(a), Al::C);
                p.text(["FPS", "GPU", "CPU"][i], rect(x - 20.0, y + 2.0, 40.0, 12.0), 7.5, true, WHITE.a(0.7 * a), Al::C);
            }
        }
        "tr" => {
            let (pw, y) = ((w - 60.0).min(290.0), b.t + h / 2.0);
            let (o, n) = (rect(mx - pw / 2.0, y - 33.0, pw, 27.0), rect(mx - pw / 2.0, y + 1.0, pw, 32.0));
            p.fill(o, 6.0, Color(0.0, 0.0, 0.0, 0.6 * a));
            p.text("冒険の準備はいいか？", o, 13.0, false, WHITE.a(0.6 * a), Al::C);
            pane(n, 7.0);
            p.text("Are you ready for the adventure?", n, 13.5, true, WHITE.a(a), Al::C);
        }
        "mic" => { // what comes in, and what the others hear
            let (n, y) = (((w - 90.0) / 7.0) as usize, b.t + h / 2.0);
            let from = mx - n as f32 * 3.5;
            for i in 0..n {
                let (x, half) = (i as f32, i * 2 < n);
                let voice = (x * 0.42).sin().abs() * (0.45 + 0.55 * (x * 0.13).sin().abs());
                let q = if half { voice * 0.55 + [0.35, 0.16, 0.42, 0.24, 0.5, 0.2][i % 6] } else { voice * 0.95 } * h * 0.55 + 3.0;
                p.fill(rect(from + x * 7.0 + if half { -14.0 } else { 14.0 }, y - q / 2.0, 3.6, q), 1.8, if half { WHITE.a(0.32 * a) } else { t.red.a(a) });
            }
            p.icon('\u{E720}', rect(mx - 14.0, y - 14.0, 28.0, 28.0), 18.0, WHITE.a(a));
        }
        _ => { // an equalizer
            let (n, pw) = (9, (w - 90.0).min(290.0));
            let up = |i: usize| [0.30, 0.22, 0.34, 0.52, 0.62, 0.55, 0.40, 0.28, 0.24][i];
            let at = |i: usize| [mx - pw / 2.0 + pw * i as f32 / (n - 1) as f32, b.t + 12.0 + (h - 24.0) * up(i)];
            for i in 0..n { let q = at(i); p.fill(rect(q[0] - 1.5, b.t + 12.0, 3.0, h - 24.0), 1.5, WHITE.a(0.13 * a)) }
            let l: Vec<[f32; 2]> = (0..=(n - 1) * 8).map(|j| { let (i, f) = (j / 8, j as f32 / 8.0 % 1.0); let (c, d) = (at(i), at((i + 1).min(n - 1))); let s = f * f * (3.0 - 2.0 * f); [c[0] + (d[0] - c[0]) * f, c[1] + (d[1] - c[1]) * s] }).collect();
            p.line(&l, 2.4, t.red.a(a));
            for i in 0..n { let q = at(i); p.fill(rect(q[0] - 5.0, q[1] - 5.0, 10.0, 10.0), 5.0, WHITE.a(a)) }
        }
    }
}

#[test]
fn every_part_has_its_switch() {
    for k in PARTS.iter().flat_map(|l| l.iter().map(|p| p.0)).chain(ENDS.iter().map(|p| p.0)) { assert!(OPTS.iter().any(|o| o.0 == k), "{k}") }
    let l = crate::ar::TEXTS;
    for s in PAGES.iter().flat_map(|p| [p.0, p.1]).chain(PARTS.iter().chain([&ENDS]).flat_map(|l| l.iter().flat_map(|p| [p.1, p.2]))) { assert!(l.lines().any(|x| x.split('\t').next() == Some(s)), "{s}") }
}
