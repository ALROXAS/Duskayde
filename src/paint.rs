//! COLOURS: the one page where everything gets its colour. First what, then which one. A part without a colour of its own is like EVERYTHING.
use crate::{gfx::{Color, Pen, Rect, rect, Al}, panel::{Panel, WHITE}, store::{hex, Store, Theme, THEMES}, wall};
use std::collections::HashMap;

/// Name, its sign, the switch "from your wallpaper", where your colour of it is kept, what has to be on (off) so that you see it
pub struct Part { pub name: &'static str, pub sign: char, pub wall: &'static str, pub key: &'static str, on: &'static [&'static str], off: &'static [&'static str] }
pub const ALL: usize = 0;
pub const CLOCK: usize = 2;
pub const BAR: usize = 3;
pub const NOTCH: usize = 4;
pub const OVER: usize = 6;
pub const TR: usize = 7;
pub const EDGES: usize = 8;
pub const GROUND: usize = 9;
pub const PARTS: [Part; 10] = [
    Part { name: "EVERYTHING", sign: '\u{E790}', wall: "au_all", key: "theme", on: &[], off: &[] },
    Part { name: "PANEL + SETTINGS", sign: '\u{E7FC}', wall: "au_panel", key: "pc_panel", on: &[], off: &[] },
    Part { name: "CLOCK + BOXES", sign: '\u{E823}', wall: "au_clock", key: "pc_clock", on: &[], off: &[] },
    Part { name: "TASKBAR", sign: '\u{E90E}', wall: "bar_auto", key: "pc_bar", on: &["bar", "bar_line"], off: &["bar_clear"] },
    Part { name: "NOTCH", sign: '\u{E90D}', wall: "au_notch", key: "pc_notch", on: &["notch"], off: &[] },
    Part { name: "START MENU", sign: '\u{E8FC}', wall: "au_st", key: "pc_st", on: &["st"], off: &[] },
    Part { name: "OVERLAY", sign: '\u{E9D9}', wall: "au_ov", key: "pc_ov", on: &["ov"], off: &[] },
    Part { name: "TRANSLATE", sign: '\u{E8C1}', wall: "au_tr", key: "pc_tr", on: &["tr"], off: &[] },
    Part { name: "WINDOW EDGES", sign: '\u{E737}', wall: "au_bd", key: "pc_bd", on: &["borders"], off: &[] },
    Part { name: "BACKGROUND", sign: '\u{E91B}', wall: "", key: "pc_wall", on: &[], off: &[] }, // of the theme: one of yours has the colours it has
];
/// What you can press under the parts; below 100 = one of THEMES
pub const LIKE: usize = 100;
pub const WALL: usize = 101;
pub const OWN: usize = 102;

/// One colour gives a whole theme: yours stays exactly as you picked it
pub fn from(c: u32) -> Theme { let c = hex(c); Theme { red: c, ..wall::theme([c, c]) } }
fn six(c: Color) -> String { let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8; format!("{:02x}{:02x}{:02x}", b(c.0), b(c.1), b(c.2)) }
/// The colours you gave this part alone
pub fn own(s: &Store, key: &str) -> Option<Theme> {
    let v = s.text(key);
    if let Some(h) = v.strip_prefix('#') { return u32::from_str_radix(h, 16).ok().map(from); }
    THEMES.iter().find(|t| t.0 == v).map(|t| { let c = t.1.map(hex); Theme { red: c[0], steel: c[1], text: c[2], dim: c[3], bg: c[4] } })
}
/// Settings that are colours: what TAKE IT BACK brings back
fn mine(k: &str) -> bool {
    matches!(k, "theme" | "custom" | "tint" | "bar_auto" | "bar_line" | "bar_c1" | "bar_c2" | "bar_c3" | "bd_colour" | "ov_color" | "ov_follow" | "tr_c1" | "tr_c2" | "tr_c3")
        || k.starts_with("pc_") || k.starts_with("ovc_") || k.starts_with("au_") && k != "au_last" || k.starts_with("nt") && k.as_bytes().get(2).is_some_and(|c| c.is_ascii_digit())
}
pub fn kept(s: &Store) -> HashMap<String, String> { s.set.iter().filter(|x| mine(x.0)).map(|(a, b)| (a.clone(), b.clone())).collect() }
/// Colours of single pieces that would stand over the new one. Those you gave to writing stay
fn clear(s: &mut Store, part: usize) {
    s.set.retain(|k, _| !match part {
        BAR => matches!(k.as_str(), "bar_c1" | "bar_c2" | "bar_c3"),
        NOTCH => k.starts_with("nt") && k.as_bytes().get(2).is_some_and(|c| c.is_ascii_digit()) && k.as_bytes().get(3) == Some(&b'_'),
        OVER => k == "ov_color",
        TR => matches!(k.as_str(), "tr_c2" | "tr_c3"),
        EDGES => k == "bd_colour",
        _ => false,
    })
}
/// Has it colours of single pieces now
pub fn pieces(s: &Store, part: usize) -> bool { let n = s.set.values().filter(|v| !v.is_empty()).count(); let mut z = s.clone(); z.set.retain(|_, v| !v.is_empty()); clear(&mut z, part); z.set.len() != n }
/// Give a part its colour. what: one of THEMES, LIKE, WALL; own = the colour out of the window
pub fn give(s: &mut Store, part: usize, what: usize, own: u32) {
    let mut put = |k: &str, v: &str| { s.set.insert(k.into(), v.into()); };
    let bit = |b: bool| if b { "1" } else { "0" };
    if part == ALL {
        for p in &PARTS[1..] { put(p.key, ""); if !p.wall.is_empty() { put(p.wall, bit(what == WALL)) } }
        put("au_all", bit(what == WALL));
        match what {
            OWN => { let t = from(own); put("theme", "Custom"); put("custom", &[t.red, t.steel, t.text, t.dim, t.bg].map(six).join(",")) }
            WALL | LIKE => {}
            i => put("theme", THEMES[i].0),
        }
        put("ov_follow", "1");
    } else {
        let p = &PARTS[part];
        let all = s.on("au_all");
        let mut put = |k: &str, v: &str| { s.set.insert(k.into(), v.into()); };
        if !p.wall.is_empty() { put(p.wall, bit(what == WALL || what == LIKE && all)) }
        put(p.key, &match what { OWN => format!("#{own:06x}"), WALL | LIKE => String::new(), i => THEMES[i].0.into() });
        if part == OVER { put("ov_follow", "1") }
    }
    if part == ALL { for i in 1..PARTS.len() { clear(s, i) } } else { clear(s, part) }
    if (part <= BAR || part == GROUND) && !s.on("tint") { s.set.insert("tint".into(), "1".into()); } // a theme takes your colours only then
    if (part == ALL || part == BAR) && s.on("bar_auto") && !s.on("bar_line") { s.set.insert("bar_line".into(), "1".into()); }
}
/// Until COLOURS came, "from your wallpaper" did nothing for the taskbar of a theme: it stays as it looked
pub fn from_before(s: &mut Store) {
    if s.set.contains_key("pc_bar") { return; }
    s.set.insert("pc_bar".into(), String::new());
    if s.on("bar_auto") && !s.on("au_all") && crate::mix::bar(s) > 0 { s.set.insert("bar_auto".into(), "0".into()); if crate::themes::suit(s) > 0 { s.set.insert("pc_was".into(), "1".into()); } }
}
/// A theme comes with a taskbar in its own colours; back in DUSKAYDE yours is from the wallpaper again
pub fn theme_comes(s: &mut Store, suit: usize) {
    if suit > 0 && s.on("bar_auto") && !s.on("au_all") { s.set.insert("bar_auto".into(), "0".into()); s.put("pc_was", "1".into()) }
    else if suit == 0 && s.text("pc_was") == "1" { if s.text("pc_bar").is_empty() { s.set.insert("bar_auto".into(), "1".into()); } s.put("pc_was", String::new()) }
}
/// Which of the choices it has now; None = something of its own from before
pub fn now(s: &Store, part: usize) -> usize {
    let p = &PARTS[part];
    let named = |v: &str| THEMES.iter().position(|t| t.0 == v).filter(|_| v != "Custom").unwrap_or(OWN);
    if part == ALL { return if s.on("au_all") { WALL } else { named(s.theme_name()) }; }
    if part == EDGES && !s.text("bd_colour").is_empty() { return OWN; }
    if !p.wall.is_empty() && s.on(p.wall) { return if s.on("au_all") { LIKE } else { WALL }; }
    if !s.text(p.key).is_empty() { named(s.text(p.key)) } else { LIKE }
}
fn title(i: usize) -> &'static str { THEMES[i].0.trim_start_matches("Duskayde ") }
/// The switches that keep you from seeing the colour of it
pub fn hides(s: &Store, part: usize) -> Vec<&'static str> { let p = &PARTS[part]; p.on.iter().filter(|k| !s.on(k)).chain(p.off.iter().filter(|k| s.on(k))).copied().collect() }
/// The parts there are: the background only when it is one of a theme
pub fn parts(s: &Store) -> std::ops::Range<usize> { 0..PARTS.len() - (crate::mix::wall(s) == 0) as usize }

impl Panel {
    /// The colours a part has right now
    pub fn painted(&self, part: usize) -> Theme {
        match part {
            ALL => self.s.theme(), 1 => self.t, 2..=7 => {
                let i = [crate::panel::CLOCK, crate::panel::TASKBAR, crate::panel::NOTCH, crate::panel::MENU, crate::panel::OVERLAY, crate::panel::TR][part - 2];
                let t = self.tt[i];
                match part {
                    BAR => { let c = self.bar.as_ref().map_or_else(|| crate::bar::Bar::own(&self.s, &t), |b| b.colours(0, &self.s, &t)); Theme { steel: c[0], red: c[1], bg: u32::from_str_radix(self.s.text("bar_c3"), 16).map_or(t.bg, hex), ..t } }
                    OVER => match crate::overlay::own_colour(&self.s) { Some(c) => Theme { red: c, steel: c, ..t }, None => t },
                    _ => t,
                }
            }
            EDGES => { let c = self.edge_colour(); Theme { red: c, steel: c, ..self.t } }
            _ => own(&self.s, "pc_wall").unwrap_or_else(|| self.s.theme()),
        }
    }
    /// A new colour: every place that shows it is drawn anew
    pub unsafe fn paint_give(&mut self, part: usize, what: usize) {
        let mut own = 0;
        if what == OWN { let c = self.painted(part).red; let h = self.set_h(); match crate::extras::pick_colour(h, c) { Some(c) => own = c, None => return } }
        let was = kept(&self.s);
        give(&mut self.s, part, what, own);
        if kept(&self.s) != was { if let Some(x) = &mut self.set { x.painted.push(was); if x.painted.len() > 30 { x.painted.remove(0); } } }
        self.paint_shown();
    }
    /// TAKE IT BACK: as it was one step before
    pub unsafe fn paint_back(&mut self) {
        let Some(was) = self.set.as_mut().and_then(|x| x.painted.pop()) else { return };
        self.s.set.retain(|k, _| !mine(k));
        self.s.set.extend(was);
        self.paint_shown();
    }
    unsafe fn paint_shown(&mut self) {
        self.s.save();
        self.play(crate::sound::Ev::Tab);
        self.recolour();
        self.notch_colours();
        self.taskbar();
        self.edges();
        self.look();
        self.set_layout();
    }
    /// One part on its card: its sign in its colours, its name, where they come from
    pub unsafe fn paint_part(&self, p: &Pen, i: usize, r: Rect, on: bool, hot: bool) {
        let (t, c, q) = (self.t, self.painted(i), &PARTS[i]);
        p.fill(r, 11.0, if on { t.red.a(0.20) } else { WHITE.a(if hot { 0.10 } else { 0.045 }) });
        p.stroke(r, 11.0, if on { t.red } else if hot { t.red.a(0.6) } else { WHITE.a(0.09) }, if on { 2.0 } else { 1.0 });
        let b = rect(r.l + 10.0, r.t + 11.0, 40.0, 40.0);
        p.fill(b, 10.0, Color(c.bg.0, c.bg.1, c.bg.2, 1.0));
        p.edge(b, 10.0, (b.l, b.t), (b.r, b.b), &[(0.0, c.steel), (1.0, c.red)], 2.4);
        p.icon(q.sign, b, 17.0, c.red);
        let w = r.r - r.l - 68.0;
        p.text(q.name, rect(r.l + 60.0, r.t + 12.0, w, 19.0), 12.5, true, t.text, Al::L);
        let s = &self.s;
        let from = if !hides(s, i).is_empty() { "OFF" } else if i != ALL && i != EDGES && pieces(s, i) { "SINGLE COLOURS" } else { match now(s, i) { LIKE => "LIKE EVERYTHING", WALL => "YOUR WALLPAPER", OWN => "YOUR OWN", k => title(k) } };
        p.text(from, rect(r.l + 60.0, r.t + 32.0, w, 17.0), 11.0, false, t.dim, Al::L);
    }
    /// One of the colours to choose from
    pub unsafe fn paint_choice(&self, p: &Pen, part: usize, what: usize, r: Rect, hot: bool) {
        let t = self.t;
        let s = &self.s;
        let on = now(s, part) == what;
        let c = match what {
            LIKE => if s.on("au_all") { self.lights().unwrap_or(s.theme()) } else { s.theme() },
            WALL => self.lights().unwrap_or(t),
            OWN => if on { self.painted(part) } else { t },
            i => { let c = THEMES[i].1.map(hex); Theme { red: c[0], steel: c[1], text: c[2], dim: c[3], bg: c[4] } }
        };
        p.fill(r, 10.0, Color(c.bg.0, c.bg.1, c.bg.2, 1.0));
        let l = rect(r.l + 10.0, r.t + 10.0, r.r - r.l - 20.0, 9.0);
        if what == OWN && !on { p.gradient(l, 4.5, (l.l, 0.0), (l.r, 0.0), &[(0.0, hex(0xFF4B5C)), (0.25, hex(0xFFD23F)), (0.5, hex(0x3FE07A)), (0.75, hex(0x33A6FF)), (1.0, hex(0xC45BFF))]) }
        else { p.gradient(l, 4.5, (l.l, 0.0), (l.r, 0.0), &[(0.0, c.steel), (1.0, c.red)]) }
        p.text(match what { LIKE => "Like everything", WALL => "From your wallpaper", OWN => "Any colour...", i => title(i) }, rect(r.l + 10.0, r.t + 23.0, r.r - r.l - 16.0, 18.0), 11.5, on, c.text, Al::L);
        p.stroke(r, 10.0, if on { c.red } else if hot { WHITE.a(0.5) } else { WHITE.a(0.1) }, if on { 2.5 } else { 1.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store() -> Store { Store::empty() }
    #[test]
    fn everything_is_everything() {
        let mut s = store();
        for (k, v) in [("bar_auto", "1"), ("bar_c1", "ff0000"), ("bd_colour", "00FF00"), ("nt0_edge", "00ff00"), ("notch_rim", "thin"), ("pc_bar", "Sunset")] { s.set.insert(k.into(), v.into()); }
        let was = kept(&s);
        let blue = THEMES.iter().position(|t| t.0 == "Ocean Blue").unwrap();
        give(&mut s, ALL, blue, 0);
        assert_eq!(now(&s, ALL), blue);
        for i in 1..PARTS.len() { assert_eq!(now(&s, i), LIKE, "{}", PARTS[i].name); assert!(!pieces(&s, i), "{}", PARTS[i].name) }
        assert_eq!(s.text("notch_rim"), "thin");
        s.set.retain(|k, _| !mine(k));
        s.set.extend(was.clone());
        assert_eq!(kept(&s), was);
    }
    #[test]
    fn a_theme_keeps_its_taskbar() {
        let mut s = store();
        for (k, v) in [("bar_auto", "1"), ("mix", "1"), ("mix0", "bar:2")] { s.set.insert(k.into(), v.into()); }
        from_before(&mut s);
        assert_eq!(now(&s, BAR), LIKE);
        give(&mut s, BAR, WALL, 0);
        from_before(&mut s); // only once
        assert_eq!(now(&s, BAR), WALL);
    }
    #[test]
    fn one_part_alone() {
        let mut s = store();
        give(&mut s, ALL, WALL, 0);
        give(&mut s, BAR, OWN, 0x3366ff);
        assert_eq!((now(&s, ALL), now(&s, BAR), now(&s, CLOCK)), (WALL, OWN, LIKE));
        assert_eq!(own(&s, "pc_bar").unwrap().red, hex(0x3366ff));
        give(&mut s, BAR, LIKE, 0);
        assert!(s.on("bar_auto"));
        give(&mut s, ALL, OWN, 0xffcc00);
        assert_eq!(s.theme().red, hex(0xffcc00));
        assert!(!s.on("bar_auto") && now(&s, ALL) == OWN);
    }
}
