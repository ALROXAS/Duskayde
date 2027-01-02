//! The call in the notch. Closed: the faces of who is in it, the one who talks stands out. Open: a page of its own with names and three buttons.
use super::*;
use crate::call::{self, Link, Who};

pub(super) const FACES: char = '\u{1}'; // stands for them at the end of the closed notch
const MOST: usize = 7; // so many faces side by side, more = a number
const SEATS: usize = 6; // with an arrow at each side when there are more than MOST
const FEW: usize = 4; // in the closed one
/// Where a row of faces stands: its middle, how big, how far apart, at most how many, where the names begin
pub(super) struct Row { pub mid: f32, pub y: f32, pub r: f32, pub step: f32, pub most: usize, pub name: f32, pub size: f32 }
pub(super) fn shown(s: &Store) -> bool { s.on("notch_call") && call::there() }
/// In a call right now, and it may be seen
pub(super) fn live(s: &Store) -> bool { shown(s) && call::inside() }
/// A face without a picture: always the same colour for the same one
fn tone(id: &str) -> Color { let n = id.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)); crate::store::hex([0x5B7FD6, 0xC26A8D, 0x4E9E86, 0xC28A4A, 0x8A6CCB, 0x5A93A8][n as usize % 6]) }

/// What your call shows over a game
pub const OVER: [(&str, &str); 3] = [("", "FACES + NAMES"), ("faces", "FACES ONLY"), ("talk", "ONLY WHO TALKS")];
const HOLD: u128 = 1500; // so long somebody stays after the last word

impl Notch {
    pub(super) fn voice(&self, id: &str) -> f32 { self.voices.iter().find(|x| x.0 == id).map_or(0.0, |x| x.1) }
    /// Every light is where it should be
    pub(super) fn voices_still(&self) -> bool { self.voices.iter().all(|x| x.1 == x.2) }
    /// Who talks, from Discord; the light around them comes and goes softly. Turned off: at once
    pub(super) fn voices_from(&mut self, s: &Store) {
        let n = call::now();
        let l = if live(s) { n.l } else { vec![] };
        self.heard.retain(|x| x.1.elapsed().as_millis() < HOLD && l.iter().any(|y| y.id == x.0));
        for x in l.iter().filter(|x| x.talks) { match self.heard.iter_mut().find(|y| y.0 == x.id) { Some(y) => y.1 = Instant::now(), None => self.heard.push((x.id.clone(), Instant::now())) } }
        if self.seat.to > seat_end(l.len()) { self.seat = Glide::new(seat_end(l.len())) } // somebody left
        self.voices = l.iter().map(|x| { let to = x.talks as u8 as f32; (x.id.clone(), if s.on("motion") { self.voice(&x.id) } else { to }, to) }).collect();
        if l.is_empty() && !self.waves && self.lev != 0.3 { self.lev = 0.3 }
        if self.hush.is_none() && !self.voices_still() { self.hush = Some(Instant::now()); unsafe { SetTimer(self.h, 6, 30, None); } }
    }
    pub(super) fn voices_step(&mut self, dt: f32) {
        for x in &mut self.voices { x.1 += (x.2 - x.1) * (1.0 - (-dt * if x.2 > x.1 { 18.0 } else { 9.0 }).exp()); if (x.2 - x.1).abs() < 0.02 { x.1 = x.2 } }
        if !self.waves { self.lev = 0.3 + 0.5 * self.voices.iter().map(|x| x.1).fold(0.0, f32::max) }
    }
    /// What of the call a picture depends on
    pub(super) fn call_key(&self) -> String {
        let n = call::now();
        format!("{:?}{}{}{}{:?}{:?}{}", n.link, n.name, n.mute, n.deaf, n.l.iter().map(|x| (&x.id, &x.name, &x.face, x.mute, x.deaf, x.vol, x.quiet)).collect::<Vec<_>>(), self.voices.iter().map(|x| (x.1 * 16.0) as i32).collect::<Vec<_>>(), self.faces.len())
    }
    /// Their pictures, each read once and made round
    pub(super) unsafe fn call_faces(&mut self, g: &Gfx, s: &Store) {
        for x in call::now().l {
            let Some(f) = call::face_of(&s.dir, &x) else { continue };
            if self.faces.contains_key(&f) || !f.is_file() { continue; }
            let b = pixels(&f, 128, 128).and_then(|x| {
                let (q, l, u) = (x.w.min(x.h), (x.w - x.w.min(x.h)) / 2, (x.h - x.w.min(x.h)) / 2);
                let m = q as f32 / 2.0;
                let d: Vec<u8> = (0..q * q).flat_map(|i| {
                    let (a, b) = (i % q, i / q);
                    let c = (m - ((a as f32 + 0.5 - m).powi(2) + (b as f32 + 0.5 - m).powi(2)).sqrt()).clamp(0.0, 1.0);
                    let o = (((b + u) * x.w + a + l) * 4) as usize;
                    [0, 1, 2, 3].map(|j| (x.d[o + j] as f32 * c) as u8)
                }).collect();
                g.bitmap(&Pix { w: q, h: q, d })
            });
            self.faces.insert(f, b);
        }
    }
    /// One face: its middle, half its width. talks: somebody in the call does, the others step back a little then
    pub(super) unsafe fn draw_face(&self, p: &Pen, s: &Store, x: &Who, at: (f32, f32), r: f32, talks: f32, t: Theme) {
        let v = self.voice(&x.id);
        let circle = |r: f32| rect(at.0 - r, at.1 - r, r * 2.0, r * 2.0);
        if v > 0.0 { p.disc(circle(r + 2.0 + r * 0.10 * v), t.red.a(0.30 * v)); p.disc(circle(r + r * 0.085 * v.min(1.0) + 0.6), t.red.a(v)) }
        match call::face_of(&s.dir, x).and_then(|f| self.faces.get(&f)).and_then(|b| b.as_ref()) {
            Some(b) => p.image(b, circle(r), 1.0),
            None => { p.disc(circle(r), tone(&x.id)); p.text(&crate::ar::raw(&x.name.chars().next().unwrap_or('?').to_uppercase().to_string()), circle(r), r * 0.95, true, WHITE, Al::C) }
        }
        let back = 0.38 * talks * (1.0 - v);
        if back > 0.0 { p.disc(circle(r), Color(0.0, 0.0, 0.0, back)) }
        if x.quiet { p.line(&[[at.0 - r * 0.62, at.1 - r * 0.62], [at.0 + r * 0.62, at.1 + r * 0.62]], (r * 0.13).max(2.0), t.red) } // you turned them off for yourself
        if r > 14.0 && (x.mute || x.deaf) { // small sign in its corner
            let c = (at.0 + r * 0.70, at.1 + r * 0.70);
            p.disc(rect(c.0 - 9.0, c.1 - 9.0, 18.0, 18.0), Color(0.07, 0.07, 0.08, 1.0));
            let q = rect(c.0 - 8.0, c.1 - 8.0, 16.0, 16.0);
            if x.deaf { p.icon('\u{E7F6}', q, 9.5, WHITE); p.line(&[[c.0 - 5.0, c.1 - 5.0], [c.0 + 5.0, c.1 + 5.0]], 1.4, WHITE) } else { draw_mic(p, q, 10.0, true, WHITE, WHITE) }
        }
    }
    fn loudest(&self) -> f32 { self.voices.iter().map(|x| x.1).fold(0.0, f32::max) }

    // ---------------------------------------------------------------- closed
    /// How much room the faces take at the left end of the closed notch
    pub(super) fn call_room(&self) -> f32 { let n = call::now(); let k = n.l.len(); if k == 0 { 0.0 } else { 16.0 + 24.0 + (k.min(FEW) - 1) as f32 * 16.0 + if k > FEW { 24.0 } else { 0.0 } + if n.mute || n.deaf { 20.0 } else { 0.0 } + 8.0 } }
    pub(super) unsafe fn call_shut(&self, p: &Pen, s: &Store, high: f32, t: Theme) {
        let n = call::now();
        let (y, talks) = (high / 2.0, self.loudest());
        let mut l: Vec<&Who> = n.l.iter().take(FEW).collect();
        // one of the others talks: that one takes the last place
        if let Some(x) = n.l.iter().skip(FEW).find(|x| x.talks) { l[FEW - 1] = x }
        for (i, x) in l.iter().enumerate().rev() { self.draw_face(p, s, x, (28.0 + i as f32 * 16.0, y), 11.0, talks, t) }
        let mut x = 16.0 + 24.0 + (l.len().max(1) - 1) as f32 * 16.0;
        if n.l.len() > FEW { p.text(&format!("+{}", n.l.len() - FEW), rect(x + 2.0, y - 9.0, 24.0, 18.0), 12.0, true, WHITE.a(0.75), Al::L); x += 24.0 }
        if n.deaf { p.icon('\u{E7F6}', rect(x + 2.0, y - 9.0, 18.0, 18.0), 12.0, t.red); p.line(&[[x + 5.0, y - 6.0], [x + 17.0, y + 6.0]], 1.5, t.red) } else if n.mute { draw_mic(p, rect(x + 2.0, y - 9.0, 18.0, 18.0), 12.5, true, WHITE, t.red) }
    }

    // ---------------------------------------------------------------- over a game
    /// Who stands in the strip over your game
    pub(super) fn strip_who(&self, s: &Store) -> Vec<Who> { let l = call::now().l; if s.text("notch_callstyle") == "talk" { l.into_iter().filter(|x| x.talks || self.heard.iter().any(|y| y.0 == x.id)).collect() } else { l } }
    /// The call alone: no time, no song, nothing that could distract. The mouse goes through it
    pub(super) unsafe fn strip_draw(&mut self, g: &Gfx, s: &Store, t: Theme) -> bool {
        let (n, l, style) = (call::now(), self.strip_who(s), s.text("notch_callstyle").to_string());
        let key = format!("strip{style}{}{}{:?}{:?}{}", self.call_key(), self.k, t.red, l.iter().map(|x| &x.id).collect::<Vec<_>>(), shape_of(s));
        if self.key == key { return false; }
        self.change(s, format!("strip{style}"));
        self.key = key;
        let names = style != "faces";
        let (step, r, high, most) = if names { (64.0, 15.0, 58.0, 12) } else { (39.0, 14.5, 42.0, 16) };
        let c = l.len().min(most).max(1);
        let w = (c as f32 * step + if names { 20.0 } else { 18.0 }).max(72.0);
        g.paint(&self.shut, w, high, self.k, |p| self.row_of(p, s, t, &l, n.l.len().min(l.len()), Row { mid: w / 2.0, y: if names { 21.0 } else { high / 2.0 }, r, step, most, name: if names { 39.0 } else { -1.0 }, size: 11.0 }));
        self.waves = false;
        self.wave.at(0.0, -200.0 * self.k);
        let moved = w != self.closed || self.high != high;
        (self.closed, self.high) = (w, high);
        if moved && !self.open { self.begin(g, s, t) }
        true
    }

    // ---------------------------------------------------------------- its page
    pub(super) fn call_spots(&self) -> Vec<(Hot, Rect)> {
        let n = call::now();
        let w = 128.0;
        match (n.link, &n.room) {
            (Link::Ask | Link::Bad(_), _) => vec![(Hot::CallGo, rect(OW / 2.0 - 100.0, 146.0, 200.0, 38.0))],
            (Link::On, Some(_)) => {
                let mut v: Vec<_> = [Hot::CallMic, Hot::CallEar, Hot::CallEnd].into_iter().enumerate().map(|(i, h)| (h, rect(OW / 2.0 - (w * 3.0 + 20.0) / 2.0 + i as f32 * (w + 10.0), 166.0, w, 38.0))).collect();
                let o = self.page_row();
                for (i, x) in n.l.iter().enumerate() {
                    let Some(j) = self.vol_page.mates.iter().position(|m| m.id == x.id).filter(|_| self.seated(i, n.l.len())) else { continue };
                    let m = self.seat_at(i, n.l.len(), &o);
                    v.extend([(Hot::Vol(MATE + j), rect(m - o.r - 3.0, o.y - o.r - 3.0, o.r * 2.0 + 6.0, o.r * 2.0 + 6.0)), (Hot::VolBar(MATE + j), rect(m - o.step / 2.0 + 9.0, 137.0, o.step - 18.0, 20.0))]);
                }
                for on in [false, true] { if self.unseen(on, n.l.len()) > 0 { v.push((Hot::CallSide(on), rect(if on { OW - 50.0 } else { 14.0 }, 73.0, 36.0, 36.0))) } }
                v
            }
            _ => vec![],
        }
    }
    pub(super) unsafe fn call_button(&self, p: &Pen, h: Hot, r: &Rect, q: f32, t: Theme) {
        let n = call::now();
        if let Hot::CallSide(on) = h { // the others are there; it lights up when one of them talks
            let many = self.unseen(on, n.l.len());
            let first = self.seat.to as usize;
            let v = n.l.iter().enumerate().filter(|(i, _)| if on { *i >= first + SEATS } else { *i < first }).map(|(_, x)| self.voice(&x.id)).fold(0.0, f32::max);
            p.disc(*r, WHITE.a(0.09 + 0.10 * q));
            if v > 0.0 { p.disc(*r, t.red.a(0.75 * v)) }
            p.icon(if on { '\u{E76C}' } else { '\u{E76B}' }, *r, 13.0, WHITE.a(0.8 + 0.2 * q));
            return p.text(&format!("+{many}"), rect(r.l - 6.0, 120.0, r.r - r.l + 12.0, 18.0), 12.5, true, WHITE.a(0.72), Al::C);
        }
        let (sign, name, off) = match h { Hot::CallMic => ('\u{E720}', if n.mute { "MIC IS OFF" } else { "MIC" }, n.mute), Hot::CallEar => ('\u{E7F6}', if n.deaf { "SOUND IS OFF" } else { "SOUND" }, n.deaf), Hot::CallEnd => ('\u{E778}', "LEAVE", false), _ => ('\u{E71B}', "CONNECT DISCORD", false) };
        p.fill(*r, 12.0, if off { t.red.a(0.55) } else if h == Hot::CallGo { t.red.a(0.55 + 0.25 * q) } else { WHITE.a(0.09 + 0.07 * q) });
        let w = p.g().width(name, 12.5, true);
        let x = (r.l + r.r) / 2.0 - (w + 24.0) / 2.0;
        let i = rect(x - 1.0, (r.t + r.b) / 2.0 - 9.0, 18.0, 18.0);
        if h == Hot::CallMic { draw_mic(p, i, 14.0, off, WHITE, WHITE) } else { p.icon(sign, i, 14.0, WHITE); if off { p.line(&[[i.l + 3.0, i.t + 3.0], [i.r - 3.0, i.b - 3.0]], 1.6, WHITE) } }
        p.text(name, rect(x + 24.0, (r.t + r.b) / 2.0 - 10.0, w + 8.0, 20.0), 12.5, true, WHITE, Al::L);
    }
    pub(super) unsafe fn call_page(&self, p: &Pen, s: &Store, t: Theme) {
        let n = call::now();
        let say = |a: &str, b: &str| {
            p.icon('\u{E716}', rect(OW / 2.0 - 20.0, 52.0, 40.0, 34.0), 28.0, t.red);
            p.text(a, rect(20.0, 92.0, OW - 40.0, 22.0), 15.0, true, WHITE, Al::C);
            p.text(b, rect(20.0, 115.0, OW - 40.0, 20.0), 12.5, false, t.dim, Al::C);
        };
        match (n.link, &n.room) {
            (Link::Off | Link::Ask, _) => return say("Your call on Discord", "Who is in it, who talks, and your microphone. Discord asks you once"),
            (Link::Asking, _) => return say("Say yes in Discord", "Its window is open there now"),
            (Link::Bad(x), _) => return say(x, "Press it to try again"),
            (Link::Away, _) => return say("Discord is not open", "It connects by itself when it is"),
            (Link::On, None) => return say("You are in no call", "Join one in Discord and everybody comes here"),
            _ => {}
        }
        if !n.name.is_empty() { p.text(&crate::ar::raw(&n.name), rect(60.0, 43.0, OW - 120.0, 18.0), 12.0, true, t.dim, Al::C) }
        let (o, many) = (self.page_row(), n.l.len());
        let inner = if many > MOST { rect(54.0, 40.0, OW - 108.0, 124.0) } else { rect(0.0, 40.0, OW, 124.0) };
        p.clip(inner, || {
            for (i, x) in n.l.iter().enumerate() { let m = self.seat_at(i, many, &o); if m > inner.l - o.step && m < inner.r + o.step { self.one_of(p, s, t, x, m, &o) } }
            for (h, r) in self.call_spots() {
                let Hot::VolBar(i) = h else { continue };
                let Some(x) = self.vol_page.mates.get(i - MATE) else { continue };
                let q = self.warmth(h).max(self.warmth(Hot::Vol(i))).max((self.down == Some(h)) as u8 as f32);
                self.slide(p, r, x.vol as f32 / 200.0, x.quiet, 0.45 + 0.55 * q, q, t);
            }
        });
    }
    /// Where the middle of the i-th one is, on the way too
    fn seat_at(&self, i: usize, many: usize, o: &Row) -> f32 { let c = if many > MOST { SEATS } else { many }; o.mid + (i as f32 - if many > MOST { self.seat.v } else { 0.0 } - (c.max(1) - 1) as f32 / 2.0) * o.step }
    fn seated(&self, i: usize, many: usize) -> bool { many <= MOST || (self.seat.to as usize..self.seat.to as usize + SEATS).contains(&i) }
    /// How many more there are on that side
    fn unseen(&self, on: bool, many: usize) -> usize { if many <= MOST { 0 } else if on { many.saturating_sub(self.seat.to as usize + SEATS) } else { self.seat.to as usize } }
    pub(super) fn seat_go(&mut self, on: bool, soft: bool) {
        self.seat.to = (self.seat.to + if on { SEATS as f32 } else { -(SEATS as f32) }).clamp(0.0, seat_end(call::now().l.len()));
        if !soft { self.seat.v = self.seat.to }
    }
    fn page_row(&self) -> Row { let (step, r) = if call::now().l.len() > 6 { (74.0, 23.0) } else { (88.0, 25.0) }; Row { mid: OW / 2.0, y: 91.0, r, step, most: MOST, name: 120.0, size: 12.5 } }
    pub(super) fn warmth(&self, h: Hot) -> f32 { self.heat.iter().find(|x| x.0 == h).map_or(0.0, |x| x.1) }
    /// How loud somebody is for you: the middle is as they are, the right end twice that
    pub(super) unsafe fn slide(&self, p: &Pen, r: Rect, v: f32, mute: bool, a: f32, q: f32, t: Theme) {
        let (y, w) = ((r.t + r.b) / 2.0, r.r - r.l);
        let a = if mute { a * 0.4 } else { a };
        p.fill(rect(r.l, y - 2.0, w, 4.0), 2.0, WHITE.a(0.16));
        if v > 0.0 { p.gradient(rect(r.l, y - 2.0, (w * v).max(4.0), 4.0), 2.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel.a(a)), (1.0, t.red.a(a))]) }
        p.fill(rect(r.l + w / 2.0 - 0.75, y - 4.5, 1.5, 9.0), 0.0, WHITE.a(0.30));
        let o = 4.5 + 1.5 * q;
        p.fill(rect(r.l + w * v - o, y - o, o * 2.0, o * 2.0), o, if mute { t.dim } else { WHITE.a(0.55 + 0.45 * a) });
    }
    /// So many of them have a place; one of the others talks: that one takes the last. Not while you are at somebody's loudness
    fn seats<'a>(&self, l: &'a [Who], most: usize) -> Vec<&'a Who> {
        let more = l.len() > most;
        let mut v: Vec<&Who> = l.iter().take(if more { most - 1 } else { most }).collect();
        let at = |h: Hot| matches!(h, Hot::Vol(_) | Hot::VolBar(_));
        if more && !at(self.hot) && !self.down.is_some_and(at) { let k = v.len(); if let Some(x) = l.iter().skip(k).find(|x| x.talks) { v[k - 1] = x } }
        v
    }
    /// One of them: the face, the name below
    unsafe fn one_of(&self, p: &Pen, s: &Store, t: Theme, x: &Who, m: f32, w: &Row) {
        self.draw_face(p, s, x, (m, w.y), w.r, self.loudest(), t);
        if w.name < 0.0 { return; }
        // at somebody's loudness: the number stands where the name is
        let at = self.vol_page.mates.iter().position(|m| m.id == x.id).filter(|j| self.page == CALL && self.open && [Hot::Vol(MATE + j), Hot::VolBar(MATE + j)].iter().any(|h| self.hot == *h || self.down == Some(*h)));
        let r = rect(m - w.step / 2.0 + 2.0, w.name, w.step - 4.0, 18.0);
        if at.is_some() { return p.text(&if x.quiet { "OFF".into() } else { format!("{}%", x.vol) }, r, w.size, true, if x.quiet { t.red } else { WHITE }, Al::C); }
        p.text(&crate::ar::raw(&x.name), r, w.size, true, WHITE.a(0.72 + 0.28 * self.voice(&x.id)), Al::C);
    }
    /// Everybody side by side; the last place says how many more there are
    pub(super) unsafe fn call_row(&self, p: &Pen, s: &Store, t: Theme, w: Row) { let n = call::now(); self.row_of(p, s, t, &n.l, n.l.len(), w) }
    unsafe fn row_of(&self, p: &Pen, s: &Store, t: Theme, all: &[Who], many: usize, w: Row) {
        let (l, more) = (self.seats(all, w.most), all.len() > w.most);
        let c = l.len() + more as usize;
        let x0 = w.mid - (c.max(1) - 1) as f32 * w.step / 2.0;
        for (i, x) in l.iter().enumerate() { self.one_of(p, s, t, x, x0 + i as f32 * w.step, &w) }
        if more {
            let o = rect(x0 + l.len() as f32 * w.step - w.r, w.y - w.r, w.r * 2.0, w.r * 2.0);
            p.disc(Rect { ..o }, WHITE.a(0.10));
            p.text(&format!("+{}", many - l.len()), o, w.r * 0.65, true, WHITE, Al::C);
        }
    }
}
/// The furthest the page goes
fn seat_end(many: usize) -> f32 { if many > MOST { (many - SEATS) as f32 } else { 0.0 } }
impl Panel {
    /// The key: the notch itself over games, there or not
    pub unsafe fn notch_stays(&mut self) {
        self.s.flip("notch_stay");
        self.play(Ev::Tab);
        let on = self.s.on("notch_stay");
        self.with(|p, n| n.say(&p.s, '\u{E718}', "STAYS IN GAMES".into(), if on { "ON" } else { "OFF" }.into(), None, !on, true));
        self.notch_step(None);
        self.set_redraw();
    }
    /// The key: your call over games, there or not
    pub unsafe fn notch_strip(&mut self) {
        self.s.flip("notch_callgame");
        self.play(Ev::Tab);
        let on = self.s.on("notch_callgame");
        self.with(|p, n| n.say(&p.s, '\u{E716}', "CALL OVER GAMES".into(), if on { "ON" } else { "OFF" }.into(), None, !on, true));
        self.notch_step(None);
        self.set_redraw();
    }
    /// Discord said something
    pub(super) unsafe fn notch_call(&mut self) {
        // only who talks: the first word brings it at once
        if self.notch.as_ref().is_some_and(|n| n.strip && !n.shown) && call::now().l.iter().any(|x| x.talks) { self.with(|p, n| n.voices_from(&p.s)); self.notch_step(None) }
        self.with(|p, n| {
            n.call_faces(&p.g, &p.s);
            n.voices_from(&p.s);
            n.mates_from();
            for (name, came) in call::news() { if p.s.on("notch_callnote") && !n.open && !n.strip { n.say(&p.s, '\u{E716}', crate::ar::raw(&name), if came { "JOINED THE CALL" } else { "LEFT THE CALL" }.into(), None, false, false) } }
            if n.open { if (n.page == CALL || n.page == VOL) && n.draw_open(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() } } else if n.shown && n.draw_shut(&p.g, &p.s, p.tt[NOTCH]) { p.g.commit() }
        });
    }
    /// The soft light around who talks: some 30 pictures a second are enough for it, however fast the screen is
    pub(super) unsafe fn notch_voices(&mut self) {
        self.with(|p, n| {
            let dt = n.hush.replace(Instant::now()).map_or(0.03, |t| t.elapsed().as_secs_f32()).min(0.1);
            if n.shown { n.voices_step(dt) } else { for x in &mut n.voices { x.1 = x.2 } }
            if n.voices_still() { KillTimer(n.h, 6); n.hush = None }
            if !n.shown { return; }
            let new = if n.open { (n.page == CALL || n.page == VOL) && n.draw_open(&p.g, &p.s, p.tt[NOTCH]) } else { n.note.is_none() && n.draw_shut(&p.g, &p.s, p.tt[NOTCH]) };
            if n.busy() { return; } // the next picture takes it along
            if n.dusk && !n.waves { n.place(&p.g, &p.s, p.tt[NOTCH]) } // the light in its edge goes with the voice
            if new || n.dusk { p.g.commit() }
        });
    }
}
