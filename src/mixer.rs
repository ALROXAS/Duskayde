//! VOLUME: a key brings the notch down over your game with the loudness of every program, nothing else. Small it is one line with one
//! program, up and down go to the others; big it is all of them. The arrow keys work without taking the game away; when the game holds
//! the mouse, the mouse is let go for as long as this is open.
use super::{talk::Row, *};
use crate::call::{self, Who};
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, Shell::SHQueryUserNotificationState};

pub(super) const VOL: usize = 12; // its page, never among the signs at the top
const ROWS: usize = 5;
const TOP: f32 = 60.0; // where the programs begin
const ROW: f32 = 38.0;
const SPLIT: f32 = 274.0; // in a call: faces on its left, sound on its right
/// The others in your call have numbers from here on, behind the programs
pub(super) const MATE: usize = 1000;
const CROW: f32 = 42.0; // a row while you are in a call
const CROWS: usize = 6;

/// What it needs to know while it is open
pub struct Mixer { pub big: bool, pick: Option<PathBuf>, pub touched: Instant, drew: Option<(u8, usize)>, pub call: bool, pub up: bool, keys: bool, game: HWND, mouse: Option<POINT>, pub mates: Vec<Who>, mate: Option<String>, moff: usize } // pick None = all sound, up: it moves up and down
impl Mixer { pub fn new() -> Mixer { Mixer { big: false, call: false, pick: None, touched: Instant::now(), drew: None, up: false, keys: false, game: null_mut(), mouse: None, mates: vec![], mate: None, moff: 0 } } }
fn step(v: f32, by: f32) -> f32 { ((v * 20.0).round() / 20.0 + by * 0.05).clamp(0.0, 1.0) }

unsafe fn bar(p: &Pen, r: Rect, v: f32, mute: bool, q: f32, t: Theme) {
    let (y, w, a) = ((r.t + r.b) / 2.0, r.r - r.l, if mute { 0.3 } else { 1.0 });
    p.fill(rect(r.l, y - 2.5, w, 5.0), 2.5, WHITE.a(0.16));
    if v > 0.0 { p.gradient(rect(r.l, y - 2.5, (w * v).max(5.0), 5.0), 2.5, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel.a(a)), (1.0, t.red.a(a))]) }
    let o = 5.5 + 1.5 * q;
    p.fill(rect(r.l + w * v - o, y - o, o * 2.0, o * 2.0), o, if mute { t.dim } else { WHITE });
}

impl Notch {
    /// How wide it is when it is open
    pub(super) fn wide(&self) -> f32 { if self.page != VOL || self.vol_page.call { OW } else if self.vol_page.big { 452.0 } else { 384.0 } }
    /// The pages are painted OW wide; a slimmer one stands in the middle of that
    pub(super) fn beside(&self) -> f32 { (OW - self.wide()) / 2.0 }
    pub(super) fn vol_tall(&self) -> f32 { if self.vol_page.call && self.vol_page.big { 8.0 + CROW * self.vol_page.mates.len().min(CROWS).max(1 + self.mix.len().clamp(1, ROWS)) as f32 + 28.0 } else if self.vol_page.big { TOP + ROW * self.mix.len().clamp(1, ROWS) as f32 + 28.0 } else if self.vol_page.call { 72.0 } else { 54.0 } }
    /// Who else is in the call, as it is now. Somebody came or went: what you hold is not theirs any more
    pub(super) fn mates_from(&mut self) {
        let n = call::now();
        let l: Vec<Who> = n.l.into_iter().filter(|x| x.id != n.me).collect();
        if l.iter().map(|x| &x.id).ne(self.vol_page.mates.iter().map(|x| &x.id)) { if matches!(self.down, Some(Hot::Vol(i) | Hot::VolBar(i) | Hot::VolName(i)) if i >= MATE) { self.down = None } }
        self.vol_page.moff = self.vol_page.moff.min(l.len().saturating_sub(CROWS));
        self.vol_page.mates = l;
    }
    /// 0 = all sound, then the programs, from MATE on your friends
    fn picked(&self) -> usize {
        if let Some(i) = self.vol_page.mate.as_ref().filter(|_| self.vol_page.call).and_then(|m| self.vol_page.mates.iter().position(|x| x.id == *m)) { return MATE + i; }
        self.vol_page.pick.as_ref().and_then(|e| self.mix.iter().position(|m| m.exe == *e)).map_or(0, |i| i + 1)
    }
    fn pick(&mut self, i: usize) {
        self.vol_page.touched = Instant::now();
        if i >= MATE {
            let (j, o) = (i - MATE, self.vol_page.moff);
            self.vol_page.mate = self.vol_page.mates.get(j).map(|x| x.id.clone());
            self.vol_page.moff = if j < o { j } else if j >= o + CROWS { j + 1 - CROWS } else { o };
            return;
        }
        self.vol_page.mate = None;
        self.vol_page.pick = i.checked_sub(1).and_then(|i| self.mix.get(i)).map(|m| m.exe.clone());
        if i > 0 { if i - 1 < self.off { self.off = i - 1 } else if i > self.off + ROWS { self.off = i - ROWS } }
    }
    /// All of them from top to bottom: your friends, all sound, the programs
    fn order(&self) -> Vec<usize> { (0..if self.vol_page.call { self.vol_page.mates.len() } else { 0 }).map(|i| MATE + i).chain(0..=self.mix.len()).collect() }
    fn beyond(&self, i: usize, by: isize) -> usize { let l = self.order(); let at = l.iter().position(|x| *x == i).unwrap_or(0) as isize; l[(at + by).clamp(0, l.len() as isize - 1) as usize] }
    fn stands(&self, i: usize) -> (f32, bool) {
        if i >= MATE { return self.vol_page.mates.get(i - MATE).map_or((0.5, true), |x| (x.vol as f32 / 200.0, x.quiet)); }
        if i == 0 { self.vol.unwrap_or((0.0, true)) } else { self.mix.get(i - 1).map_or((0.0, true), |m| (m.vol, m.mute)) }
    }
    /// Its loudness in words; a friend can be twice as loud
    fn reads(&self, i: usize) -> String { let (v, mute) = self.stands(i); if mute { "OFF".into() } else { format!("{:.0}%", v * if i >= MATE { 200.0 } else { 100.0 }) } }
    unsafe fn put(&mut self, i: usize, v: f32, mute: bool) {
        self.vol_page.touched = Instant::now();
        if i >= MATE { if let Some(x) = self.vol_page.mates.get_mut(i - MATE) { (x.vol, x.quiet) = ((v * 200.0).round() as u16, mute); call::loud(&x.id, x.vol, mute) } return; }
        self.asked = Instant::now(); // what Windows says about it may still be the old
        if i == 0 { if self.vol.is_some() { media::set_volume(v, mute); self.vol = Some((v, mute)) } return; }
        if let Some(m) = self.mix.get_mut(i - 1) { (m.vol, m.mute) = (v, mute); media::mix_ask(Some(m.clone())) }
    }
    pub(super) unsafe fn more(&mut self, i: usize, by: f32) { let (v, m) = self.stands(i); self.put(i, step(v, by), m && by < 0.0) }
    /// The bar follows the mouse
    pub(super) unsafe fn vol_drag(&mut self, i: usize, x: f32) {
        let Some((_, r)) = if self.page == CALL { self.call_spots() } else { self.vol_spots() }.into_iter().find(|y| y.0 == Hot::VolBar(i)) else { return };
        let to = ((x / self.k + self.beside() - r.l) / (r.r - r.l)).clamp(0.0, 1.0);
        let to = if i >= MATE && (to - 0.5).abs() < 0.025 { 0.5 } else { to }; // as they are is easy to find again
        let now = self.stands(i);
        if (now.0 - to).abs() > 0.004 || now.1 { self.put(i, (to * 100.0).round() / 100.0, false) }
    }
    pub(super) unsafe fn vol_wheel(&mut self, by: f32) {
        let i = self.picked();
        match self.hot {
            Hot::VolBar(i) | Hot::Vol(i) => { if self.vol_page.big { self.pick(i) } self.more(i, by) }
            _ if !self.vol_page.big => { let to = self.beyond(i, if by > 0.0 { -1 } else { 1 }); self.pick(to) }
            Hot::VolName(j) if j >= MATE => { self.vol_page.touched = Instant::now(); let o = self.vol_page.moff; self.vol_page.moff = if by > 0.0 { o.saturating_sub(1) } else { (o + 1).min(self.vol_page.mates.len().saturating_sub(CROWS)) } }
            _ => { self.vol_page.touched = Instant::now(); self.off = if by > 0.0 { self.off.saturating_sub(1) } else { (self.off + 1).min(self.mix.len().saturating_sub(ROWS)) } }
        }
    }
    /// 1 up, 2 down, 3 quieter, 4 louder, 7 to your friends, 8 to the sound
    pub(super) unsafe fn vol_arrow(&mut self, a: usize) {
        let i = self.picked();
        match a { 1 => { let to = self.beyond(i, -1); self.pick(to) } 2 => { let to = self.beyond(i, 1); self.pick(to) }
            7 if self.vol_page.call && i < MATE && !self.vol_page.mates.is_empty() => { let j = self.vol_page.mates.iter().position(|x| x.talks).unwrap_or(0); self.pick(MATE + j) } // the one who talks is most likely the one
            8 if i >= MATE => self.pick(0),
            9 if self.vol_page.call && i < MATE && !self.vol_page.mates.is_empty() => { let j = self.vol_page.moff + i.saturating_sub(self.off); self.pick(MATE + j.min(self.vol_page.mates.len() - 1)) } // straight over, to what stands beside it
            10 if i >= MATE => { let r = (i - MATE).saturating_sub(self.vol_page.moff); self.pick(if r == 0 { 0 } else { (self.off + r).min(self.mix.len()) }) }
            3 => self.more(i, -1.0), 4 => self.more(i, 1.0), _ => {} }
    }
    /// A click; true = it was one of these
    pub(super) unsafe fn vol_click(&mut self, h: Hot) -> bool {
        self.vol_page.touched = Instant::now();
        match h {
            Hot::Vol(i) => { if self.vol_page.big { self.pick(i) } let v = self.stands(i); self.put(i, v.0, !v.1) }
            Hot::VolName(i) => { let l = self.order(); let at = l.iter().position(|x| *x == i).unwrap_or(0); self.pick(if self.vol_page.big { i } else { l[(at + 1) % l.len()] }) }
            Hot::VolMore => { self.vol_page.big = !self.vol_page.big; let i = self.picked(); self.off = 0; self.pick(i) }
            _ => return false,
        }
        true
    }
    pub(super) fn vol_spots(&self) -> Vec<(Hot, Rect)> {
        let (l, w, call) = (self.beside(), self.wide(), self.vol_page.call);
        // in a call: who is in it on the left, the sound on the right
        let beside = |i: usize, long: f32| [(Hot::Vol(i), rect(SPLIT + 12.0, 19.0, 34.0, 34.0)), (Hot::VolName(i), rect(SPLIT + 54.0, 9.0, long, 22.0)), (Hot::VolBar(i), rect(SPLIT + 54.0, 33.0, long, 26.0))];
        if call && !self.vol_page.big { let mut v = beside(self.picked(), 146.0).to_vec(); v.extend([(Hot::Page(CALL), rect(8.0, 6.0, SPLIT - 16.0, 60.0)), (Hot::VolMore, rect(w - 41.0, 20.0, 32.0, 32.0))]); return v; }
        if !self.vol_page.big { let i = self.picked(); return vec![(Hot::Vol(i), rect(l + 13.0, 10.0, 34.0, 34.0)), (Hot::VolName(i), rect(l + 50.0, 9.0, 98.0, 36.0)), (Hot::VolBar(i), rect(l + 154.0, 12.0, 134.0, 30.0)), (Hot::VolMore, rect(l + w - 43.0, 11.0, 32.0, 32.0))]; }
        let mut v = vec![(Hot::VolMore, rect(l + w / 2.0 - 40.0, self.vol_tall() - 25.0, 80.0, 21.0))];
        if call {
            for (i, r) in self.crows() { v.extend([(Hot::VolName(i), r), (Hot::Vol(i), rect(r.l + 6.0, r.t + 3.0, 34.0, 34.0)), (Hot::VolBar(i), rect(r.l + 48.0, r.t + 20.0, r.r - r.l - 62.0, 19.0))]) }
            v.push((Hot::Page(CALL), rect(14.0, self.vol_tall() - 25.0, 84.0, 21.0)));
            return v;
        }
        for i in (!call).then_some(0).into_iter().chain(self.off + 1..=self.mix.len().min(self.off + ROWS)) {
            let y = if i == 0 { 10.0 } else { TOP + (i - 1 - self.off) as f32 * ROW };
            v.extend([(Hot::Vol(i), rect(l + 15.0, y + 1.0, 34.0, 34.0)), (Hot::VolName(i), rect(l + 52.0, y, 126.0, 36.0)), (Hot::VolBar(i), rect(l + 186.0, y + 3.0, w - 266.0, 30.0))]);
        }
        v
    }
    /// In a call: your friends on the left, all sound and under it the programs on the right
    fn crows(&self) -> Vec<(usize, Rect)> {
        let at = |x: f32, w: f32, n: usize| rect(x, 7.0 + n as f32 * CROW, w, CROW - 3.0);
        let (o, p) = (self.vol_page.moff, self.off);
        let l = (o..self.vol_page.mates.len().min(o + CROWS)).map(|i| (MATE + i, at(8.0, SPLIT - 16.0, i - o)));
        l.chain([(0, at(SPLIT + 8.0, OW - SPLIT - 16.0, 0))]).chain((p + 1..=self.mix.len().min(p + ROWS)).map(|i| (i, at(SPLIT + 8.0, OW - SPLIT - 16.0, i - p)))).collect()
    }
    /// The picture of a program, or of somebody
    unsafe fn sign(&self, p: &Pen, s: &Store, i: usize, b: Rect, t: Theme) {
        let mute = self.stands(i).1;
        let a = if mute { 0.35 } else { 1.0 };
        if i >= MATE { if let Some(x) = self.vol_page.mates.get(i - MATE) { self.draw_face(p, s, x, ((b.l + b.r) / 2.0, (b.t + b.b) / 2.0), 15.0, 0.0, t) } return; }
        match i.checked_sub(1).and_then(|i| self.pics.get(&self.mix[i].exe)) { Some(x) => p.image(x, b, a), None => p.icon(if i > 0 && self.mix[i - 1].exe.as_os_str().is_empty() { '\u{E7F4}' } else { '\u{E767}' }, b, 17.0, if i == 0 { WHITE.a(a) } else { t.red.a(a) }) }
        if mute { p.line(&[[b.l + 2.0, b.t + 2.0], [b.r - 2.0, b.b - 2.0]], 2.2, t.red) }
    }
    unsafe fn name_of(&self, p: &Pen, i: usize, r: Rect) {
        let c = if self.stands(i).1 { WHITE.a(0.5) } else { WHITE };
        if i >= MATE { if let Some(x) = self.vol_page.mates.get(i - MATE) { p.text(&crate::ar::raw(&x.name), r, 13.0, true, c, Al::L) } return; }
        p.text(if i == 0 { "All sound" } else { &self.mix[i - 1].name }, r, 13.0, true, c, Al::L)
    }
    /// The big one in a call
    unsafe fn vol_both(&self, p: &Pen, s: &Store, t: Theme) {
        let (now, high) = (self.picked(), self.vol_tall());
        p.fill(rect(SPLIT, 14.0, 1.0, high - 46.0), 0.0, WHITE.a(0.12));
        for (i, r) in self.crows() {
            let over = self.warmth(Hot::VolName(i)).max(self.warmth(Hot::Vol(i))).max(self.warmth(Hot::VolBar(i)));
            p.fill(r, 11.0, if i == now { t.red.a(0.17) } else { WHITE.a(0.06 * over) });
            if i == now { p.stroke(r, 11.0, t.red.a(0.55), 1.0) }
            let (v, mute) = self.stands(i);
            self.sign(p, s, i, rect(r.l + 10.0, r.t + 6.5, 26.0, 26.0), t);
            self.name_of(p, i, rect(r.l + 48.0, r.t + 3.0, r.r - r.l - 104.0, 18.0));
            p.text(&self.reads(i), rect(r.r - 60.0, r.t + 3.0, 48.0, 18.0), 12.5, true, if mute { t.red } else { t.text }, Al::R);
            let b = rect(r.l + 48.0, r.t + 22.0, r.r - r.l - 62.0, 13.0);
            let q = self.warmth(Hot::VolBar(i));
            if i >= MATE { self.slide(p, b, v, mute, 1.0, q, t) } else { bar(p, b, v, mute, q, t) }
        }
        if self.vol_page.mates.is_empty() { p.text("Nobody else is in it yet", rect(8.0, 17.0, SPLIT - 16.0, 20.0), 13.0, false, t.text.a(0.7), Al::C) }
        if self.mix.is_empty() { p.text("No program has sound open", rect(SPLIT + 8.0, 17.0 + CROW, OW - SPLIT - 16.0, 20.0), 13.0, false, t.text.a(0.7), Al::C) }
        let q = self.warmth(Hot::Page(CALL));
        let r = rect(14.0, high - 25.0, 84.0, 21.0);
        if q > 0.0 { p.fill(r, 9.0, WHITE.a(0.10 * q)) }
        p.icon('\u{E716}', rect(r.l + 8.0, r.t, 16.0, 21.0), 12.0, WHITE.a(0.6 + 0.4 * q));
        p.text("CALL", rect(r.l + 30.0, r.t + 1.0, 54.0, 19.0), 11.0, true, WHITE.a(0.6 + 0.4 * q), Al::L);
        let more = |off: usize, all: usize, room: usize| { let d = all.saturating_sub(off + room); if d > 0 { format!("{d} MORE BELOW") } else if off > 0 { format!("{off} MORE ABOVE") } else { String::new() } };
        for (x, k) in [(104.0, more(self.vol_page.moff, self.vol_page.mates.len(), CROWS)), (OW - 150.0, more(self.off, self.mix.len(), ROWS))] { if !k.is_empty() { p.text(&k, rect(x, high - 23.0, 130.0, 16.0), 10.0, true, t.text.a(0.6), Al::R) } }
    }
    pub(super) fn vol_key(&self) -> String { format!("{:?}{:?}{:?}{}{}{}", self.vol.map(|v| ((v.0 * 100.0).round() as i32, v.1)), self.mix, self.vol_page.pick, self.vol_page.big, self.pics.len(), if self.vol_page.call { format!("{}{:?}{}", self.call_key(), self.vol_page.mate, self.vol_page.moff) } else { String::new() }) }
    /// Another program in the small one, or small and big change places: which way what was there leaves. 0 = it only fades
    pub(super) fn vol_turn(&mut self) -> Option<f32> {
        let new = (self.vol_page.big as u8 + self.vol_page.call as u8 * 2, if self.vol_page.big { 0 } else { let i = self.picked(); self.order().iter().position(|x| *x == i).unwrap_or(0) });
        let old = self.vol_page.drew.replace(new)?;
        (old != new).then_some(if old.0 != new.0 { 0.0 } else if new.1 > old.1 { 1.0 } else { -1.0 })
    }
    pub(super) unsafe fn vol_draw(&self, p: &Pen, s: &Store, t: Theme) {
        let q = |h: Hot| self.heat.iter().find(|x| x.0 == h).map_or(0.0, |x| x.1);
        let (big, now, l, w) = (self.vol_page.big, self.picked(), self.beside(), self.wide());
        let call = self.vol_page.call;
        if call && big { self.vol_both(p, s, t) } else if call {
            let o = q(Hot::Page(CALL));
            if o > 0.0 { p.fill(rect(8.0, 6.0, SPLIT - 16.0, 60.0), 12.0, WHITE.a(0.06 * o)) }
            self.call_row(p, s, t, Row { mid: SPLIT / 2.0, y: 27.0, r: 16.0, step: if call::now().l.len() > 4 { 50.0 } else { 62.0 }, most: 5, name: 47.0, size: 11.0 });
            p.fill(rect(SPLIT, 14.0, 1.0, 44.0), 0.0, WHITE.a(0.12));
        }
        if big && !call {
            p.fill(rect(l + 18.0, TOP - 7.0, w - 36.0, 1.0), 0.0, WHITE.a(0.12));
            if self.mix.is_empty() { p.text("No program has sound open", rect(l, TOP + 8.0, w, 20.0), 13.0, false, t.text.a(0.7), Al::C) }
        }
        for (h, r) in self.vol_spots() {
            if call && big && h != Hot::VolMore { continue; }
            match h {
                Hot::Vol(i) => {
                    let over = q(h).max(q(Hot::VolName(i))).max(q(Hot::VolBar(i)));
                    if big {
                        let row = rect(l + 9.0, r.t - 1.0, w - 18.0, 36.0);
                        p.fill(row, 11.0, if i == now { t.red.a(0.17) } else { WHITE.a(0.06 * over) });
                        if i == now { p.stroke(row, 11.0, t.red.a(0.55), 1.0) }
                    } else if q(h) > 0.0 { p.fill(r, 10.0, WHITE.a(0.10 * q(h))) }
                    self.sign(p, s, i, rect(r.l + 4.0, r.t + 4.0, 26.0, 26.0), t);
                }
                Hot::VolName(i) => self.name_of(p, i, rect(r.l, (r.t + r.b) / 2.0 - 10.0, r.r - r.l, 20.0)),
                Hot::VolBar(i) => {
                    let ((v, mute), y) = (self.stands(i), (r.t + r.b) / 2.0);
                    if i >= MATE { self.slide(p, r, v, mute, 1.0, q(h), t) } else { bar(p, r, v, mute, q(h), t) }
                    p.text(&self.reads(i), rect(r.r + 6.0, y - 9.0, 44.0, 18.0), 12.5, true, if mute { t.red } else { t.text }, Al::R);
                }
                Hot::VolMore => {
                    if q(h) > 0.0 { p.fill(r, 9.0, WHITE.a(0.10 * q(h))) }
                    p.icon(if big { '\u{E70E}' } else { '\u{E70D}' }, r, 11.0, WHITE.a(0.6 + 0.4 * q(h)));
                    let (up, down) = (self.off, self.mix.len().saturating_sub(self.off + ROWS));
                    if big && !call && up > 0 { p.text(&format!("{up} MORE ABOVE"), rect(l + 20.0, r.t + 2.0, 130.0, 16.0), 10.0, true, t.text.a(0.6), Al::L) }
                    if big && !call && down > 0 { p.text(&format!("{down} MORE BELOW"), rect(l + w - 150.0, r.t + 2.0, 130.0, 16.0), 10.0, true, t.text.a(0.6), Al::R) }
                }
                _ => {}
            }
        }
    }
    /// The arrow keys are its own while it is there
    pub(super) unsafe fn vol_keys(&mut self, on: bool) {
        if on == self.vol_page.keys { return; }
        self.vol_page.keys = on;
        if crate::tune::test().is_some() { return; }
        for (i, k) in [VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT].into_iter().enumerate() { if on { RegisterHotKey(self.h, i as i32 + 1, 0, k as u32); } else { UnregisterHotKey(self.h, i as i32 + 1); } }
    }
    /// A game hides the mouse and holds it: this window takes the keyboard for a moment, so the game lets go
    unsafe fn vol_free(&mut self) {
        if crate::tune::test().is_some() { return; }
        let mut c: CURSORINFO = zeroed();
        c.cbSize = size_of::<CURSORINFO>() as u32;
        let mut st = 0;
        SHQueryUserNotificationState(&mut st);
        // 3: the game has the screen all for itself, it would go away
        if GetCursorInfo(&mut c) == 0 || c.flags != 0 || st == 3 { return; }
        let Some(f) = game::front().filter(|f| f.full) else { return };
        if SetForegroundWindow(self.h) == 0 { return; }
        ClipCursor(null());
        (self.vol_page.game, self.vol_page.mouse) = (f.hwnd, Some(c.ptScreenPos));
        SetCursorPos((self.screen.left + self.screen.right) / 2, self.screen.top + (27.0 * self.k) as i32);
    }
    /// Opened from the controller: this window is in front meanwhile, and most games listen to the controller only while they are
    unsafe fn vol_front(&mut self) {
        if crate::tune::test().is_some() { return; }
        let mut st = 0;
        SHQueryUserNotificationState(&mut st);
        let f = GetForegroundWindow();
        if st == 3 || f.is_null() || f == self.h || !self.vol_page.game.is_null() { return; } // 3: the game has the screen all for itself, it would go away
        crate::start::grab(self.h);
        if GetForegroundWindow() == self.h { self.vol_page.game = f }
    }
    /// Something had taken the keyboard from it
    unsafe fn vol_again(&mut self) { if self.vol_page.game.is_null() { self.vol_front() } else if crate::tune::test().is_none() && GetForegroundWindow() != self.h { crate::start::grab(self.h) } }
    /// It goes away: keys, mouse and game as they were
    pub(super) unsafe fn vol_end(&mut self) {
        crate::joy::open(false);
        self.vol_keys(false);
        let (g, m) = (std::mem::replace(&mut self.vol_page.game, null_mut()), self.vol_page.mouse.take());
        if !g.is_null() && GetForegroundWindow() == self.h && IsWindow(g) != 0 { if let Some(m) = m { SetCursorPos(m.x, m.y); } let g = g as usize; std::thread::spawn(move || SetForegroundWindow(g as HWND)); }
    }
    /// Time to go? Not while the mouse is on it
    pub(super) unsafe fn vol_over(&mut self, s: &Store, inside: bool) -> bool {
        if inside || self.down.is_some() { self.vol_page.touched = Instant::now() }
        self.vol_page.touched.elapsed().as_secs_f32() > s.num("notch_mixsecs", 6.0)
    }
}

impl Panel {
    /// The key of VOLUME: it comes, the same key again and it goes
    pub unsafe fn notch_volume(&mut self) { self.notch_mixer(false) }
    /// pad: from the controller, then always the big one
    unsafe fn notch_mixer(&mut self, pad: bool) {
        let (open, there) = self.notch.as_ref().map_or((false, false), |n| (n.open, n.page == VOL));
        if open && there { return self.notch_open(false); }
        self.with(|p, n| {
            (n.vol_page.big, n.vol_page.drew, n.vol_page.touched) = (pad || p.s.text("notch_mixsize") == "big", None, Instant::now());
            n.forced = true;
            if open { (n.page, n.off, n.pin) = (VOL, 0, false); n.asked = Instant::now(); media::mix_ask(None); n.vol = media::volume(); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } } else { n.next = Some(VOL) }
        });
        if !open { self.notch_open(true) }
        self.with(|p, n| { if p.s.on("notch_mixkeys") { n.vol_keys(true) } if !pad && p.s.on("notch_mixmouse") { n.vol_free() }
            if pad && n.open && n.page == VOL { crate::joy::open(true); if p.s.on("notch_joygame") { n.vol_front() } } });
    }
    pub(super) unsafe fn notch_arrow(&mut self, a: usize) {
        self.with(|p, n| if n.open && n.page == VOL { n.vol_arrow(a); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } });
    }
    /// A button of the controller
    pub(super) unsafe fn notch_joy(&mut self, e: usize) {
        match e {
            crate::joy::PRESS if self.s.on("notch_joy") => { let was = self.notch.as_ref().is_some_and(|n| n.open && n.page == VOL); crate::start::wrote(&self.s.dir, &format!("HOME: {}", if was { "goes" } else { "comes" })); if self.s.on("notch_joyshut") && self.s.text("notch_joybtn").is_empty() { if let Some(n) = &self.notch { crate::shut::home(n.h as isize, super::JOY) } } self.notch_mixer(true) }
            crate::joy::MUTE => self.with(|p, n| if n.open && n.page == VOL { let i = n.picked(); n.vol_click(Hot::Vol(i)); if n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } }),
            crate::joy::BACK => self.with(|p, n| if n.open && n.page == VOL && p.s.on("notch_joygame") { n.vol_again() }),
            1..=4 => if crate::joy::counts(true, e) { self.notch_arrow(e) },
            7..=10 => self.notch_arrow(e),
            _ => {}
        }
    }
    /// An arrow key
    pub(super) unsafe fn arrow_key(&mut self, a: usize) { if crate::joy::counts(false, a) { self.notch_arrow(a) } }
    /// Keys that arrive while the notch itself has the keyboard
    pub(super) unsafe fn notch_typed(&mut self, k: u32) {
        match k as u16 { VK_UP => self.arrow_key(1), VK_DOWN => self.arrow_key(2), VK_LEFT => self.arrow_key(3), VK_RIGHT => self.arrow_key(4), VK_ESCAPE if self.notch.as_ref().is_some_and(|n| n.open && n.page == VOL) => self.notch_open(false), _ => {} }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn steps() { for (v, by, to) in [(0.5, 1.0, 0.55), (0.52, 1.0, 0.55), (0.98, 1.0, 1.0), (0.03, -1.0, 0.0), (0.0, -1.0, 0.0)] { assert!((super::step(v, by) - to).abs() < 0.0001, "{v} {by}") } }
}
