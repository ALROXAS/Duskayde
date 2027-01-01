//! One microphone: any rate, any piece, and it always gives something back. Used by the plug-in and by Duskayde Sound
use crate::dsp::{Chain, Set};
use crate::rnn::FRAME;
use std::collections::VecDeque;

// ---------------------------------------------------------------- other rates
/// From one rate to another, piece by piece
struct Rate { l: usize, m: usize, taps: usize, table: Vec<f32>, old: Vec<f32>, at: usize }
impl Rate {
    fn new(from: usize, to: usize) -> Option<Rate> {
        if from == to { return None; }
        let (mut a, mut b) = (from, to);
        while b > 0 { (a, b) = (b, a % b) }
        let (l, m) = (to / a, from / a);
        let c = (to as f64 / from as f64).min(1.0) * 0.96;
        let half = (24.0 * (from as f64 / to as f64).max(1.0)).ceil();
        let taps = 2 * half as usize;
        let pi = std::f64::consts::PI;
        let mut table = Vec::with_capacity(l * taps);
        for p in 0..l {
            let row: Vec<f64> = (0..taps).map(|k| { let d = k as f64 - (half - 1.0) - p as f64 / l as f64; let s = if d.abs() < 1e-9 { c } else { (pi * d * c).sin() / (pi * d) }; let w = (0.5 * pi * d / half).cos(); s * w * w }).collect();
            let sum: f64 = row.iter().sum();
            table.extend(row.iter().map(|x| (x / sum) as f32));
        }
        Some(Rate { l, m, taps, table, old: vec![0.0; taps - 1], at: 0 })
    }
    fn run(&mut self, x: &[f32], out: &mut VecDeque<f32>) {
        self.old.extend_from_slice(x);
        // `at` counts in parts of one sample
        while self.at / self.l + self.taps <= self.old.len() {
            let (i, p) = (self.at / self.l, self.at % self.l);
            out.push_back(self.old[i..i + self.taps].iter().zip(&self.table[p * self.taps..]).map(|(a, b)| a * b).sum());
            self.at += self.m;
        }
        let gone = (self.at / self.l).min(self.old.len());
        self.old.drain(..gone);
        self.at -= gone * self.l;
    }
}

// ---------------------------------------------------------------- one microphone
pub struct Mic { pub rate: usize, pub set: Option<Set>, pub on: Option<On> }
pub struct On { chain: Chain, down: Option<Rate>, up: Option<Rate>, ready: VecDeque<f32>, out: VecDeque<f32>, loud: [f32; 2], x: Vec<f32>, y: VecDeque<f32> }
impl Mic {
    pub fn start(&mut self) {
        self.on = self.set.clone().filter(|_| (8000..=384_000).contains(&self.rate)).map(|s| On { chain: Chain::new(s), down: Rate::new(self.rate, 48000), up: Rate::new(48000, self.rate), ready: VecDeque::new(), out: VecDeque::new(), loud: [0.0; 2], x: vec![], y: VecDeque::new() });
    }
    pub fn run(&mut self, a: &[f32], b: &[f32], out: &mut [f32]) {
        if self.on.is_none() { self.start() }
        let Some(o) = &mut self.on else { return mix(a, b, [1.0; 2], out) };
        let n = a.len();
        let fine = |v: &f32| if v.is_finite() { v.clamp(-8.0, 8.0) } else { 0.0 };
        // a microphone that is only on one side is as loud as one that is on both
        for (l, x) in o.loud.iter_mut().zip([a, b]) { let p = x.iter().map(|v| fine(v) * fine(v)).sum::<f32>() / n.max(1) as f32; *l += (p - *l) * 0.1 }
        o.x.clear();
        o.x.resize(n, 0.0);
        mix(a, b, o.loud, &mut o.x);
        for x in &mut o.x { *x = fine(x) }
        match &mut o.down { Some(r) => r.run(&o.x, &mut o.ready), None => o.ready.extend(&o.x) }
        while o.ready.len() >= FRAME {
            let mut f = [0.0; FRAME];
            for (f, x) in f.iter_mut().zip(o.ready.drain(..FRAME)) { *f = x }
            o.chain.frame(&mut f);
            match &mut o.up { Some(r) => r.run(&f, &mut o.out), None => o.out.extend(f) }
        }
        // too little is there yet: silence before it, once; from then on it is enough
        let short = n.saturating_sub(o.out.len());
        out[..short].fill(0.0);
        for (y, x) in out[short..].iter_mut().zip(o.out.drain(..n - short)) { *y = x }
        if out.iter().any(|v| !v.is_finite()) { self.on = None; mix(a, b, [1.0; 2], out) }
    }
}
pub fn mix(a: &[f32], b: &[f32], loud: [f32; 2], out: &mut [f32]) {
    let (p, q) = match loud { [l, r] if r < l * 0.01 => (1.0, 0.0), [l, r] if l < r * 0.01 => (0.0, 1.0), _ => (0.5, 0.5) };
    for ((o, a), b) in out.iter_mut().zip(a).zip(b) { *o = a * p + b * q }
}

/// Numbers next to nothing are nothing: they would only cost time
#[allow(deprecated)]
pub unsafe fn round_small() -> u32 { let w = std::arch::x86_64::_mm_getcsr(); std::arch::x86_64::_mm_setcsr(w | 0x8040); w }
#[allow(deprecated)]
pub unsafe fn as_before(w: u32) { std::arch::x86_64::_mm_setcsr(w) }

