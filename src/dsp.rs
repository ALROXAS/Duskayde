//! The microphone filter itself, in Rust: rumble cut, noise remover (rnn.rs), gate, equalizer, leveler, limiter.
//! It does the same as the lines it writes for Equalizer APO, so a filter can be tried on a recording a thousand times.
use crate::rnn::{Rnn, FRAME};
use std::f32::consts::PI;
pub const RATE: f32 = 48000.0;

pub fn amp(db: f32) -> f32 { 10f32.powf(db / 20.0) }
pub fn db(x: f32) -> f32 { 20.0 * x.max(1e-7).log10() }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Peak, High, Low, Cut } // Cut: nothing below it
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Band { pub kind: Kind, pub f: f32, pub g: f32, pub q: f32, pub on: bool }
pub fn band(kind: Kind, f: f32, g: f32, q: f32) -> Band { Band { kind, f, g, q, on: true } }

/// Everything a filter is made of. Levels in dB, times in steps of 10 ms
#[derive(Clone, PartialEq, Debug)]
pub struct Set {
    pub pre: f32, pub cut: f32,
    pub clean: bool, pub vad: f32, pub hold: f32, pub back: f32, // how sure it must be that this is a voice, how long it stays open after and before a word
    pub gate: bool, pub line: f32, pub down: f32, // quieter than the line: goes down by so much
    pub eq: Vec<Band>,
    pub even: bool, pub over: f32, pub ratio: f32, pub up: f32,
    pub limit: bool,
    pub loud: bool, // a shout is never taken for noise
    pub soft: f32, // so much of your own sound stays under the words, 0 = nothing
    pub ess: f32, // sharp S sounds get softer, 0 = not at all, 1 = most
    pub att: f32, pub rel: f32, // the gate in ms: how fast it opens and closes
}
impl Set {
    /// As one line for the settings
    pub fn save(&self) -> String {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        let more = (self.ess, self.att, self.rel) != MORE; // without these an older Duskayde can read it too
        let mut v = vec![if more { 3.0 } else { 2.0 }, self.pre, self.cut, b(self.clean), self.vad, self.hold, self.back, b(self.gate), self.line, self.down, b(self.even), self.over, self.ratio, self.up, b(self.limit), b(self.loud), self.soft];
        if more { v.extend([self.ess, self.att, self.rel]) }
        for e in &self.eq { v.extend([e.kind as u8 as f32, e.f, e.g, e.q, b(e.on)]) }
        v.iter().map(|x| ((x * 1000.0).round() / 1000.0).to_string()).collect::<Vec<_>>().join(" ")
    }
    pub fn read(s: &str) -> Option<Set> {
        let v: Vec<f32> = s.split(' ').map(|x| x.parse().ok().filter(|x: &f32| x.is_finite())).collect::<Option<_>>()?;
        let n = match v[0] as i32 { 1 => 15, 2 => 17, 3 => 20, _ => return None }; // the first ones knew nothing of shouts
        if v.len() < n || v.len() > n + 5 * 12 || (v.len() - n) % 5 != 0 { return None; }
        let b = |i: usize| v[i] != 0.0;
        let eq = v[n..].chunks_exact(5).map(|c| Band { kind: match c[0] as i32 { 1 => Kind::High, 2 => Kind::Low, 3 => Kind::Cut, _ => Kind::Peak }, f: c[1].clamp(20.0, 20000.0), g: c[2].clamp(-15.0, 15.0), q: c[3].clamp(0.2, 10.0), on: c[4] != 0.0 }).collect();
        Some(Set { pre: v[1].clamp(-24.0, 30.0), cut: v[2].clamp(20.0, 300.0), clean: b(3), vad: v[4].clamp(0.0, 0.99), hold: v[5].clamp(0.0, 100.0), back: v[6].clamp(0.0, 10.0), gate: b(7), line: v[8].clamp(-90.0, -20.0), down: v[9].clamp(-60.0, 0.0), even: b(10), over: v[11].clamp(-60.0, 0.0), ratio: v[12].clamp(1.0, 20.0), up: v[13].clamp(-20.0, 24.0), limit: b(14), loud: n == 15 || b(15), soft: if n == 15 { 0.0 } else { v[16].clamp(-40.0, 0.0) }, ess: if n < 20 { MORE.0 } else { v[17].clamp(0.0, 1.0) }, att: if n < 20 { MORE.1 } else { v[18].clamp(1.0, 100.0) }, rel: if n < 20 { MORE.2 } else { v[19].clamp(20.0, 1000.0) }, eq })
    }
}

/// ess, att and rel of a filter that says nothing about them
pub const MORE: (f32, f32, f32) = (0.0, 3.0, 250.0);
/// For the engine in Windows' sound. An older one there reads the first line and leaves the second alone, instead of losing the whole filter
#[allow(dead_code)]
impl Set {
    pub fn words(&self) -> String {
        let old = Set { ess: MORE.0, att: MORE.1, rel: MORE.2, ..self.clone() }.save();
        if (self.ess, self.att, self.rel) == MORE { format!("Voice: {old}\r\n") } else { format!("Voice: {old}\r\nMore: {} {} {}\r\n", self.ess, self.att, self.rel) }
    }
    pub fn from_words(t: &str) -> Option<Set> {
        let at = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(k)).map(str::trim);
        let s = Set::read(at("Voice:")?)?;
        let v: Vec<f32> = at("More:").map_or(vec![], |m| m.split(' ').filter_map(|x| x.parse().ok()).filter(|x: &f32| x.is_finite()).collect());
        Some(if let [ess, att, rel] = v[..] { Set { ess: ess.clamp(0.0, 1.0), att: att.clamp(1.0, 100.0), rel: rel.clamp(20.0, 1000.0), ..s } } else { s })
    }
}

// ---------------------------------------------------------------- equalizer
#[derive(Clone, Copy)]
pub struct Biquad { b: [f32; 3], a: [f32; 2], z: [f32; 2] }
impl Biquad {
    pub fn new(e: &Band) -> Biquad {
        let w = 2.0 * PI * (e.f / RATE).clamp(1e-4, 0.49);
        let (a, al, c) = (10f32.powf(e.g / 40.0), w.sin() / (2.0 * e.q), w.cos());
        let r = 2.0 * a.sqrt() * al;
        let (b, q) = match e.kind {
            Kind::Peak => ([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a]),
            Kind::Cut => ([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]),
            Kind::High => ([a * ((a + 1.0) + (a - 1.0) * c + r), -2.0 * a * ((a - 1.0) + (a + 1.0) * c), a * ((a + 1.0) + (a - 1.0) * c - r)], [(a + 1.0) - (a - 1.0) * c + r, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - r]),
            Kind::Low => ([a * ((a + 1.0) - (a - 1.0) * c + r), 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - r)], [(a + 1.0) + (a - 1.0) * c + r, -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - r]),
        };
        Biquad { b: b.map(|x| x / q[0]), a: [q[1] / q[0], q[2] / q[0]], z: [0.0; 2] }
    }
    fn run(&mut self, x: &mut [f32]) {
        let (b, a, mut z) = (self.b, self.a, self.z);
        for x in x { let y = b[0] * *x + z[0]; z = [b[1] * *x - a[0] * y + z[1], b[2] * *x - a[1] * y]; *x = y }
        self.z = z;
    }
    /// How much louder this height gets, in dB
    pub fn at(&self, f: f32) -> f32 {
        let w = 2.0 * PI * f / RATE;
        let p = |c: [f32; 3]| { let (r, i) = (c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos(), c[1] * w.sin() + c[2] * (2.0 * w).sin()); r * r + i * i };
        10.0 * (p(self.b).max(1e-12) / p([1.0, self.a[0], self.a[1]]).max(1e-12)).log10()
    }
}
pub fn cuts(f: f32) -> [Band; 2] { [0.541, 1.307].map(|q| band(Kind::Cut, f, 0.0, q)) }
pub fn curve(e: &[Band]) -> Vec<Biquad> { e.iter().filter(|e| e.on).map(Biquad::new).collect() }
pub fn eq(e: &[Band], x: &mut [f32]) { for mut b in curve(e) { b.run(x) } }

// ---------------------------------------------------------------- what follows the loudness
/// Which steps of 10 ms stay: a voice, some time after it and a little before it
pub fn open(vad: &[f32], sure: f32, hold: usize, back: usize) -> Vec<bool> {
    let (mut o, mut left) = (vec![false; vad.len()], 0);
    for i in 0..vad.len() {
        if vad[i] >= sure { left = hold; for o in &mut o[i.saturating_sub(back)..=i] { *o = true } } else if left > 0 { left -= 1; o[i] = true }
    }
    o
}
struct Gate { on: f32, off: f32, dry: f32, g: f32, left: u32, is: bool, att: f32, rel: f32 }
impl Gate {
    fn new(s: &Set) -> Gate { Gate { on: amp(s.line), off: amp(s.line - 6.0), dry: amp(s.down), g: 0.0, left: 0, is: false, att: s.att, rel: s.rel } }
    fn run(&mut self, x: &mut [f32]) {
        let (up, slow, stay) = (1000.0 / (self.att * RATE), 1000.0 / (self.rel * RATE), (0.12 * RATE) as u32);
        for x in x {
            let l = x.abs();
            if l > self.on || self.is && l > self.off { self.is = true; self.left = stay } else if self.left > 0 { self.left -= 1 } else { self.is = false }
            self.g = if self.is { (self.g + up).min(1.0) } else { (self.g - slow).max(0.0) };
            *x *= self.g + self.dry;
        }
    }
}
/// Sharp S sounds softer: only while the highs are most of what is heard, and only the highs
struct Soften { k: f32, find: Biquad, h: f32, t: f32, g: f32, z: [f32; 2] }
impl Soften {
    fn new(ess: f32) -> Soften { Soften { k: ess * 0.9, find: Biquad::new(&band(Kind::Cut, 5000.0, 0.0, 0.7)), h: 0.0, t: 0.0, g: 0.0, z: [0.0; 2] } }
    fn run(&mut self, x: &mut [f32]) {
        let k = |ms: f32| 1.0 - (-1000.0 / (ms * RATE)).exp();
        let (near, up, down, low) = (k(3.0), k(1.5), k(40.0), 1.0 - (-2.0 * PI * 4000.0 / RATE).exp());
        let mut hi = [0.0f32; 64];
        for x in x.chunks_mut(64) {
            let hi = &mut hi[..x.len()];
            hi.copy_from_slice(x);
            self.find.run(hi);
            for (x, h) in x.iter_mut().zip(hi) {
                self.h += (*h * *h - self.h) * near;
                self.t += (*x * *x - self.t) * near;
                // half of the power in the highs: an S. A vowel has a hundredth there
                let want = if self.h > 1e-6 { ((self.h / self.t.max(1e-9) - 0.12) / 0.33).clamp(0.0, 1.0) * self.k } else { 0.0 };
                self.g += (want - self.g) * if want > self.g { up } else { down };
                for z in &mut self.z { *z += (*x - *z) * low; *x -= (*x - *z) * self.g }
            }
        }
    }
}
/// Louder than the line: less, by the ratio. rms, attack and release in ms, knee in dB
struct Even { over: f32, ratio: f32, rms: f32, on: f32, off: f32, knee: f32 }
struct Evener { e: Even, p: f32, l: f32, g: f32 }
impl Evener {
  fn leveler(over: f32, ratio: f32) -> Evener { Evener { e: Even { over, ratio, rms: 5.0, on: 5.0, off: 150.0, knee: 6.0 }, p: 0.0, l: 0.0, g: 1.0 } }
  fn limiter() -> Evener { Evener { e: Even { over: -3.0, ratio: 20.0, rms: 0.0, on: 1.0, off: 50.0, knee: 0.0 }, p: 0.0, l: 0.0, g: 1.0 } }
  fn run(&mut self, x: &mut [f32]) {
    let k = |ms: f32| if ms > 0.0 { (-1000.0 / (ms * RATE)).exp() } else { 0.0 };
    let e = &self.e;
    let (r, on, off, w) = (k(e.rms), k(e.on), k(e.off), e.knee);
    let (mut p, mut l, mut g) = (self.p, self.l, self.g);
    for (i, x) in x.iter_mut().enumerate() {
        let v = if e.rms > 0.0 { p = r * p + (1.0 - r) * *x * *x; p.sqrt() } else { x.abs() };
        let q = if v > l { on } else { off };
        l = q * l + (1.0 - q) * v;
        if i % 8 == 0 { // a third of a thousandth of a second is fine enough
            let d = db(l) - e.over;
            let d = if d <= -w { 0.0 } else if d < w { (d + w) * (d + w) / (4.0 * w) } else { d };
            g = amp(-d * (1.0 - 1.0 / e.ratio));
        }
        *x *= g;
    }
    (self.p, self.l, self.g) = (p, l, g);
  }
}
/// The limiter needs a moment. What is faster than it bends softly below the top instead of being cut off there
fn top(x: &mut [f32]) { const T: f32 = 0.75; for x in x { let a = x.abs(); if a > T { *x = x.signum() * (T + (0.98 - T) * ((a - T) / (0.98 - T)).tanh()) } } }
pub fn leveler(x: &mut [f32], over: f32, ratio: f32) { Evener::leveler(over, ratio).run(x) }

/// The noise remover and what watches over it. It takes long shouts and squeals for noise sometimes, as others do: where it clearly is
/// a loud voice, it may take 3 dB and no more, and the gate stays open
pub struct Cleaner { rnn: Rnn, dry: Vec<f32>, sure: [f32; 3], floor: f32, talk: f32, want: f32, under: f32, a: f32, loud: bool, soft: f32 }
impl Cleaner {
    pub fn new(loud: bool, soft: f32) -> Cleaner { Cleaner { rnn: Rnn::new(), dry: vec![0.0; 5 * FRAME], sure: [0.0; 3], floor: -60.0, talk: -30.0, want: 0.0, under: 0.0, a: 0.0, loud, soft } }
    pub fn high(&self) -> f32 { self.rnn.high() }
    /// 10 ms in, what came 20 ms ago out; and how sure it is that this one is a voice
    pub fn frame(&mut self, x: &mut [f32]) -> f32 {
        self.dry.copy_within(FRAME.., 0);
        self.dry[4 * FRAME..].copy_from_slice(x);
        self.sure = [self.sure[1], self.sure[2], self.rnn.frame(x)];
        let mut sure = self.sure[0];
        if !self.loud && self.soft == 0.0 { return sure; }
        let was = &self.dry[2 * FRAME..3 * FRAME];
        let p = |x: &[f32]| x.iter().map(|x| x * x).sum::<f32>() / FRAME as f32;
        let (pw, po) = (p(was), p(x));
        let l = 10.0 * (pw + 1e-11).log10();
        self.floor += if l > self.floor { 0.03f32.min(l - self.floor) } else { (l - self.floor) * 0.2 };
        if sure > 0.8 { self.talk += (l - self.talk) * 0.02 }
        let ramp = |x: f32, a: f32, w: f32| ((x - a) / w).clamp(0.0, 1.0);
        let mut want = 0.0;
        if self.loud {
            want = ramp(l, self.floor + 18.0, 8.0) * ramp(l, self.talk - 10.0, 6.0);
            if want > 0.0 { want *= ramp(rings(&self.dry[FRAME..4 * FRAME]), 0.5, 0.2) }
        }
        self.want += (want - self.want) * if want > self.want { 0.6 } else { 0.12 };
        let under = if sure > 0.5 || self.want > 0.5 { 1.0 } else { 0.0 };
        self.under += (under - self.under) * if under > self.under { 0.5 } else { 0.15 };
        let missing = (0.5 - po / pw.max(1e-11)).max(0.0).sqrt() * self.want;
        let a = missing.max(if self.soft < 0.0 { amp(self.soft) * self.under } else { 0.0 });
        for (i, (x, d)) in x.iter_mut().zip(was).enumerate() { *x += d * (self.a + (a - self.a) * i as f32 / FRAME as f32) }
        self.a = a;
        if self.want > 0.5 { sure = 1.0 }
        sure
    }
}
/// How much 30 ms of sound repeat themselves, 0 to 1. A voice does, also a shouting one; keys, wind and a fan do not
fn rings(x: &[f32]) -> f32 {
    let n = x.len() / 3; // 16000 Hz is enough
    let y: Vec<f32> = (0..n).map(|i| (x[i * 3] + x[i * 3 + 1] + x[i * 3 + 2]) * (PI * (i as f32 + 0.5) / n as f32).sin().powi(2)).collect();
    let all: f32 = y.iter().map(|y| y * y).sum();
    if all < 1e-9 { return 0.0; }
    (23..214).map(|k| y[k..].iter().zip(&y).map(|(a, b)| a * b).sum::<f32>()).fold(0.0, f32::max) / all
}
/// The whole filter as it works on a microphone, 10 ms after 10 ms: for the plug-in
#[allow(dead_code)]
pub struct Chain { s: Set, cut: Vec<Biquad>, clean: Cleaner, wait: std::collections::VecDeque<([f32; FRAME], bool)>, left: usize, gate: Gate, eq: Vec<Biquad>, ess: Soften, even: Evener, limit: Evener }
#[allow(dead_code)]
impl Chain {
    pub fn new(s: Set) -> Chain { Chain { cut: curve(&cuts(s.cut)), clean: Cleaner::new(s.loud, s.soft), wait: Default::default(), left: 0, gate: Gate::new(&s), eq: curve(&s.eq), ess: Soften::new(s.ess), even: Evener::leveler(s.over, s.ratio), limit: Evener::limiter(), s } }
    /// How many steps of 10 ms later it comes out
    pub fn late(&self) -> usize { if self.s.clean { 2 + self.s.back as usize } else { 0 } }
    pub fn frame(&mut self, x: &mut [f32; FRAME]) {
        let s = &self.s;
        for b in &mut self.cut { b.run(x) }
        let k = amp(s.pre);
        for x in x.iter_mut() { *x *= k }
        if s.clean {
            let v = self.clean.frame(x);
            self.wait.push_back((*x, false));
            if v >= s.vad { self.left = s.hold as usize; for w in &mut self.wait { w.1 = true } } else if self.left > 0 { self.left -= 1; self.wait.back_mut().unwrap().1 = true }
            *x = if self.wait.len() > s.back as usize { let (y, open) = self.wait.pop_front().unwrap(); if open { y } else { [0.0; FRAME] } } else { [0.0; FRAME] };
        }
        if s.gate { self.gate.run(x) }
        for b in &mut self.eq { b.run(x) }
        if s.ess > 0.0 { self.ess.run(x) }
        if s.even { self.even.run(x) }
        if s.up != 0.0 { let k = amp(s.up); for x in x.iter_mut() { *x *= k } }
        if s.limit { self.limit.run(x); top(x) }
    }
}

/// What the noise remover makes of it: the sound, 20 ms late put right, how sure it was of a voice, how high the voice is
#[derive(Clone)]
pub struct Clean { pub x: Vec<f32>, pub vad: Vec<f32>, pub high: Vec<f32> }
pub fn clean(x: &[f32], loud: bool, soft: f32) -> Clean {
    let (mut r, n) = (Cleaner::new(loud, soft), x.len() / FRAME);
    let mut o = Clean { x: Vec::with_capacity(x.len()), vad: vec![], high: vec![] };
    for i in 0..n + 2 {
        let mut f = [0.0; FRAME];
        if i < n { f.copy_from_slice(&x[i * FRAME..(i + 1) * FRAME]) }
        let v = r.frame(&mut f);
        if i < n { o.high.push(r.high()) }
        if i >= 2 { o.x.extend(f); o.vad.push(v) }
    }
    o
}
/// Loudness first, no rumble: this is what the noise remover gets
pub fn first(s: &Set, x: &[f32]) -> Vec<f32> { let mut y = x.to_vec(); eq(&cuts(s.cut), &mut y); let k = amp(s.pre); for y in &mut y { *y *= k } y }
/// All that comes after the noise remover
pub fn rest(s: &Set, c: &Clean) -> Vec<f32> {
    let mut y = c.x.clone();
    if s.clean { for (y, o) in y.chunks_mut(FRAME).zip(open(&c.vad, s.vad, s.hold as usize, s.back as usize)) { if !o { y.fill(0.0) } } }
    if s.gate { Gate::new(s).run(&mut y) }
    eq(&s.eq, &mut y);
    if s.ess > 0.0 { Soften::new(s.ess).run(&mut y) }
    if s.even { leveler(&mut y, s.over, s.ratio) }
    if s.up != 0.0 { let k = amp(s.up); for y in &mut y { *y *= k } }
    if s.limit { Evener::limiter().run(&mut y); top(&mut y) }
    y
}
pub fn run(s: &Set, x: &[f32]) -> Vec<f32> {
    let y = first(s, x);
    if s.clean { rest(s, &clean(&y, s.loud, s.soft)) } else { rest(s, &Clean { vad: vec![], high: vec![], x: y }) }
}

/// To 48000 Hz from any other, clean above and below
pub fn to48(x: &[f32], rate: u32) -> Vec<f32> {
    if rate == 48000 || rate == 0 || x.is_empty() { return x.to_vec(); }
    let step = rate as f64 / 48000.0;
    let (c, half) = ((1.0 / step).min(1.0) as f32 * 0.96, 24.0 * step.max(1.0) as f32);
    (0..(x.len() as f64 / step) as usize).map(|i| {
        let at = i as f64 * step;
        let (a, b) = ((at - half as f64).ceil().max(0.0) as usize, ((at + half as f64) as usize).min(x.len() - 1));
        (a..=b).map(|k| { let d = (k as f64 - at) as f32; let s = if d.abs() < 1e-5 { c } else { (PI * d * c).sin() / (PI * d) }; let w = (0.5 * PI * d / half).cos(); x[k] * s * w * w }).sum()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(f: f32, rate: f32, n: usize) -> Vec<f32> { (0..n).map(|i| (2.0 * PI * f * i as f32 / rate).sin() * 0.5).collect() }
    fn loud(x: &[f32]) -> f32 { db((x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt()) }
    #[test]
    fn from_other_rates() {
        for r in [44100u32, 96000, 16000] {
            let y = to48(&tone(1000.0, r as f32, r as usize), r);
            assert!((y.len() as i32 - 48000).abs() < 3);
            let z = tone(1000.0, 48000.0, 48000);
            assert!(y[2000..40000].iter().zip(&z[2000..]).all(|(a, b)| (a - b).abs() < 0.003), "{r}");
        }
        assert!(loud(&to48(&tone(30000.0, 96000.0, 96000), 96000)[1000..40000]) < -50.0); // what 48000 cannot hold does not come back as something else
    }
    #[test]
    fn as_drawn_so_heard() {
        for e in [band(Kind::Peak, 1000.0, 6.0, 1.0), band(Kind::High, 1000.0, -5.0, 0.7), band(Kind::Low, 1000.0, 4.0, 0.7), band(Kind::Cut, 1000.0, 0.0, 0.7)] {
            for f in [200.0, 1000.0, 5000.0] {
                let x = tone(f, 48000.0, 48000);
                let mut y = x.clone();
                eq(&[e], &mut y);
                assert!((loud(&y[9600..]) - loud(&x[9600..]) - Biquad::new(&e).at(f)).abs() < 0.1, "{e:?} {f}");
            }
        }
    }
    #[test]
    fn saved_and_read() {
        let s = Set { pre: 7.0, cut: 80.0, clean: true, vad: 0.55, hold: 40.0, back: 2.0, gate: true, line: -44.5, down: -20.0, eq: vec![band(Kind::Peak, 250.0, -1.5, 1.0), Band { on: false, ..band(Kind::High, 6000.0, 1.0, 0.7) }], even: true, over: -20.0, ratio: 2.0, up: 6.0, limit: true, loud: false, soft: -18.0, ess: 0.35, att: 10.0, rel: 190.0 };
        assert!(Set::read("1 3 65 1 0.5 28 2 0 -50 -14 1 -34 2.5 14.5 1 2 170 2 0.7 1").is_some_and(|s| s.loud && s.soft == 0.0 && s.eq.len() == 1));
        let old = Set { ess: MORE.0, att: MORE.1, rel: MORE.2, ..s.clone() };
        assert!(old.save().starts_with("2 ") && Set::read(&old.save()) == Some(old.clone()) && Set::from_words(&old.words()) == Some(old.clone()));
        assert_eq!(Set::from_words(&s.words()), Some(s.clone()));
        assert_eq!(Set::read(s.words().lines().next().unwrap().strip_prefix("Voice: ").unwrap()), Some(old)); // what an engine from before makes of it
        assert_eq!(Set::read(&s.save()), Some(s));
        for bad in ["", "1", "2 0 0", "1 a", &"1 ".repeat(200)] { assert!(Set::read(bad).is_none()) }
    }
    /// The whole way of loud voices in the folder SCREAMS: how much of them is taken away
    #[test]
    #[ignore]
    fn screams() {
        let mut l: Vec<_> = std::fs::read_dir(std::env::var("SCREAMS").unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pcm")).collect();
        l.sort();
        for p in l {
            let x: Vec<f32> = std::fs::read(&p).unwrap().chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
            let c = clean(&x, std::env::var("LOUD").is_ok(), 0.0);
            let mean = |x: &[f32]| x.chunks(FRAME).map(|c| c.iter().map(|x| x * x).sum::<f32>() / FRAME as f32).collect::<Vec<_>>();
            let (a, b) = (mean(&x), mean(&c.x));
            let top = a.iter().cloned().fold(0.0, f32::max);
            let hot: Vec<usize> = (400..a.len()).filter(|&i| a[i] > top * 0.03).collect();
            let part = |f: &dyn Fn(usize) -> bool| hot.iter().filter(|&&i| f(i)).count() as f32 * 100.0 / hot.len() as f32;
            let mut lost: Vec<f32> = hot.iter().map(|&i| 10.0 * (a[i] / b[i].max(1e-11)).log10()).collect();
            lost.sort_by(f32::total_cmp);
            print!("SCREAM {:12} remover takes {:5.1} dB (worst tenth {:5.1})  gone {:4.0} %", p.file_stem().unwrap().to_string_lossy(), lost[lost.len() / 2], lost[lost.len() * 9 / 10], part(&|i| a[i] > b[i] * 16.0));
            for (v, h) in [(0.5, 28), (0.7, 20), (0.85, 20), (0.94, 5)] { let o = open(&c.vad, v, h, 2); print!("  shut at {v}: {:3.0} %", part(&|i| !o[i])) }
            println!();
        }
    }
    /// Piece by piece is the same as all at once
    #[test]
    fn as_tried_so_used() {
        let mut seed = 1u32;
        let x: Vec<f32> = (0..96_000).map(|i| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; let t = i as f32 / RATE; let v = (1..12).map(|k| (2.0 * PI * 140.0 * k as f32 * t + (t * 30.0).sin()).sin() / k as f32).sum::<f32>(); (seed as f32 / u32::MAX as f32 - 0.5) * 0.01 + if (t * 3.0) as i32 % 2 == 0 { v * 0.1 } else { 0.0 } }).collect();
        let s = Set { pre: 3.0, cut: 80.0, clean: true, vad: 0.4, hold: 8.0, back: 2.0, gate: true, line: -40.0, down: -20.0, eq: vec![band(Kind::Peak, 300.0, -3.0, 1.0)], even: true, over: -24.0, ratio: 2.0, up: 6.0, limit: true, loud: true, soft: -20.0, ess: 0.5, att: 10.0, rel: 190.0 };
        let (all, mut c, mut o) = (run(&s, &x), Chain::new(s), vec![]);
        for f in x.chunks_exact(FRAME) { let mut f: [f32; FRAME] = f.try_into().unwrap(); c.frame(&mut f); o.extend(f) }
        let late = c.late() * FRAME;
        // the very first moment differs: there the gate has already begun to close
        assert!(all.iter().map(|x| x * x).sum::<f32>() > 10.0 && all.iter().zip(&o[late..]).skip(9600).all(|(a, b)| (a - b).abs() < 1e-4));
    }
    /// An S gets softer, a voice stays as it is, and it stays one sound at every strength
    #[test]
    fn softens_only_the_s() {
        let voice: Vec<f32> = (0..48000).map(|i| { let t = i as f32 / RATE; (1..30).map(|k| (2.0 * PI * 140.0 * k as f32 * t).sin() / k as f32).sum::<f32>() * 0.1 }).collect();
        let mut seed = 1u32;
        let mut hiss: Vec<f32> = (0..48000).map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f32 / u32::MAX as f32 - 0.5 }).collect();
        eq(&[band(Kind::Cut, 5000.0, 0.0, 0.7), band(Kind::Cut, 5000.0, 0.0, 0.7)], &mut hiss);
        let by = |x: &[f32], e: f32| { let mut y = x.to_vec(); Soften::new(e).run(&mut y); loud(&y[4800..]) - loud(&x[4800..]) };
        assert!(by(&voice, 1.0).abs() < 0.2, "{}", by(&voice, 1.0));
        let l = [0.0, 0.35, 0.7, 1.0].map(|e| by(&hiss, e));
        assert!(l[0].abs() < 0.01 && l[1] < -2.0 && l[2] < l[1] - 1.5 && l[3] < l[2] && l[3] > -20.0, "{l:?}");
    }
    #[test]
    fn stays_open_a_little() {
        let v = [0.0, 0.0, 0.0, 0.9, 0.0, 0.0, 0.0, 0.0];
        assert_eq!(open(&v, 0.5, 2, 1), [false, false, true, true, true, true, false, false]);
    }
}
