//! The call in the notch. Closed: the faces of who is in it, the one who talks stands out. Open: a page of its own with names and three buttons.
use super::*;
use crate::call::{self, Link, Who};

pub(super) const FACES: char = '\u{1}'; // stands for them at the end of the closed notch
const MOST: usize = 7; // so many faces side by side, more = a number
const FEW: usize = 4; // in the closed one
/// Where a row of faces stands: its middle, how big, how far apart, at most how many, where the names begin
pub(super) struct Row { pub mid: f32, pub y: f32, pub r: f32, pub step: f32, pub most: usize, pub name: f32, pub size: f32 }
pub(super) fn shown(s: &Store) -> bool { s.on("notch_call") && call::there() }
/// In a call right now, and it may be seen
pub(super) fn live(s: &Store) -> bool { shown(s) && call::inside() }
/// A face without a picture: always the same colour for the same one
fn tone(id: &str) -> Color { let n = id.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)); crate::store::hex([0x5B7FD6, 0xC26A8D, 0x4E9E86, 0xC28A4A, 0x8A6CCB, 0x5A93A8][n as usize % 6]) }

impl Notch {
    pub(super) fn voice(&self, id: &str) -> f32 { self.voices.iter().find(|x| x.0 == id).map_or(0.0, |x| x.1) }
    /// Every light is where it should be
    pub(super) fn voices_still(&self) -> bool { self.voices.iter().all(|x| x.1 == x.2) }
    /// Who talks, from Discord; the light around them comes and goes softly. Turned off: at once
    pub(super) fn voices_from(&mut self, s: &Store) {
        let n = call::now();
        let l = if live(s) { n.l } else { vec![] };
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
        format!("{:?}{}{}{}{:?}{:?}{}", n.link, n.name, n.mute, n.deaf, n.l.iter().map(|x| (&x.id, &x.name, &x.face, x.mute, x.deaf)).collect::<Vec<_>>(), self.voices.iter().map(|x| (x.1 * 16.0) as i32).collect::<Vec<_>>(), self.faces.len())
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
    unsafe fn draw_face(&self, p: &Pen, s: &Store, x: &Who, at: (f32, f32), r: f32, talks: f32, t: Theme) {
        let v = self.voice(&x.id);
        let circle = |r: f32| rect(at.0 - r, at.1 - r, r * 2.0, r * 2.0);
        if v > 0.0 { p.disc(circle(r + 2.0 + r * 0.10 * v), t.red.a(0.30 * v)); p.disc(circle(r + r * 0.085 * v.min(1.0) + 0.6), t.red.a(v)) }
        match call::face_of(&s.dir, x).and_then(|f| self.faces.get(&f)).and_then(|b| b.as_ref()) {
            Some(b) => p.image(b, circle(r), 1.0),
            None => { p.disc(circle(r), tone(&x.id)); p.text(&crate::ar::raw(&x.name.chars().next().unwrap_or('?').to_uppercase().to_string()), circle(r), r * 0.95, true, WHITE, Al::C) }
        }
        let back = 0.38 * talks * (1.0 - v);
        if back > 0.0 { p.disc(circle(r), Color(0.0, 0.0, 0.0, back)) }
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

    // ---------------------------------------------------------------- its page
    pub(super) fn call_spots(&self) -> Vec<(Hot, Rect)> {
        let n = call::now();
        let w = 128.0;
        match (n.link, &n.room) {
            (Link::Ask | Link::Bad(_), _) => vec![(Hot::CallGo, rect(OW / 2.0 - 100.0, 146.0, 200.0, 38.0))],
            (Link::On, Some(_)) => [Hot::CallMic, Hot::CallEar, Hot::CallEnd].into_iter().enumerate().map(|(i, h)| (h, rect(OW / 2.0 - (w * 3.0 + 20.0) / 2.0 + i as f32 * (w + 10.0), 160.0, w, 38.0))).collect(),
            _ => vec![],
        }
    }
    pub(super) unsafe fn call_button(&self, p: &Pen, h: Hot, r: &Rect, q: f32, t: Theme) {
        let n = call::now();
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
        let c = n.l.len().min(MOST);
        let (step, r) = if c > 6 { (74.0, 23.0) } else { (88.0, 26.0) };
        self.call_row(p, s, t, Row { mid: OW / 2.0, y: 94.0, r, step, most: MOST, name: 127.0, size: 12.5 });
    }
    /// Everybody side by side, names below; the last place says how many more there are
    pub(super) unsafe fn call_row(&self, p: &Pen, s: &Store, t: Theme, w: Row) {
        let n = call::now();
        let more = n.l.len() > w.most;
        let mut l: Vec<&Who> = n.l.iter().take(if more { w.most - 1 } else { w.most }).collect();
        if more { let k = l.len(); if let Some(x) = n.l.iter().skip(k).find(|x| x.talks) { l[k - 1] = x } }
        let c = l.len() + more as usize;
        let (x0, talks) = (w.mid - (c.max(1) - 1) as f32 * w.step / 2.0, self.loudest());
        for (i, x) in l.iter().enumerate() {
            let m = x0 + i as f32 * w.step;
            self.draw_face(p, s, x, (m, w.y), w.r, talks, t);
            let v = self.voice(&x.id);
            p.text(&crate::ar::raw(&x.name), rect(m - w.step / 2.0 + 2.0, w.name, w.step - 4.0, 18.0), w.size, true, WHITE.a(0.72 + 0.28 * v), Al::C);
        }
        if more {
            let o = rect(x0 + l.len() as f32 * w.step - w.r, w.y - w.r, w.r * 2.0, w.r * 2.0);
            p.disc(Rect { ..o }, WHITE.a(0.10));
            p.text(&format!("+{}", n.l.len() - l.len()), o, w.r * 0.65, true, WHITE, Al::C);
        }
    }
}
impl Panel {
    /// Discord said something
    pub(super) unsafe fn notch_call(&mut self) {
        self.with(|p, n| {
            n.call_faces(&p.g, &p.s);
            n.voices_from(&p.s);
            for (name, came) in call::news() { if p.s.on("notch_callnote") && !n.open { n.say(&p.s, '\u{E716}', crate::ar::raw(&name), if came { "JOINED THE CALL" } else { "LEFT THE CALL" }.into(), None, false, false) } }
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
