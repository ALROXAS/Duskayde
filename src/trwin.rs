//! The Arabic over the game: a see-through window as small as the texts, clicks go through; and the page on which you draw where the subtitles are.
use crate::panel::TR;
use crate::{gfx::*, sound::Ev, store::{hex, Store, Theme}, tr::{self, Place, Shown, NOT, PICKS}};
use std::{mem::zeroed, path::PathBuf, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const WHITE: Color = Color(1.0, 1.0, 1.0, 1.0);
pub struct TrWin { h: HWND, _target: Com, _root: Visual, body: Visual, note: Option<(String, Instant)>, at: (i32, i32, i32, i32), was: Option<(Vec<Shown>, String, String)>, seen: bool }

/// Where one translation goes and how big its letters are: over the English, and only as much bigger as it must be
fn fit(o: &Shown, w: f32, size: f32, tall: &dyn Fn(f32, f32) -> f32) -> (Rect, f32) {
    let pad = (o.high * 0.35).clamp(6.0, 22.0);
    let (mut l, mut r) = (o.r[0] - pad, o.r[2] + pad);
    let room = o.r[3] - o.r[1] + pad * 1.2;
    let mut s = (o.high * 0.92 * size).max(11.0);
    let mut need = tall(s, r - l - pad * 2.0);
    if need > room { // first a little wider, then a little smaller, and only then taller
        let more = ((r - l) * 0.3).max(o.high * 4.0);
        if o.mid { l -= more / 2.0; r += more / 2.0 } else { r += more }
        need = tall(s, r - l - pad * 2.0);
        let least = s * 0.78;
        while need > room && s * 0.94 >= least { s *= 0.94; need = tall(s, r - l - pad * 2.0) }
    }
    if l < 0.0 { (l, r) = (0.0, r - l) }
    if r > w { (l, r) = ((l - (r - w)).max(0.0), w) }
    let (mid, h) = ((o.r[1] + o.r[3]) / 2.0, need.max(room));
    (Rect { l, t: mid - h / 2.0, r, b: mid + h / 2.0 }, s)
}

/// How it looks: yours from the settings
struct Style { font: String, ink: Color, bx: Color, edge: Option<Color>, size: f32, dark: f32, round: f32, place: String, both: bool }
fn style(s: &Store, t: Theme) -> Style {
    let own = |k: &str, d: Color| u32::from_str_radix(s.text(k), 16).map_or(d, hex);
    Style { font: s.text("tr_font").into(), ink: own("tr_c1", WHITE), bx: own("tr_c2", Color(t.bg.0 * 0.8, t.bg.1 * 0.8, t.bg.2 * 0.8, 1.0)), edge: s.on("tr_edge").then(|| own("tr_c3", t.red)),
        size: s.num("tr_size", 100.0) / 100.0, dark: s.num("tr_dark", 90.0) / 100.0, round: s.num("tr_round", 14.0), place: s.text("tr_where").into(), both: s.on("tr_both") }
}
impl Style {
    fn key(&self) -> String { format!("{} {:?} {:?} {:?} {} {} {} {} {}", self.font, self.ink, self.bx, self.edge, self.size, self.dark, self.round, self.place, self.both) }
    /// The small English above it, with its room
    unsafe fn en(&self, g: &Gfx, en: &str, z: f32, w: f32) -> f32 { if self.both && !en.is_empty() { g.para_height(en, z * 0.6, false, false, w) + z * 0.2 } else { 0.0 } }
    unsafe fn tall(&self, g: &Gfx, ar: &str, en: &str, z: f32, w: f32) -> f32 { g.said_height(&self.font, ar, z, w) + self.en(g, en, z, w) }
    unsafe fn draw(&self, g: &Gfx, p: &Pen, r: Rect, z: f32, ar: &str, en: &str, mid: bool, k: f32) {
        let q = (self.round * k).min((r.b - r.t) / 2.0);
        p.fill(r, q, self.bx.a(self.dark));
        if let Some(c) = self.edge { p.stroke(r, q, c.a(0.55), 1.2) }
        let (l, w) = (r.l + 6.0, r.r - r.l - 12.0);
        let (e, h) = (self.en(g, en, z, w), g.said_height(&self.font, ar, z, w));
        let y = r.t + ((r.b - r.t) - h - e) / 2.0;
        let o = if self.dark < 0.5 { 1.6 * k } else { 0.0 };
        if e > 0.0 { // in the middle when it is one line, else from its own side
            let z = z * 0.6;
            let one = g.width(en, z, false);
            let x = if mid && one < w { l + (w - one) / 2.0 } else { l };
            let b = Rect { l: x, t: y, r: l + w + 2.0, b: y + e + 4.0 };
            if o > 0.0 { for d in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o)] { p.para(en, Rect { l: b.l + d.0, t: b.t + d.1, r: b.r + d.0, b: b.b + d.1 }, z, false, Color(0.0, 0.0, 0.0, 0.8), false) } }
            p.para(en, b, z, false, self.ink.a(0.7), false);
        }
        p.said(&self.font, ar, Rect { l, t: y + e, r: l + w, b: y + e + h + 4.0 }, z, self.ink, mid, o);
    }
}
/// One sentence as it will look, for the settings
pub unsafe fn sample(g: &Gfx, p: &Pen, s: &Store, t: Theme, r: Rect) {
    const EN: &str = "Detective, so what do you think of the factory?";
    let ar = crate::tongues::now().sample;
    let y = style(s, t);
    let (z, w) = (24.0 * y.size, ((r.r - r.l) * 0.72).min(520.0 * y.size.max(1.0)).min(r.r - r.l - 30.0));
    let h = (y.tall(g, ar, EN, z, w - 12.0) + 14.0).min(r.b - r.t - 8.0);
    let (x, m) = ((r.l + r.r - w) / 2.0, (r.t + r.b) / 2.0);
    y.draw(g, p, Rect { l: x, t: m - h / 2.0, r: x + w, b: m + h / 2.0 }, z, ar, EN, true, 0.7);
}

impl TrWin {
    pub unsafe fn new(g: &Gfx, test: bool) -> TrWin {
        let cls = wide(if test { "DuskaydeTranslateTest" } else { "DuskaydeTranslate" });
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        (wc.hInstance, wc.lpszClassName) = (inst, cls.as_ptr());
        wc.lpfnWndProc = Some(DefWindowProcW);
        RegisterClassW(&wc);
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED, cls.as_ptr(), wide("Duskayde Translate").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
        SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        let hid = SetWindowDisplayAffinity(h, 0x11) != 0;
        if test { if let Some(d) = crate::tune::test() { let _ = std::fs::write(d.join("hidden.txt"), if hid { "yes" } else { "no" }); } SetWindowDisplayAffinity(h, 0); } // not in pictures of the screen: so it reads the English under it, not its own Arabic
        let (root, body) = (g.visual(), g.visual());
        root.add(&body);
        let _target = g.attach(h, &root);
        TrWin { h, _target, _root: root, body, note: None, at: (0, 0, 0, 0), was: None, seen: false }
    }
    pub unsafe fn close(&self) { DestroyWindow(self.h); }
    /// Says something short at the top of the game
    pub fn say(&mut self, t: &str, at: (i32, i32, i32, i32)) { self.note = Some((t.into(), Instant::now())); self.at = at }
    pub unsafe fn draw(&mut self, g: &Gfx, s: &Store, t: Theme, at: Option<(i32, i32, i32, i32)>) {
        if self.note.as_ref().is_some_and(|n| n.1.elapsed().as_millis() > 2200) { self.note = None }
        let l = if at.is_some() { tr::shown() } else { vec![] };
        if let Some(a) = at { self.at = a }
        let note = self.note.as_ref().map_or(String::new(), |n| n.0.clone());
        if l.is_empty() && note.is_empty() {
            if self.seen { ShowWindow(self.h, SW_HIDE); self.seen = false }
            self.was = None;
            return;
        }
        let y = style(s, t);
        let now = Some((l, note, y.key()));
        if self.seen && self.was == now { return; }
        let (l, note, _) = now.as_ref().unwrap();
        let (x0, y0, w, h) = self.at;
        let (w, h, k) = (w as f32, h as f32, (h as f32 / 1440.0).max(0.6));
        let strip = matches!(y.place.as_str(), "top" | "low");
        let mut boxes: Vec<(Rect, f32, &Shown, bool)> = l.iter().filter(|o| !strip || o.pick).map(|o| {
            let (mut r, z) = fit(o, w, y.size, &|z, wd| y.tall(g, &o.text, &o.en, z, wd));
            let hi = r.b - r.t;
            if !o.pick { match y.place.as_str() { // answers stay on their lines, else nobody knows which is which
                "up" => { r.t = (o.r[1] - 8.0 * k - hi).max(0.0); r.b = r.t + hi }
                "down" => { r.b = (o.r[3] + 8.0 * k + hi).min(h); r.t = r.b - hi }
                _ => {}
            } }
            (r, z, o, o.mid)
        }).collect();
        if strip {
            let mut said: Vec<&Shown> = l.iter().filter(|o| !o.pick).collect();
            said.sort_by(|a, b| a.r[1].total_cmp(&b.r[1]));
            let wd = w * 0.62;
            let made: Vec<_> = said.iter().map(|o| { let z = (o.high * 0.92 * y.size).max(11.0); (z, y.tall(g, &o.text, &o.en, z, wd - 12.0) + 18.0 * k, *o) }).collect();
            let all: f32 = made.iter().map(|m| m.1 + 8.0 * k).sum();
            let mut at = if y.place == "top" { h * 0.05 } else { h * 0.97 - all };
            for (z, hi, o) in made { boxes.push((Rect { l: (w - wd) / 2.0, t: at, r: (w + wd) / 2.0, b: at + hi }, z, o, true)); at += hi + 8.0 * k }
        }
        // two that grew into each other: the upper one makes room
        boxes.sort_by(|a, b| a.0.t.total_cmp(&b.0.t));
        for i in (1..boxes.len()).rev() {
            let (b, a) = (boxes[i].0, &mut boxes[i - 1].0);
            let d = a.b + 4.0 - b.t;
            if d > 0.0 && a.l < b.r && a.r > b.l { a.t -= d; a.b -= d }
        }
        let chip = (!note.is_empty()).then(|| { let q = g.width(note, 17.0 * k, true) + 44.0 * k; rect((w - q) / 2.0, 26.0 * k, q, 40.0 * k) });
        let all = boxes.iter().map(|b| b.0).chain(chip).reduce(|a, b| Rect { l: a.l.min(b.l), t: a.t.min(b.t), r: a.r.max(b.r), b: a.b.max(b.b) }).unwrap();
        let (ox, oy) = ((all.l - 2.0).floor().max(0.0), (all.t - 2.0).floor().max(0.0));
        let (pw, ph) = ((all.r + 2.0).min(w).ceil() - ox, (all.b + 2.0).min(h).ceil() - oy);
        g.paint(&self.body, pw, ph, 1.0, |p| {
            for (r, z, o, mid) in &boxes { y.draw(g, p, Rect { l: r.l - ox, t: r.t - oy, r: r.r - ox, b: r.b - oy }, *z, &o.text, &o.en, *mid, k) }
            if let Some(r) = chip {
                let r = Rect { l: r.l - ox, t: r.t - oy, r: r.r - ox, b: r.b - oy };
                p.fill(r, (r.b - r.t) / 2.0, t.bg.a(0.92));
                p.stroke(r, (r.b - r.t) / 2.0, t.red.a(0.8), 1.4);
                p.text(note, r, 17.0 * k, true, t.text, Al::C);
            }
        });
        g.commit();
        SetWindowPos(self.h, HWND_TOPMOST, x0 + ox as i32, y0 + oy as i32, pw as i32, ph as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        (self.seen, self.was) = (true, now);
    }
}

// ---------------------------------------------------------------- where the subtitles are
pub const NAMES: [(&str, &str, u32); 3] = [("SUBTITLES", "What they say", 0x3FE07A), ("ANSWERS", "Lines you choose from", 0x5B8CFF), ("LEAVE OUT", "Never read this", 0xFF3B4E)];
pub struct Picker { pub h: HWND, _target: Com, _root: Visual, body: Visual, l: Vec<Place>, kind: u8, from: Option<(f32, f32)>, to: (f32, f32), w: f32, ht: f32, exe: String, game: HWND, data: PathBuf, pic: Option<Com> }
/// The same place once more: the new box is meant instead of the old one
fn redrawn(old: &Place, new: &Place) -> bool {
    let part = |a: &[f32; 4]| (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0);
    let (a, b) = (&old.r, &new.r);
    let both = part(&[a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]);
    old.kind == new.kind && both > 0.5 * part(a).min(part(b))
}
impl Picker {
    pub unsafe fn new(g: &Gfx, test: bool, game: &tr::Game, data: PathBuf, kind: u8) -> Picker {
        // a still picture: the game may go on, the sentence stays
        let pic = tr::picture(game).and_then(|s| g.bitmap(&Pix { w: s.w as u32, h: s.h as u32, d: s.d }));
        let cls = wide(if test { "DuskaydePlacesTest" } else { "DuskaydePlaces" });
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        (wc.hInstance, wc.lpszClassName, wc.hCursor) = (inst, cls.as_ptr(), LoadCursorW(null_mut(), IDC_CROSS));
        wc.lpfnWndProc = Some(pickproc);
        RegisterClassW(&wc);
        let (x, y, w, h) = game.at;
        let hw = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, cls.as_ptr(), wide("Duskayde Places").as_ptr(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), inst, null());
        let (root, body) = (g.visual(), g.visual());
        root.add(&body);
        let _target = g.attach(hw, &root);
        let l = tr::places(&data, &game.exe);
        Picker { h: hw, _target, _root: root, body, l, kind, from: None, to: (0.0, 0.0), w: w as f32, ht: h as f32, exe: game.exe.clone(), game: game.hwnd as HWND, data, pic }
    }
    pub unsafe fn open(&self) { ClipCursor(null()); ShowWindow(self.h, SW_SHOW); SetForegroundWindow(self.h); SetFocus(self.h); }
    fn k(&self) -> f32 { (self.ht / 1440.0).max(0.6) }
    /// The buttons at the top: three kinds, empty, done
    fn buttons(&self) -> [Rect; 5] {
        let k = self.k();
        let (w, gap) = ([176.0, 176.0, 176.0, 110.0, 120.0], 10.0);
        let mut x = (self.w / k - w.iter().sum::<f32>() - gap * 4.0) / 2.0;
        w.map(|b| { let r = rect(x * k, 62.0 * k, b * k, 54.0 * k); x += b + gap; r })
    }
    fn dots(&self, p: &Place) -> Rect { Rect { l: p.r[0] * self.w, t: p.r[1] * self.ht, r: p.r[2] * self.w, b: p.r[3] * self.ht } }
    fn cross(&self, r: Rect) -> Rect { let k = self.k(); rect(r.r - 34.0 * k, r.t + 6.0 * k, 28.0 * k, 28.0 * k) }
    fn drawn(&self) -> Option<Place> {
        let f = self.from?;
        let r = [f.0.min(self.to.0) / self.w, f.1.min(self.to.1) / self.ht, f.0.max(self.to.0) / self.w, f.1.max(self.to.1) / self.ht].map(|x| x.clamp(0.0, 1.0));
        ((r[2] - r[0]) * self.w > 24.0 && (r[3] - r[1]) * self.ht > 14.0).then_some(Place { kind: self.kind, r })
    }
    pub unsafe fn draw(&self, g: &Gfx, t: Theme) {
        let k = self.k();
        g.paint(&self.body, self.w, self.ht, 1.0, |p| {
            if let Some(b) = &self.pic { p.image(b, rect(0.0, 0.0, self.w, self.ht), 1.0) }
            p.fill(rect(0.0, 0.0, self.w, self.ht), 0.0, Color(0.0, 0.0, 0.0, if self.pic.is_some() { 0.30 } else { 0.45 }));
            let new = self.drawn();
            for (i, z) in self.l.iter().chain(&new).enumerate() {
                let (r, c) = (self.dots(z), hex(NAMES[z.kind as usize].2));
                p.fill(r, 6.0 * k, c.a(0.18));
                p.stroke(r, 6.0 * k, c, 2.0 * k);
                let n = NAMES[z.kind as usize].0;
                p.edged("Bahnschrift", n, rect(r.l + 10.0 * k, r.t + 6.0 * k, 300.0 * k, 24.0 * k), 16.0 * k, true, c, Al::L, 1.5 * k, Color(0.0, 0.0, 0.0, 0.9));
                if i < self.l.len() { let x = self.cross(r); p.fill(x, 14.0 * k, Color(0.0, 0.0, 0.0, 0.75)); p.icon('\u{E711}', x, 12.0 * k, WHITE) }
            }
            let b = self.buttons();
            let bar = Rect { l: b[0].l - 18.0 * k, t: 14.0 * k, r: b[4].r + 18.0 * k, b: b[4].b + 14.0 * k };
            p.fill(bar, 16.0 * k, t.bg.a(0.95));
            p.stroke(bar, 16.0 * k, t.red.a(0.6), 1.4);
            p.text("DRAW A BOX AROUND THE TEXT, A LITTLE BIGGER THAN IT", Rect { b: 58.0 * k, t: 24.0 * k, ..bar }, 17.0 * k, true, t.text, Al::C);
            for (i, r) in b.iter().enumerate() {
                let on = i == self.kind as usize;
                if i < 3 {
                    let c = hex(NAMES[i].2);
                    p.fill(*r, 10.0 * k, if on { c.a(0.30) } else { WHITE.a(0.07) });
                    p.stroke(*r, 10.0 * k, if on { c } else { WHITE.a(0.12) }, if on { 2.0 } else { 1.0 } * k);
                    p.text(&format!("{}  {}", i + 1, NAMES[i].0), rect(r.l, r.t + 6.0 * k, r.r - r.l, 24.0 * k), 15.0 * k, true, if on { WHITE } else { t.text }, Al::C);
                    p.text(NAMES[i].1, rect(r.l, r.t + 28.0 * k, r.r - r.l, 18.0 * k), 11.5 * k, false, t.dim, Al::C);
                } else {
                    p.fill(*r, 10.0 * k, if i == 4 { t.red } else { WHITE.a(0.10) });
                    p.text(if i == 4 { "DONE" } else { "REMOVE ALL" }, *r, 14.0 * k, true, WHITE, Al::C);
                }
            }
        });
        g.commit();
    }
    /// true = finished
    unsafe fn press(&mut self, x: f32, y: f32) -> bool {
        let inn = |r: &Rect| x >= r.l && x < r.r && y >= r.t && y < r.b;
        if let Some(i) = self.buttons().iter().position(inn) {
            match i { 3 => self.l.clear(), 4 => return true, _ => self.kind = i as u8 }
        } else if let Some(i) = (0..self.l.len()).rev().find(|i| inn(&self.cross(self.dots(&self.l[*i])))) { self.l.remove(i); }
        else { (self.from, self.to) = (Some((x, y)), (x, y)); SetCapture(self.h); }
        false
    }
    unsafe fn release(&mut self) { if let Some(p) = self.drawn() { self.l.retain(|o| !redrawn(o, &p)); if self.l.len() < 12 { self.l.push(p) } } self.from = None; ReleaseCapture(); }
    pub unsafe fn done(self) { tr::places_put(&self.data, &self.exe, &self.l); DestroyWindow(self.h); if IsWindow(self.game) != 0 { SetForegroundWindow(self.game); } }
}
unsafe extern "system" fn pickproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let q = &raw mut crate::P;
    if (*q).is_null() { return DefWindowProcW(h, m, wp, lp); }
    let p = &mut **q;
    let Some(k) = p.places.as_mut().filter(|k| k.h == h) else { return DefWindowProcW(h, m, wp, lp) };
    let (x, y) = ((lp & 0xffff) as i16 as f32, (lp >> 16 & 0xffff) as i16 as f32);
    let mut end = false;
    match m {
        WM_LBUTTONDOWN => end = k.press(x, y),
        WM_MOUSEMOVE if k.from.is_some() => k.to = (x, y),
        WM_LBUTTONUP if k.from.is_some() => { k.to = (x, y); k.release() }
        WM_KEYDOWN => match wp as u32 { 27 | 13 => end = true, n @ 0x31..=0x33 => k.kind = (n - 0x31) as u8, _ => return 0 },
        WM_CLOSE => end = true,
        WM_KILLFOCUS if wp != 0 || k.from.is_none() => return 0,
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    if end { p.places_done() } else { k.draw(&p.g, p.tt[TR]) }
    0
}
const _: (u8, u8) = (PICKS, NOT);

impl crate::panel::Panel {
    fn tr_front(&self) -> Option<(i32, i32, i32, i32)> { self.tr_game.as_ref().map(|g| g.at) }
    /// The file name without what programmers put around it
    pub fn tr_name(&self, exe: &str) -> String {
        let mut n = exe.trim_end_matches(".exe").to_string();
        for x in ["-win64-shipping", "-wingdk-shipping", "client", "_x64", "-win64"] { n = n.trim_end_matches(x).to_string() }
        let same = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        let k = same(&n);
        self.s.apps("Games").into_iter().map(|a| a.name).find(|a| { let a = same(a); a.len() > 3 && k.len() > 3 && (a.starts_with(&k) || k.starts_with(&a)) }).unwrap_or(n).to_uppercase()
    }
    /// Twice a second and when another window comes to the front: which game is it?
    pub unsafe fn tr_step(&mut self, f: Option<&crate::game::Front>) {
        tr::pace(&self.s);
        if let Some(t) = self.tr_wait { // asked for on the page: the game comes to the front first, and Duskayde goes out of its picture
            let there = f.is_some_and(|f| self.tr_seen.as_ref().is_some_and(|g| g.hwnd == f.hwnd as isize));
            if there && t.elapsed().as_millis() > 350 || t.elapsed().as_millis() > 2500 { self.tr_wait = None; return self.places_open() }
        }
        if !self.s.on("tr") { if tr::on() { tr::stop() } if let Some(w) = self.trwin.take() { w.close() } return; }
        // the keyboard is somewhere else, like in a chat on the other screen, but you still see the game
        let there = if tr::on() && f.is_none_or(|f| f.exe != self.tr_for || self.s.no_games().any(|b| b == f.exe)) { self.tr_look(f) } else { None };
        let f = there.as_ref().or(f);
        if let Some(f) = f {
            let me = |f: &crate::game::Front| tr::Game { hwnd: f.hwnd as isize, exe: f.exe.clone(), at: (f.screen.left, f.screen.top, f.screen.right - f.screen.left, f.screen.bottom - f.screen.top) };
            let new = self.tr_seen.as_ref().is_none_or(|g| g.hwnd != f.hwnd as isize || g.exe != f.exe);
            let free = !self.s.no_games().any(|b| b == f.exe);
            if f.full && free || f.exe == self.tr_for { if new { self.tr_places = tr::places(&self.s.dir, &f.exe) } self.tr_seen = Some(me(f)); self.tr_game = self.tr_seen.clone() } else { self.tr_game = None }
            if new && self.tr_game.is_some() && !tr::on() && self.s.on("tr_auto") && (!self.tr_places.is_empty() || self.s.text("tr_known").split('|').any(|x| x == f.exe)) && self.tr_no != f.exe { self.tr_switch(true) }
        } else { self.tr_game = None }
        if tr::on() { tr::game(self.tr_game.clone(), self.tr_places.clone()) }
        self.tr_draw();
    }
    /// The game on a screen when what is in front is none
    unsafe fn tr_look(&self, f: Option<&crate::game::Front>) -> Option<crate::game::Front> {
        let no: Vec<&str> = self.s.no_games().collect();
        if f.is_some_and(|f| f.full && !no.contains(&f.exe.as_str())) { return None; }
        crate::game::seen(self.playing().map_or(0, |p| p.0), &no)
    }
    pub unsafe fn tr_draw(&mut self) {
        let at = if tr::on() { self.tr_front() } else { None };
        if let Some(w) = &mut self.trwin { w.draw(&self.g, &self.s, self.tt[TR], at) }
    }
    pub unsafe fn tr_news(&mut self) {
        self.tr_draw();
        if self.li.again && crate::tr::files().is_some() { self.li.again = false; self.tr_switch(true) } // it was on when you picked a language that had to come first
        if self.listed() && self.tab == crate::panel::TRANS { self.list_show() }
    }
    pub unsafe fn tr_switch(&mut self, on: bool) {
        if on { tr::start(&self.s.dir) } else { tr::stop(); self.tr_no = self.tr_game.as_ref().map_or(String::new(), |g| g.exe.clone()) }
        if self.trwin.is_none() { self.trwin = Some(TrWin::new(&self.g, self.testing)) }
        if let Some(e) = self.tr_game.as_ref().map(|g| g.exe.clone()).filter(|e| on && !self.s.text("tr_known").split('|').any(|x| x == e)) { let l = format!("{}|{e}", self.s.text("tr_known")); self.s.put("tr_known", l.trim_start_matches('|').into()) }
        let tip = if self.tr_places.is_empty() && !self.s.on("tr_smart") && self.s.on("k_trput") { let (m, k) = self.s.hotkey(8); crate::panel::key_name(m, k).map(|k| format!("TRANSLATION ON   \u{b7}   {k}: SHOW IT THE SUBTITLES")) } else { None };
        let say = match (on, tr::on()) { (true, false) => "FIRST PRESS DOWNLOAD ON THE TRANSLATE PAGE", (true, true) => "TRANSLATION ON", _ => "TRANSLATION OFF" };
        let at = self.tr_front();
        if let (Some(w), Some(at)) = (&mut self.trwin, at) { w.say(tip.as_deref().filter(|_| on && tr::on()).unwrap_or(say), at) }
        if tr::on() { tr::game(self.tr_game.clone(), self.tr_places.clone()) }
        self.play(if on { Ev::On } else { Ev::Off });
        self.tr_news();
    }
    /// The keys: on and off over what is in front, the whole screen, the places
    pub unsafe fn tr_key(&mut self, i: usize) {
        let f = crate::game::front().or_else(|| crate::start::came_from());
        let g = self.tr_look(f.as_ref());
        crate::start::wrote(&self.s.dir, &format!("translate key {i}: was {}, in front {:?}, game seen {:?}", if tr::on() { "on" } else { "off" }, f.as_ref().map(|f| &f.exe), g.as_ref().map(|f| &f.exe)));
        if let (Some(f), false) = (g.or(f), tr::on()) { self.tr_for = f.exe.clone(); self.tr_step(Some(&f)) }
        match i {
            0 => self.tr_switch(!tr::on()),
            1 => {
                if !tr::on() { self.tr_switch(true) }
                let w = tr::flip_whole();
                let at = self.tr_front();
                if let (Some(t), Some(at)) = (&mut self.trwin, at) { t.say(if w { "READS THE WHOLE SCREEN" } else { "ONLY WHAT THEY SAY" }, at) }
                self.tr_draw();
            }
            _ => { self.tr_kind = 0; self.places_open() }
        }
    }
    /// From the page: false = no game seen yet
    pub unsafe fn places_ask(&mut self, kind: u8) -> bool {
        let Some(g) = self.tr_seen.as_ref().map(|g| g.hwnd as HWND).filter(|g| IsWindow(*g) != 0) else { return false };
        if IsIconic(g) != 0 { ShowWindow(g, SW_RESTORE); }
        SetForegroundWindow(g);
        (self.tr_kind, self.tr_wait) = (kind, Some(Instant::now()));
        true
    }
    pub unsafe fn places_open(&mut self) {
        if self.places.is_some() { return self.places_done(); }
        let Some(g) = self.tr_seen.clone().filter(|g| IsWindow(g.hwnd as HWND) != 0) else { return };
        if IsIconic(g.hwnd as HWND) != 0 { ShowWindow(g.hwnd as HWND, SW_RESTORE); }
        if self.tr_game.is_none() { SetForegroundWindow(g.hwnd as HWND); }
        let p = Picker::new(&self.g, self.testing, &g, self.s.dir.clone(), self.tr_kind);
        p.draw(&self.g, self.tt[TR]);
        self.places = Some(p);
        if let Some(p) = &self.places { p.open() }
        self.tr_game = None;
        tr::game(None, vec![]);
        self.tr_draw();
    }
    pub unsafe fn places_done(&mut self) {
        let Some(p) = self.places.take() else { return };
        let exe = p.exe.clone();
        let drew = |l: &[Place]| l.iter().filter(|p| p.kind != NOT).copied().collect::<Vec<_>>();
        let old = drew(&tr::places(&self.s.dir, &exe));
        p.done();
        self.tr_places = tr::places(&self.s.dir, &exe);
        let new = drew(&self.tr_places);
        if !new.is_empty() && new != old && self.s.on("tr_smart") { self.s.flip("tr_smart") } // you showed it where: so it reads there
        self.tr_for = exe;
        if !self.tr_places.is_empty() && !tr::on() { self.tr_switch(true) } // that is what they are for
        self.tr_news();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_place_drawn_again() {
        let p = |kind, r| Place { kind, r };
        assert!(redrawn(&p(0, [0.2, 0.8, 0.8, 0.95]), &p(0, [0.22, 0.78, 0.78, 0.94])));
        assert!(!redrawn(&p(0, [0.2, 0.8, 0.8, 0.95]), &p(1, [0.22, 0.78, 0.78, 0.94])));
        assert!(!redrawn(&p(0, [0.2, 0.8, 0.8, 0.95]), &p(0, [0.2, 0.1, 0.8, 0.2])));
    }
    #[test]
    fn fits_over_the_english() {
        let o = |r: [f32; 4], mid| Shown { r, high: 30.0, mid, pick: false, text: String::new(), en: String::new() };
        // as if every letter were half as wide as high and there are n of them
        let tall = |n: f32| move |z: f32, w: f32| ((n * z * 0.5) / w).ceil().max(1.0) * z * 1.35;
        let (r, _) = fit(&o([800.0, 1200.0, 1700.0, 1230.0], true), 2560.0, 1.0, &tall(40.0));
        assert!(r.l <= 800.0 && r.r >= 1700.0 && r.t <= 1200.0 && r.b >= 1230.0, "{r:?}");
        let (r, _) = fit(&o([2300.0, 700.0, 2500.0, 730.0], false), 2560.0, 1.0, &tall(90.0));
        assert!(r.r <= 2560.0 && r.l >= 0.0 && r.l <= 2300.0 && r.b - r.t > 60.0, "{r:?}");
        let (r, _) = fit(&o([0.0, 700.0, 200.0, 730.0], true), 2560.0, 1.0, &tall(90.0));
        assert!(r.l >= 0.0 && r.r >= 200.0, "{r:?}");
    }
}
