//! BIG CIRCLE: the round clock out of the middle of a background, as a box of its own that stands on any wallpaper. Your picture fits in it.
//! It is drawn four times a minute; only the fire of EMBER moves, and only while you see it.
use super::*;
use crate::{ember, galaxy, glass, ink, stage, uproar};
use std::{path::Path, sync::mpsc::{channel, Receiver, TryRecvError}};

pub const WIDE: i32 = 440;
const M: f64 = 220.0;
pub fn high(look: u8) -> i32 { if look == ORBIT { 300 } else { WIDE } }
/// What takes long to work out: your picture, and the fire around the clock. Made beside, so that nothing waits for it
enum Ready { Dots(Pix), Drawn((Vec<f32>, Vec<bool>, usize)), None }
pub struct Dial { want: String, wait: Option<Receiver<(Ready, Vec<Pix>)>>, pic: Option<Com>, base: Option<Com>, fire: Vec<Com>, sheet: Option<Com>, u: f32, key: String }

fn picture(s: &Store) -> String { let f = s.text("dial_pic"); if f.is_empty() || !Path::new(f).is_file() { String::new() } else { f.into() } }
/// Your picture in its own colours, or in all the shades of one colour; round, ready to stand in the circle
fn toned(p: &Pix, one: Option<Color>) -> Pix {
    const Z: usize = 700;
    let k = p.w.min(p.h) as f64; // the middle of it; of a high picture rather the upper part
    let (ox, oy) = ((p.w as f64 - k) / 2.0, (p.h as f64 - k) * 0.3);
    let at = |x: f64, y: f64, c: usize| p.d[(y.clamp(0.0, p.h as f64 - 1.0) as usize * p.w as usize + x.clamp(0.0, p.w as f64 - 1.0) as usize) * 4 + c] as f64;
    let shades = one.map(shades);
    stage::dots(Z as u32, Z as u32, |u, v| {
        let (x, y) = (ox + u * k - 0.5, oy + v * k - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let (a, b) = (x - i, y - j);
        let c: [f64; 3] = std::array::from_fn(|q| (at(i, j, 2 - q) * (1.0 - a) + at(i + 1.0, j, 2 - q) * a) * (1.0 - b) + (at(i, j + 1.0, 2 - q) * (1.0 - a) + at(i + 1.0, j + 1.0, 2 - q) * a) * b);
        let edge = ((1.0 - (u * 2.0 - 1.0).hypot(v * 2.0 - 1.0)) * Z as f64 / 3.0).clamp(0.0, 1.0);
        (match &shades { Some(s) => s[(c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114).clamp(0.0, 255.0) as usize], None => c }, edge)
    })
}
/// From nearly black through the colour to nearly white
fn shades(c: Color) -> Vec<[f64; 3]> {
    let (_, much, hue) = crate::tint::lch(c.0, c.1, c.2);
    (0..256).map(|i| { let q = i as f32 / 255.0; crate::tint::rgb(0.12 + 0.85 * q, much * (1.0 - (2.0 * q - 1.0).abs().powf(2.6)), hue).map(|x| x as f64 * 255.0) }).collect()
}
/// Is your picture in it?
fn own(s: &Store, look: u8) -> bool { s.text(if look == PANE { "dial_art" } else { "dial_in" }) == "pic" && !s.text("dial_pic").is_empty() }
impl Dial {
    pub fn new() -> Dial { Dial { want: String::new(), wait: None, pic: None, base: None, fire: vec![], sheet: None, u: 0.0, key: String::new() } }
    /// Your picture is not there yet
    pub fn waits(&self) -> bool { self.wait.is_some() }
    /// Draws what is new. back: the fire, front: the rest. true = it wants to be asked again soon
    pub unsafe fn step(&mut self, g: &Gfx, s: &Store, red: Color, look: u8, u: f32, seen: bool, back: &Visual, front: &Visual) -> bool {
        let pic = if own(s, look) { picture(s) } else { String::new() };
        let bare = s.text("dial_bare") == "1" && look != PANE;
        // its own colours, or all in yours; else as the theme prints it
        let tone = match s.text(if look == PANE { "dial_glass" } else { "dial_tone" }) { _ if pic.is_empty() => 0, "own" => 1, "mine" => 2, _ => 0 };
        let burns = look == EMBER && !bare && s.on("em_fire") && s.on("em_move");
        let (art, games, night) = (s.text("dial_art").to_string(), look == PANE && s.text("dial_ring") == "games", look == INK && s.text("in_mode") == "night");
        let icons = if games { stage::icons() } else { vec![] };
        let _t = crate::tint::on(g, crate::mix::suit_of(look), crate::tint::BOXES);
        let inked = if look == DUSK && crate::dusk::is_live(crate::tint::BOXES) { 0 } else { crate::tint::mark(crate::mix::suit_of(look), crate::tint::BOXES) }; // those of the background only colour what is around your picture
        let want = format!("{look} {pic} {burns} {art} {games} {night} {bare} {tone} {} {icons:?} {}", if tone == 2 { format!("{red:?}") } else { String::new() }, inked);
        if want != self.want {
            *self = Dial { want, ..Dial::new() };
            if burns || !pic.is_empty() {
                let (tx, rx) = channel();
                let f = pic.clone();
                std::thread::spawn(move || {
                    let ok = co_start();
                    let p = if f.is_empty() { Ready::None } else {
                        let f = Path::new(&f);
                        match look {
                            PANE if tone == 2 => pixels(f, 1000, 1000).map_or(Ready::None, |mut p| { let s = shades(red); for q in p.d.chunks_exact_mut(4) { let c = s[((q[2] as u32 * 299 + q[1] as u32 * 587 + q[0] as u32 * 114) / 1000).min(255) as usize]; for j in 0..3 { q[j] = c[2 - j] as u8 } } Ready::Dots(glass::pieces(&p, 0.6)) }),
                            _ if tone > 0 => pixels(f, 1000, 1000).map_or(Ready::None, |p| Ready::Dots(toned(&p, (tone == 2).then_some(red)))),
                            EMBER => ember::picture(f).map_or(Ready::None, Ready::Dots), INK => ink::picture(f).map_or(Ready::None, Ready::Dots),
                            PANE => pixels(f, 1000, 1000).map_or(Ready::None, |p| Ready::Dots(glass::pieces(&p, 0.6))),
                            DUSK => pixels(f, 1000, 1000).map_or(Ready::None, |p| Ready::Dots(toned(&p, None))),
                            _ => pixels(f, 700, 700).map_or(Ready::None, |p| Ready::Drawn(crate::tone::figure(&p, 1.0))),
                        }
                    };
                    let _ = tx.send((p, if burns { ember::ring_fire() } else { vec![] }));
                    if ok { co_stop() }
                });
                self.wait = Some(rx);
            }
        }
        if let Some(rx) = &self.wait {
            match rx.try_recv() {
                Ok((p, fire)) => {
                    self.pic = match p { Ready::Dots(p) => g.plain(&p), Ready::Drawn(f) if look == SHARD => uproar::printed(g, f), Ready::Drawn(f) => galaxy::printed(g, f), Ready::None => None };
                    self.fire = fire.iter().filter_map(|p| g.bitmap(p)).collect();
                    (self.wait, self.key, self.base) = (None, String::new(), None);
                }
                Err(TryRecvError::Disconnected) => self.wait = None,
                Err(_) => {}
            }
        }
        if self.u != u { (self.u, self.base, self.sheet) = (u, None, None); self.key.clear() }
        let (w, h) = (WIDE as f32, high(look) as f32);
        let (hour, min, sec) = stage::clock();
        let burning = !self.fire.is_empty();
        let key = format!("{} {} {}{}", hour as u32, min as u32, if burning { 0 } else { sec as u32 / 15 }, if look == DUSK { crate::dusk::mark() } else { String::new() });
        let new = key != self.key;
        if new {
            self.key = key;
            let n = (w * u).ceil().max(8.0) as u32;
            let glass_look = stage::Look { kind: 3, ring: if games { 3 } else { 1 }, pick: if self.pic.is_some() { 3 } else { match art.as_str() { "bird" => 1, "koi" => 2, _ => 0 } }, ..Default::default() };
            ink::set_night(night);
            if self.base.is_none() { let own = if look == PANE { self.pic.take() } else { None }; self.base = ground(g, look, n, &glass_look, own) }
            let (base, pic) = (self.base.as_ref(), self.pic.as_ref());
            g.face.set(match look { EMBER => "Georgia", _ => "" });
            g.paint(front, w, h, u, |p| shape(p, look, base, pic, burning, &glass_look, hour, min, [bare, tone > 0]));
            g.face.set("");
            ink::set_night(false);
        }
        if burning && (seen || new) {
            let mut d: SYSTEMTIME = zeroed();
            GetLocalTime(&mut d);
            let t = d.wSecond as f64 + d.wMilliseconds as f64 / 1000.0;
            let f = &self.fire[(t * ember::FPS) as usize % self.fire.len()];
            let sheet = self.sheet.get_or_insert_with(|| g.sheet(w, h, u, |_| {}));
            g.again(sheet, u, |p| p.fan(f, rect(30.0, 30.0, 380.0, 380.0), 280.0, min as f32 / 60.0));
            back.show(sheet);
            back.opacity(1.0);
        } else if !burning && new { g.paint(back, 1.0, 1.0, 1.0, |_| {}) }
        g.commit();
        self.wait.is_some() || burning && seen
    }
}
/// What lies under it and takes a moment to work out
unsafe fn ground(g: &Gfx, look: u8, n: u32, glass_look: &stage::Look, own: Option<Com>) -> Option<Com> {
    match look {
        PANE => glass::floor_of(g, n, glass_look, own),
        INK => g.bitmap(&ink::paper_pix(n.min(900), n.min(900), 300.0, 1200.0)),
        ORBIT => g.bitmap(&stage::shine(n, n * 2 / 3, |a, b| { let (x, y) = (a * 2.0 - 1.0, b * 2.0 - 1.0); let f = ((1.0 - x.hypot(y)) * 3.0).clamp(0.0, 1.0); let (sn, cs) = (-0.33f64).sin_cos(); let (x, y) = (x * 395.0, y * 263.0); let (p, q) = (x * cs + y * sn, (y * cs - x * sn) / 0.55); galaxy::spiral(0.5 + p / 1250.0, 0.5 + q / 1250.0).map(|c| c * f) })),
        _ => None,
    }
}
/// All of it but the fire that moves
unsafe fn shape(p: &Pen, look: u8, base: Option<&Com>, pic: Option<&Com>, burning: bool, glass_look: &stage::Look, hour: f64, min: f64, [bare, whole]: [bool; 2]) {
    let (w, h, games) = (WIDE as f32, high(look) as f32, glass_look.ring == 3);
    match look {
        EMBER => p.shift(20.0, || p.by([1.0, 0.0, 0.0, 1.0, 0.0, 20.0], || {
            if !burning && !bare { stage::glow(p, 200.0, 200.0, 200.0, stage::rgb(255, 130, 50, 1.0), 0.30) }
            ember::dial(p, hour as usize % 12, min, burning, pic);
            let a = min / 60.0 * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
            if !bare { stage::glow(p, 200.0 + 126.0 * a.cos(), 200.0 + 126.0 * a.sin(), 46.0, stage::rgb(255, 225, 170, 1.0), 0.9) }
        })),
        INK => p.within((M as f32, M as f32), 0.95, || {
            // a round sheet of paper: ink needs something to stand on
            let gr = ember::air();
            let round: Vec<[f32; 2]> = (0..=120).map(|i| { let (s, c) = (i as f64 / 120.0 * std::f64::consts::TAU).sin_cos(); let r = 225.0 + if bare { 0.0 } else { 7.0 } * (gr.fbm(c * 5.0 + 9.0, s * 5.0 + 9.0, 4) - 0.5); [(r * c) as f32, (r * s) as f32] }).collect();
            p.inside(&[round.clone()], || if let Some(b) = base { p.image(b, rect(-231.0, -231.0, 462.0, 462.0), 1.0) });
            p.bent(&round, 1.6, ink::black().a(0.35));
            ink::sun(p, &mut stage::Dice(91), 0.0, 0.0);
            if let Some(b) = pic { p.image(b, rect(-136.0, -136.0, 272.0, 272.0), 1.0) }
            p.turned(-230.0, -230.0, 0.0, || {
                let h = if hour < 1.0 { 12 } else { hour as usize };
                ink::dial(p, h, min / 60.0, bare);
                if !bare { ink::bloom(p, h) }
            })
        }),
        PANE => {
            let Some(b) = base else { return };
            let r = rect(3.0, 3.0, w - 6.0, h - 6.0);
            p.image(b, r, 1.0);
            p.lights(|| p.image(b, r, if glass_look.pick == 3 { 0.10 } else { 0.26 }));
            if !games { p.within((M as f32, M as f32), (w - 6.0) / 900.0, || glass::hands(p, hour, min)) }
        }
        SHARD => p.within((M as f32, M as f32), 0.545, || { 
            if bare { for (r, c) in [(234.0, stage::rgb(11, 11, 12, 1.0)), (226.0, stage::rgb(246, 242, 234, 1.0))] { p.fill(rect(-r, -r, 2.0 * r, 2.0 * r), r, c) } } else { uproar::moon(p, false, if whole { None } else { pic }) }
            if bare || whole { if let Some(b) = pic { let y = if whole { -200.0 } else { -218.0 }; p.image(b, rect(-200.0, y, 400.0, 400.0), 1.0) } }
            uproar::face(p, hour, min, pic.is_some())
        }),
        DUSK => p.within((M as f32, M as f32), 1.0, || crate::afterglow::face(p, hour, min, pic, bare, whole)),
        _ => p.within((M as f32, h / 2.0), 0.555, || {
            // dark behind it: stars need a night
            p.by([1.0, 0.0, 0.0, 0.64, 0.0, 0.0], || p.glow(rect(-396.0, -396.0, 792.0, 792.0), &[(0.0, stage::rgb(5, 6, 22, 0.86)), (0.72, stage::rgb(5, 6, 22, 0.70)), (1.0, stage::rgb(5, 6, 22, 0.0))]));
            if let Some(b) = base.filter(|_| !bare) { p.image(b, rect(-395.0, -263.0, 790.0, 526.0), if pic.is_some() { 0.35 } else { 1.0 }) }
            if let Some(b) = pic { p.image(b, rect(-205.0, -205.0, 410.0, 410.0), 1.0) }
            galaxy::face(p, hour, min)
        }),
    }
}
/// As a small picture
pub unsafe fn still(g: &Gfx, s: &Store, look: u8, u: f32) -> Option<(Com, f32, f32)> {
    let (w, h) = ((WIDE as f32 * u).ceil(), (high(look) as f32 * u).ceil());
    let gl = stage::Look { kind: 3, ring: 1, pick: match s.text("dial_art") { "bird" => 1, "koi" => 2, _ => 0 }, ..Default::default() };
    ink::set_night(look == INK && s.text("in_mode") == "night");
    if look == DUSK { crate::dusk::aim(None, crate::tint::BOXES, (WIDE as f32, WIDE as f32)) }
    let base = ground(g, look, (w as u32 * 2).max(64), &gl, None);
    g.face.set(match look { EMBER => "Georgia", _ => "" });
    let (hour, min, _) = stage::clock();
    let b = g.still(w as u32, h as u32, u, |p| shape(p, look, base.as_ref(), None, false, &gl, hour, min, [false; 2]));
    g.face.set("");
    ink::set_night(false);
    b.map(|b| (b, w, h))
}
