//! The pictures of MIX: every part in every theme, so you see it before you take it. Made when the page is opened, a few at a time, and gone with it.
use crate::{gfx::*, mix::{self, PIECES}, panel::{Panel, WHITE}, pixel::{self, Kind}, store::{Store, Theme}, themes};
use std::time::Instant;
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

pub const STEP: usize = 41; // the timer
pub struct Sample { pub turn: u32, pub i: usize, pub suit: usize, pub pic: Com, pub w: f32, pub h: f32 }
/// As big as they are shown
pub const PIC: (f32, f32) = (104.0, 68.0);
const KINDS: [Kind; 9] = [Kind::Time, Kind::Pc, Kind::Todo, Kind::Again, Kind::Games, Kind::Sky, Kind::Disc, Kind::Dial, Kind::Fire];

/// The settings as if this part came out of that theme; never written
fn as_if(s: &Store, id: &str, suit: usize) -> Store {
    let mut z = s.clone();
    z.set.insert("mix".into(), "1".into());
    z.set.insert("skin".into(), "1".into());
    z.set.insert("skin_sc".into(), String::new());
    z.set.insert("scene_clear".into(), "0".into());
    z.set.insert(format!("mix{}", themes::suit(s)), format!("{id}:{suit}"));
    z
}
/// The usual clock with its three rings
unsafe fn usual(p: &Pen, t: Theme, readings: bool) {
    let r = rect(1.0, 1.0, 198.0, if readings { 82.0 } else { 118.0 });
    p.fill(r, 16.0, Color(t.bg.0, t.bg.1, t.bg.2, 0.92));
    p.edge(r, 16.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.steel.a(0.9)), (1.0, t.red)], 1.6);
    let y = if readings { 41.0 } else {
        p.text("12:45", rect(0.0, 10.0, 200.0, 54.0), 44.0, true, t.text, Al::C);
        p.gradient(rect(24.0, 68.0, 152.0, 3.0), 1.5, (24.0, 0.0), (176.0, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
        p.text("MONDAY 12", rect(0.0, 78.0, 200.0, 26.0), 15.0, true, t.dim, Al::C);
        return;
    };
    for (i, v) in [0.38f32, 0.64, 0.52].into_iter().enumerate() {
        let x = 42.0 + i as f32 * 58.0;
        let arc = |to: f32| (0..=40).map(|j| { let (s, c) = (j as f32 / 40.0 * to * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2).sin_cos(); [x + 22.0 * c, y + 22.0 * s] }).collect::<Vec<_>>();
        p.line(&arc(1.0), 5.0, WHITE.a(0.12));
        p.line(&arc(v), 5.0, if i == 1 { t.steel } else { t.red });
        p.text(&format!("{:.0}", v * 100.0), rect(x - 20.0, y - 12.0, 40.0, 24.0), 14.0, true, t.text, Al::C);
    }
}
unsafe fn one(g: &Gfx, s: &Store, t: Theme, arts: &[Option<Com>], own: Option<&(Com, f32, f32)>, i: usize, suit: usize, k: f32) -> Option<(Com, f32, f32)> {
    let id = PIECES[i].id;
    let (pw, ph) = (PIC.0 * k, PIC.1 * k);
    let draw = |w: f32, h: f32, f: &dyn Fn(&Pen)| { let z = (pw / w).min(ph / h); let (a, b) = ((w * z).ceil(), (h * z).ceil()); g.still(a as u32, b as u32, z, |p| f(p)).map(|c| (c, a, b)) };
    match id {
        "bar" => { let z = as_if(s, id, suit); draw(236.0, 56.0, &|p| crate::bar::sample(p, &z, t, rect(8.0, 8.0, 220.0, 40.0))) }
        "panel" => { let z = as_if(s, id, suit); draw(620.0, 405.0, &|p| crate::skin::sample(p, &z, t, 620.0, 405.0)) }
        "wall" => draw(320.0, 180.0 * 1.162, &|p| p.clip(rect(0.0, 0.0, 320.0, 210.0), || match own.filter(|_| suit == 0) {
            Some((b, w, h)) => { let z = (320.0 / w).max(210.0 / h); p.image(b, rect((320.0 - w * z) / 2.0, (210.0 - h * z) / 2.0, w * z, h * z), 1.0) }
            None => themes::wall_art(p, suit, rect(-27.0, 0.0, 374.0, 210.0), t, arts),
        })),
        "time" | "pc" if suit == 0 => { let r = id == "pc"; draw(200.0, if r { 84.0 } else { 120.0 }, &|p| usual(p, t, r)) }
        _ => {
            let look = mix::look(suit);
            // first small, to know its shape, then as big as it fits
            let (_, w, h) = pixel::sample::of(g, s, t, KINDS[i], look, if look == pixel::DOTS { 1.0 } else { 0.1 })?;
            let z = if look == pixel::DOTS { return pixel::sample::of(g, s, t, KINDS[i], look, 1.0) } else { (pw / w).min(ph / h) * 0.1 };
            pixel::sample::of(g, s, t, KINDS[i], look, z)
        }
    }
}
impl Panel {
    /// What the pictures were made with
    fn sampled(&self) -> String { let s = &self.s; format!("{:?} {:?} {} {} {}", [self.t.red, self.t.steel, self.t.bg], [(1, 0), (5, 1), (5, 2), (5, 3)].map(|(a, b)| crate::tint::mark(a, b)), s.text("in_mode"), s.text("dial_art"), s.text("w_24h")) }
    /// The page is open: its pictures come
    pub unsafe fn samples_soon(&mut self) { if self.set.as_ref().is_some_and(|x| x.sect == 23 || !x.samples.is_empty()) && self.set.as_ref().is_none_or(|x| x.sect != 23 || x.sample_key != self.sampled()) { SetTimer(self.h, STEP, 15, None); } }
    pub unsafe fn samples_step(&mut self) {
        let more = self.samples();
        if !more { KillTimer(self.h, STEP); }
        let Some(x) = self.set.as_mut() else { return };
        x.sample_beat += 1;
        if !more || x.sample_beat % 5 == 0 { self.set_redraw(); self.g.commit() }
    }
    /// A few more pictures. true = there are still some to make
    pub unsafe fn samples(&mut self) -> bool {
        let key = self.sampled();
        let (k, t) = (self.k, self.t);
        let Some(x) = self.set.as_mut() else { return false };
        if x.sect != 23 { x.samples.clear(); x.sample_arts.clear(); x.sample_key.clear(); return false; }
        if x.sample_key != key { x.sample_key = key; x.sample_turn += 1; x.sample_arts.clear(); x.sample_own = None } // the old ones stay until the new ones are there
        let turn = x.sample_turn;
        let at = Instant::now();
        for i in 0..PIECES.len() { for &suit in PIECES[i].from {
            if x.samples.iter().any(|q| (q.turn, q.i, q.suit) == (turn, i, suit)) { continue; }
            if at.elapsed().as_millis() > 24 { return true; }
            if PIECES[i].id == "wall" {
                if x.sample_arts.is_empty() { x.sample_arts = (0..themes::COUNT).map(|_| None).collect(); x.sample_own = themes::own_wall(&self.g, (PIC.0 * k * 1.5) as u32) }
                if suit > 0 { x.sample_arts[suit] = themes::one_art(&self.g, suit, suit) }
            }
            let (pic, w, h) = one(&self.g, &self.s, t, &x.sample_arts, x.sample_own.as_ref(), i, suit, k).unwrap_or((Com(std::ptr::null_mut()), 0.0, 0.0));
            x.samples.retain(|q| (q.i, q.suit) != (i, suit));
            x.samples.push(Sample { turn, i, suit, pic, w, h });
        } }
        x.sample_arts.clear();
        false
    }
}
