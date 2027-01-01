//! THEMES: the whole desktop in one click, DUSKAYDE, PIXEL or EMBER. And the small pictures of the settings: the themes, and every background.
use crate::{gfx::*, panel::{Panel, WHITE}, pixel::Dots, store::{hex, Theme}};

/// The themes: name, what it is, its parts, where the parts you had are kept, what they need, the colours that come with it
struct Suit { name: &'static str, say: &'static str, parts: &'static [&'static str], was: &'static str, need: &'static [(&'static str, &'static str)], colour: &'static str }
const SUITS: [Suit; 8] = [
    Suit { name: "DUSKAYDE", say: "Round, glowing, your own wallpaper", parts: &[], was: "", need: &[], colour: "" },
    Suit { name: "PIXEL", say: "Big dots: boxes, taskbar, a lake that moves", parts: &["px", "px_wall", "px_bar"], was: "px_was", need: &[("px", "widget"), ("px_bar", "bar")], colour: "" },
    Suit { name: "EMBER", say: "Castle, eclipse, torches and a bonfire", parts: &["em", "em_wall", "em_bar"], was: "em_was", need: &[("em", "widget"), ("em_bar", "bar")], colour: "Ember" },
    Suit { name: "INK", say: "River, cranes and lanterns on old paper", parts: &["in", "in_wall", "in_bar"], was: "in_was", need: &[("in", "widget"), ("in_bar", "bar")], colour: "Ink" },
    Suit { name: "STAINED", say: "Coloured glass and northern lights", parts: &["sg", "sg_wall", "sg_bar"], was: "sg_was", need: &[("sg", "widget"), ("sg_bar", "bar")], colour: "Stained" },
    Suit { name: "UPROAR", say: "A red poster, its city moves with your sound", parts: &["rt", "rt_wall", "rt_bar"], was: "rt_was", need: &[("rt", "widget"), ("rt_bar", "bar")], colour: "Uproar" },
    Suit { name: "GALAXY", say: "A spiral of stars, one star for each task", parts: &["gx", "gx_wall", "gx_bar"], was: "gx_was", need: &[("gx", "widget"), ("gx_bar", "bar")], colour: "Galaxy" },
    Suit { name: "AFTERGLOW", say: "Last light over dunes, in your wallpaper's colours", parts: &["ag", "ag_wall", "ag_bar"], was: "ag_was", need: &[("ag", "widget"), ("ag_bar", "bar")], colour: "Afterglow" },
];
pub const COUNT: usize = SUITS.len();
pub fn name(i: usize) -> &'static str { SUITS[i].name }
pub fn say(i: usize) -> &'static str { SUITS[i].say }
/// The switch of its boxes
pub fn boxes(i: usize) -> &'static str { SUITS[i].parts.first().unwrap_or(&"dk") }
/// The switch of its background
pub fn wall(i: usize) -> &'static str { SUITS[i].parts.get(1).unwrap_or(&"px_wall") }
/// The switch of its taskbar
pub fn bar(i: usize) -> &'static str { SUITS[i].parts.get(2).unwrap_or(&"") }
pub fn part(i: usize, k: &str) -> bool { SUITS[i].parts.contains(&k) }
/// Which theme it is: the one with a part of it on. What is mixed in (mix.rs) does not count
pub fn suit(s: &crate::store::Store) -> usize { SUITS.iter().position(|x| x.parts.iter().any(|k| s.on(k))).unwrap_or(0) }
impl Panel {
    pub fn suit(&self) -> usize { suit(&self.s) }
    /// The parts you had chosen come back with their theme, and what it had to switch on goes with it
    pub unsafe fn theme_pick(&mut self, i: usize) {
        let now = self.suit();
        if i == now { return; }
        let had_boxes = self.s.on(boxes(now));
        if now > 0 { // the old one goes
            let o = &SUITS[now];
            let was: Vec<&str> = o.parts.iter().copied().filter(|k| self.s.on(k)).collect();
            for k in &was { self.s.flip(k) }
            self.s.put(o.was, was.join(" "));
            let brought: Vec<String> = self.s.text("px_brought").split(' ').filter(|k| matches!(*k, "widget" | "bar")).map(|k| k.into()).collect();
            for k in brought { if self.s.on(&k) { self.s.flip(&k) } }
            self.s.put("px_brought", String::new());
            if !o.colour.is_empty() && self.s.theme_name() == o.colour { let c = self.s.text("theme_was").to_string(); if c.is_empty() { self.s.set.remove("theme"); self.s.save() } else { self.s.put("theme", c) } }
        }
        crate::paint::theme_comes(&mut self.s, i);
        // AFTERGLOW dresses the notch too; the look it had comes back with the next theme
        if now == crate::dusk::SUIT && self.s.text("notch_design") == "afterglow" { let l = self.s.text("notch_before").to_string(); self.s.put("notch_design", l) }
        if i == crate::dusk::SUIT && self.s.text("notch_design") != "afterglow" { let l = self.s.text("notch_design").to_string(); self.s.put("notch_before", l); self.s.put("notch_design", "afterglow".into()) }
        let o = &SUITS[i];
        if i == 0 { if had_boxes && self.s.text("dk").is_empty() { self.s.put("dk", "1".into()) } } // your boxes come along, in the other look
        else {
            let was: Vec<String> = self.s.text(o.was).split(' ').filter(|k| o.parts.contains(k)).map(|k| k.into()).collect();
            let want = if was.is_empty() { o.parts.iter().map(|k| k.to_string()).collect() } else { was };
            let need = o.need.iter().filter(|(a, b)| want.iter().any(|w| w == a) && !self.s.on(b)).map(|x| x.1).collect::<Vec<_>>();
            for k in want.iter().map(|k| k.as_str()).chain(need.iter().copied()) { self.s.flip(k) }
            self.s.put("px_brought", need.join(" "));
            if !o.colour.is_empty() { let c = self.s.set.get("theme").cloned().unwrap_or_default(); self.s.put("theme_was", c); self.s.put("theme", o.colour.into()) }
        }
        self.lake();
        self.recolour();
        self.clock();
        self.taskbar();
        self.notch_step(None);
        self.keep_keys();
        self.layout();
        self.set_layout();
        self.tick();
    }
}

/// What is drawn once for the small pictures, one for each theme
pub unsafe fn arts(g: &Gfx, now: usize) -> Vec<Option<Com>> { (0..COUNT).map(|i| one_art(g, i, now)).collect() } // a theme brings its own colours: only the one that is on is in yours
pub unsafe fn one_art(g: &Gfx, i: usize, now: usize) -> Option<Com> {
    let _t = crate::tint::on(g, if i == now { i } else { 0 }, crate::tint::WALL);
    match i { 0 => None, 1 => lake(g), 2 => castle(g), 3 => river(g), 4 => crate::glass::card(g), 5 => crate::uproar::card(g), 6 => crate::galaxy::card(g), _ => crate::afterglow::card(g, crate::tint::MOOD.load(std::sync::atomic::Ordering::Relaxed)) }
}
/// Your own wallpaper, small
pub unsafe fn own_wall(g: &Gfx, w: u32) -> Option<(Com, f32, f32)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER};
    let mut b = [0u16; 520];
    if SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, b.as_mut_ptr() as _, 0) == 0 { return None; }
    let f = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
    let p = if f.is_empty() { None } else { pixels(std::path::Path::new(&f), w, w) }?;
    Some((g.plain(&p)?, p.w as f32, p.h as f32))
}
/// Only the background of a theme
pub unsafe fn wall_art(p: &Pen, suit: usize, r: Rect, t: Theme, arts: &[Option<Com>]) {
    let _t = crate::tint::on(p.g(), suit, crate::tint::WALL);
    let (w, solid) = (r.r - r.l, Color(t.bg.0, t.bg.1, t.bg.2, 1.0));
    match (suit, arts.get(suit).and_then(|x| x.as_ref())) {
        (2, Some(b)) => p.within((r.l, r.t), w / 1600.0, || {
            crate::ember::paint(p, b, 0.0, 1600.0, false);
            for (x, y) in [(632.0, 720.0), (1006.0, 720.0), (506.0, 740.0), (1132.0, 740.0)] { crate::stage::glow(p, x, y, 70.0, crate::stage::rgb(255, 140, 56, 1.0), 0.95) }
        }),
        (_, Some(b)) => p.image(b, r, 1.0),
        _ => p.gradient(r, 0.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(0.55)), (0.5, solid), (1.0, t.steel.a(0.55))]),
    }
}
/// The lake for the picture of PIXEL
pub unsafe fn lake(g: &Gfx) -> Option<Com> {
    let mut l = crate::pxwall::Lake::new(534, 300);
    l.draw(41.0);
    let (w, h) = (l.w as usize / 2, l.h as usize / 2);
    let mut d = Vec::with_capacity(w * h * 16);
    for y in 0..h * 2 { for x in 0..w * 2 { let c = l.d[(y / 2 * 2) * l.w as usize + x / 2 * 2]; d.extend([c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]) } }
    g.bitmap(&Pix { w: w as u32 * 2, h: h as u32 * 2, d })
}
/// The sky for the picture of EMBER
pub unsafe fn castle(g: &Gfx) -> Option<Com> { g.bitmap(&crate::ember::sky_pix(320, 180, 0.0, 1600.0)) }
/// The river for the picture of INK, drawn once
pub unsafe fn river(g: &Gfx) -> Option<Com> {
    let sky = g.bitmap(&crate::ink::paper_pix(320, 180, 0.0, 1600.0))?;
    g.still(720, 405, 0.45, |p| crate::ink::paint(p, &sky, 0.0, 1600.0))
}
/// A small desktop in each theme
pub unsafe fn art(p: &Pen, suit: usize, r: Rect, t: Theme, arts: &[Option<Com>], on: bool) {
    let _t = crate::tint::on(p.g(), if on { suit } else { 0 }, crate::tint::WALL);
    let made = arts.get(suit).and_then(|x| x.as_ref());
    let (lake, sky, river) = (made, made, made);
    let (w, h) = (r.r - r.l, r.b - r.t);
    let solid = Color(t.bg.0, t.bg.1, t.bg.2, 1.0);
    if suit > 3 {
        let Some(b) = made else { return };
        p.clip(r, || p.image(b, rect(r.l, r.t + (h - w * 9.0 / 16.0) * 0.45, w, w * 9.0 / 16.0), 1.0));
        use crate::{pixel::three, uproar};
        let bx = |b: Rect| match suit {
            4 => three::pane(p, b.l as f64, b.t as f64, (b.r - b.l) as f64, (b.b - b.t) as f64, 1.0),
            5 => uproar::poly(p, &[b.l as f64, b.t as f64 + 4.0, b.r as f64, b.t as f64, b.r as f64 - 5.0, b.b as f64 - 2.0, b.l as f64 + 6.0, b.b as f64], uproar::BLACK, Some((uproar::PAPER, 1.8))),
            7 => { crate::dusk::aim(None, crate::tint::WALL, (b.r - b.l, b.b - b.t)); crate::dusk::glass(p, b, 10.0, 4.0, 0.4, 1.0) }
            _ => three::glass(p, b, 7.0, 1.0),
        };
        let k = [[hex(0x5FE08A), hex(0x5FB0FF), hex(0xFFC857)], [uproar::RED, uproar::PAPER, uproar::PAPER], [hex(0xFFB98A), hex(0xA9B8FF), hex(0x7FD0FF)], [hex(0xFF8F86), hex(0xF07A8C), hex(0xFFB07A)]][suit - 4];
        let a = rect(r.l + 12.0, r.t + 16.0, 84.0, 40.0);
        if suit != 6 { bx(a) }
        p.g().face.set(["Palatino Linotype", "Impact", "Segoe UI Variable Display|300", "Bahnschrift"][suit - 4]);
        p.text("12:45", rect(a.l, a.t + 3.0, 84.0, 34.0), if suit == 6 { 30.0 } else { 23.0 }, suit == 7, WHITE, Al::C);
        p.g().face.set("");
        let b = rect(r.r - 96.0, r.t + 16.0, 84.0, 52.0);
        bx(b);
        for (i, v) in [0.4, 0.7, 0.55].into_iter().enumerate() {
            let y = b.t + 11.0 + i as f32 * 12.5;
            p.fill(rect(b.l + 12.0, y, 60.0, 5.0), if suit == 5 { 0.0 } else { 2.5 }, WHITE.a(0.15));
            p.fill(rect(b.l + 12.0, y, 60.0 * v, 5.0), if suit == 5 { 0.0 } else { 2.5 }, k[i]);
        }
        bx(rect(r.l + w / 2.0 - 64.0, r.b - 26.0, 128.0, 22.0));
        for i in 0..6 { p.fill(rect(r.l + w / 2.0 - 54.0 + i as f32 * 19.0, r.b - 20.5, 11.0, 11.0), 3.0, [hex(0xFF6A3D), hex(0x6C7BFF), hex(0x4FC3F7), hex(0xE27155), hex(0x7BE495), hex(0xFFD166)][i]) }
        return;
    }
    if suit == 3 {
        let Some(b) = river else { return };
        p.clip(r, || p.image(b, rect(r.l, r.t + (h - w * 9.0 / 16.0) * 0.45, w, w * 9.0 / 16.0), 1.0));
        let (ink, pale) = (crate::ink::BLACK, crate::stage::rgb(250, 243, 226, 0.97));
        let bx = |b: Rect| { p.fill(b, 0.0, pale); p.fill(rect(b.l - 3.0, b.t - 1.5, b.r - b.l + 6.0, 3.0), 1.5, ink); p.fill(rect(b.l - 1.0, b.b - 1.0, b.r - b.l - 6.0, 2.0), 1.0, ink) };
        let a = rect(r.l + 12.0, r.t + 12.0, 84.0, 42.0);
        bx(a);
        p.g().face.set(crate::pixel::paper::FACE);
        p.text("12:45", rect(a.l, a.t + 4.0, 84.0, 34.0), 21.0, false, ink, Al::C);
        p.g().face.set("");
        let b = rect(r.r - 96.0, r.t + 12.0, 84.0, 52.0);
        bx(b);
        for (i, v) in [0.4, 0.7, 0.55].into_iter().enumerate() {
            let y = b.t + 10.0 + i as f32 * 13.0;
            p.fill(rect(b.l + 10.0, y, 64.0, 6.0), 0.0, ink.a(0.12));
            p.fill(rect(b.l + 10.0, y, 64.0 * v, 6.0), 2.0, if i == 0 { crate::ink::RED } else { ink });
        }
        let c = rect(r.l + w / 2.0 - 62.0, r.b - 25.0, 124.0, 21.0);
        p.fill(c, 4.0, ink);
        for i in 0..6 { p.fill(rect(r.l + w / 2.0 - 54.0 + i as f32 * 19.0, r.b - 20.0, 11.0, 11.0), 3.0, [hex(0xFF6A3D), hex(0x6C7BFF), hex(0x4FC3F7), hex(0xE27155), hex(0x7BE495), hex(0xFFD166)][i]) }
        return;
    }
    if suit == 2 {
        let Some(sky) = sky else { return };
        p.clip(r, || p.within((r.l, r.t + (h - w * 9.0 / 16.0) * 0.45), w / 1600.0, || {
            crate::ember::paint(p, sky, 0.0, 1600.0, false);
            for (x, y) in [(632.0, 720.0), (1006.0, 720.0), (506.0, 740.0), (1132.0, 740.0)] { crate::stage::glow(p, x, y, 70.0, crate::stage::rgb(255, 140, 56, 1.0), 0.95) }
        }));
        let bx = |b: Rect| { let o = crate::pixel::gold::outline(b.l as f64, b.t as f64, (b.r - b.l) as f64, (b.b - b.t) as f64, 0.0, 5.0); p.polys(&o.l, (0.0, 0.0), (0.0, 1.0), &[(0.0, crate::stage::rgb(14, 9, 11, 0.94)), (1.0, crate::stage::rgb(14, 9, 11, 0.94))]); p.line(&o.l[0], 1.2, crate::ember::GOLD) };
        let a = rect(r.l + 10.0, r.t + 10.0, 84.0, 42.0);
        bx(a);
        p.g().face.set("Georgia");
        p.text("12:45", rect(a.l, a.t + 5.0, 84.0, 32.0), 22.0, false, hex(0xEADFC8), Al::C);
        p.g().face.set("");
        let b = rect(r.r - 94.0, r.t + 10.0, 84.0, 54.0);
        bx(b);
        for (i, (v, c)) in [(0.4, hex(0xB03434)), (0.7, hex(0xC39A56)), (0.55, hex(0x5F8A63))].into_iter().enumerate() {
            let y = b.t + 11.0 + i as f32 * 13.0;
            p.fill(rect(b.l + 10.0, y, 64.0, 6.0), 0.0, WHITE.a(0.10));
            p.fill(rect(b.l + 10.0, y, 64.0 * v, 6.0), 0.0, c);
        }
        bx(rect(r.l + w / 2.0 - 62.0, r.b - 25.0, 124.0, 21.0));
        for i in 0..6 { p.fill(rect(r.l + w / 2.0 - 54.0 + i as f32 * 19.0, r.b - 20.0, 11.0, 11.0), 3.0, [hex(0xFF6A3D), hex(0x6C7BFF), hex(0x4FC3F7), hex(0xE27155), hex(0x7BE495), hex(0xFFD166)][i]) }
        return;
    }
    if suit == 1 {
        p.fill(r, 0.0, hex(0x2A1440));
        if let Some(b) = lake { // as wide as the card, the middle of its height
            let part = (h / w * 534.0).min(300.0);
            p.image_part(b, r, rect(0.0, 300.0 - part, 534.0, part), 1.0);
        }
        let bx = |b: Rect| { p.fill(b, 0.0, t.red); p.fill(rect(b.l + 2.0, b.t + 2.0, b.r - b.l - 4.0, b.b - b.t - 4.0), 0.0, solid) };
        let q = Dots { p, d: 2.0 };
        let a = rect(r.l + 10.0, r.t + 10.0, 84.0, 44.0);
        bx(a);
        q.text("12:45", (a.l / 2.0) as i32 + 5, (a.t / 2.0) as i32 + 4, 1, t.text);
        q.text("Mon", (a.l / 2.0) as i32 + 5, (a.t / 2.0) as i32 + 13, 1, t.steel);
        let b = rect(r.r - 94.0, r.t + 10.0, 84.0, 54.0);
        bx(b);
        for (i, (v, c)) in [(0.4, hex(0x63E6BE)), (0.7, hex(0x6CA8FF)), (0.55, hex(0xFFB25C))].into_iter().enumerate() {
            let y = b.t + 10.0 + i as f32 * 14.0;
            p.fill(rect(b.l + 8.0, y, 68.0, 6.0), 0.0, WHITE.a(0.15));
            p.fill(rect(b.l + 8.0, y, 68.0 * v, 6.0), 0.0, c);
        }
        bx(rect(r.l + w / 2.0 - 62.0, r.b - 24.0, 124.0, 20.0));
        for i in 0..6 { p.fill(rect(r.l + w / 2.0 - 54.0 + i as f32 * 19.0, r.b - 19.0, 10.0, 10.0), 0.0, [hex(0xFF6A3D), hex(0x6C7BFF), hex(0x4FC3F7), hex(0xE27155), hex(0x7BE495), hex(0xFFD166)][i]) }
        return;
    }
    p.gradient(r, 8.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(0.55)), (0.5, solid), (1.0, t.steel.a(0.55))]);
    let bx = |b: Rect| { p.fill(b, 9.0, solid.a(0.85)); p.stroke(b, 9.0, t.red, 1.4) };
    let a = rect(r.l + 10.0, r.t + 10.0, 104.0, 54.0);
    bx(a);
    p.text("12:45", rect(a.l + 10.0, a.t + 4.0, 90.0, 28.0), 21.0, true, t.text, Al::L);
    p.gradient(rect(a.l + 10.0, a.t + 38.0, 70.0, 4.0), 2.0, (a.l, 0.0), (a.r, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
    let b = rect(r.r - 124.0, r.t + 10.0, 114.0, 54.0);
    bx(b);
    for (i, v) in [0.45, 0.7, 0.6].into_iter().enumerate() {
        let x = b.l + 22.0 + i as f32 * 35.0;
        p.ring(x, b.t + 27.0, 12.0, 3.5, 1.0, WHITE.a(0.14));
        p.ring(x, b.t + 27.0, 12.0, 3.5, v, if i == 1 { t.steel } else { t.red });
    }
    bx(rect(r.l + w / 2.0 - 62.0, r.b - 28.0, 124.0, 22.0));
    for i in 0..6 { p.fill(rect(r.l + w / 2.0 - 54.0 + i as f32 * 19.0, r.b - 23.0, 12.0, 12.0), 4.0, if i % 2 == 0 { t.red } else { t.steel }) }
}
/// Every background, small, in your colours
pub unsafe fn scene(p: &Pen, id: &str, r: Rect, t: Theme) {
    let (w, h, mx, my) = (r.r - r.l, r.b - r.t, (r.l + r.r) / 2.0, (r.t + r.b) / 2.0);
    let (a, b) = (t.red, t.steel);
    p.fill(r, 8.0, hex(0x08070E));
    let mut n = 77u32;
    let mut dice = || { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 8) as f32 / 16_777_216.0 };
    // a soft light: rings of one colour over each other
    let glow = |x: f32, y: f32, size: f32, c: Color, s: f32| for i in 0..8 { let d = size * (1.0 - i as f32 / 8.0); p.fill(rect(x - d, (y - d).max(r.t), d * 2.0, (y + d).min(r.b) - (y - d).max(r.t)), d.min(((y + d).min(r.b) - (y - d).max(r.t)) / 2.0), c.a(s / 8.0)) };
    let wave = |y: f32, high: f32, part: f32, from: f32| (0..=24).map(|i| [r.l + 2.0 + (w - 4.0) * i as f32 / 24.0, y + (i as f32 / 24.0 * part + from).sin() * high]).collect::<Vec<_>>();
    match id {
        "" => { p.gradient(r, 8.0, (r.l, r.t), (r.r, r.b), &[(0.0, a.a(0.35)), (1.0, b.a(0.35))]); p.icon('\u{E7FC}', r, 20.0, WHITE) }
        "nebula" => { glow(mx - w * 0.2, my, h * 0.48, a, 0.9); glow(mx + w * 0.18, my + 4.0, h * 0.45, b, 0.9); for _ in 0..14 { p.fill(rect(r.l + 4.0 + dice() * (w - 8.0), r.t + 4.0 + dice() * (h - 8.0), 1.5, 1.5), 0.7, WHITE.a(0.8)) } }
        "north" | "aurora" => for i in 0..(w / 5.0) as usize {
            let x = r.l + 3.0 + i as f32 * 5.0;
            if x > r.r - 6.0 { break; }
            let y = r.t + h * 0.22 + (i as f32 * if id == "north" { 0.35 } else { 0.18 }).sin() * h * 0.14;
            p.gradient(rect(x, y, 4.0, h * 0.62), 2.0, (0.0, y), (0.0, y + h * 0.62), &[(0.0, a.a(0.0)), (0.35, if id == "north" { b } else { a }.a(0.75)), (1.0, b.a(0.0))]);
        },
        "hole" => { glow(mx, my, h * 0.48, a, 0.9); p.fill(rect(mx - 11.0, my - 11.0, 22.0, 22.0), 11.0, hex(0x000000)); p.ring(mx, my, 13.0, 2.5, 1.0, WHITE.a(0.85)); p.gradient(rect(mx - w * 0.36, my - 1.5, w * 0.72, 3.0), 1.5, (mx - w * 0.36, 0.0), (mx + w * 0.36, 0.0), &[(0.0, a.a(0.0)), (0.5, WHITE), (1.0, a.a(0.0))]) }
        "liquid" => for i in 0..4 { p.line(&wave(r.t + h * (0.25 + 0.17 * i as f32), 6.0, 7.0, i as f32), 7.0, if i % 2 == 0 { a } else { b }.a(0.7)) },
        "warp" => for _ in 0..30 { let g = dice() * 6.283; let (s, l) = (4.0 + dice() * h * 0.2, h * 0.12 + dice() * h * 0.1); let c = if dice() > 0.5 { a } else { b }; p.line(&[[mx + g.cos() * s * 2.0, my + g.sin() * s], [mx + g.cos() * (s + l) * 2.0, my + g.sin() * (s + l)]], 1.6, c) },
        "grid" => {
            glow(mx, my - 2.0, h * 0.26, a, 1.4);
            p.fill(rect(r.l + 1.0, my, w - 2.0, h / 2.0 - 2.0), 0.0, hex(0x08070E));
            for i in 0..5 { p.fill(rect(r.l + 2.0, my + (h / 2.0 - 3.0) * (i as f32 / 4.6).powi(2), w - 4.0, 1.0), 0.0, b) }
            for i in -4..=4 { let x = mx + i as f32 * w * 0.05; p.line(&[[x, my], [mx + i as f32 * w * 0.115, r.b - 2.0]], 1.0, b) }
        }
        "hexa" => for y in 0..3 { for x in 0..(w / 22.0) as i32 {
            let (cx, cy) = (r.l + 13.0 + x as f32 * 21.0 + (y % 2) as f32 * 10.5, r.t + 12.0 + y as f32 * 18.0);
            if cx > r.r - 11.0 || cy > r.b - 10.0 { continue; }
            let l: Vec<[f32; 2]> = (0..=6).map(|i| { let g = (i as f32 * 60.0 + 30.0).to_radians(); [cx + g.cos() * 10.0, cy + g.sin() * 10.0] }).collect();
            p.line(&l, 1.3, if (x + y * 2) % 3 == 0 { a } else { b.a(0.45) });
        } },
        "rain" => for _ in 0..22 { let (x, y, l) = (r.l + 4.0 + dice() * (w - 8.0), r.t + 3.0 + dice() * h * 0.55, h * (0.15 + dice() * 0.2)); let c = if dice() > 0.5 { a } else { b }; p.gradient(rect(x, y, 1.8, l), 0.9, (0.0, y), (0.0, y + l), &[(0.0, c.a(0.0)), (1.0, c)]) },
        "fire" => for i in 0..(w / 7.0) as usize { let x = r.l + 2.0 + i as f32 * 7.0; if x > r.r - 8.0 { break; } let l = h * (0.3 + dice() * 0.5); p.gradient(rect(x, r.b - 2.0 - l, 6.0, l), 3.0, (0.0, r.b - l), (0.0, r.b), &[(0.0, a.a(0.0)), (0.6, a), (1.0, hex(0xFFD08A))]) },
        "silk" => for i in 0..9 { p.line(&wave(r.t + h * (0.3 + 0.05 * i as f32), 9.0, 5.0, i as f32 * 0.22), 1.3, if i < 5 { a } else { b }.a(0.75)) },
        "stars" => for _ in 0..34 { let s = 0.8 + dice() * 1.8; p.fill(rect(r.l + 3.0 + dice() * (w - 8.0), r.t + 3.0 + dice() * (h - 8.0), s, s), s / 2.0, WHITE.a(0.35 + dice() * 0.6)) },
        "embers" => for _ in 0..20 { let s = 1.5 + dice() * 3.0; let y = dice(); p.fill(rect(r.l + 4.0 + dice() * (w - 10.0), r.t + 4.0 + y * (h - 10.0), s, s), s / 2.0, a.a(0.3 + y * 0.7)) },
        "soft" => { glow(mx - w * 0.24, my, h * 0.4, a, 0.8); glow(mx, my, h * 0.34, b, 0.8); glow(mx + w * 0.24, my, h * 0.4, a, 0.6) }
        "auto" => { p.gradient(r, 8.0, (r.l, r.t), (r.r, r.b), &[(0.0, a.a(0.4)), (1.0, b.a(0.4))]); p.icon('\u{E823}', r, 20.0, WHITE) }
        _ => { p.gradient(r, 8.0, (r.l, r.t), (r.r, r.b), &[(0.0, WHITE.a(0.10)), (1.0, WHITE.a(0.04))]); p.icon('\u{EB9F}', r, 20.0, WHITE) }
    }
}
