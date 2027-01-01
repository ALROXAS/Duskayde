//! Takes the noise out of a voice. This is RNNoise 0.2 written again in Rust, with its trained numbers in noise.bin.
//! Copyright (c) 2017 Mozilla, (c) 2024 Amazon, (c) 2007-2017 Jean-Marc Valin, (c) 2005-2017 Xiph.Org Foundation, (c) 2003-2004 Mark Borgerding. BSD licence: noise-licence.txt
use std::{f32::consts::PI, sync::OnceLock};

/// Its licence goes wherever the program goes
#[used]
static LICENCE: &[u8] = include_bytes!("noise-licence.txt");
pub const FRAME: usize = 480; // 10 ms at 48000 Hz
const WIN: usize = 960;
const FREQ: usize = 481;
const BANDS: usize = 32;
const SEES: usize = 2 * BANDS + 1;
const PMAX: usize = 768;
const PMIN: usize = 60;
const PBUF: usize = PMAX + WIN;
const EDGE: [usize; BANDS + 2] = [0, 2, 4, 6, 8, 10, 12, 15, 18, 21, 24, 28, 32, 36, 41, 47, 53, 60, 68, 77, 87, 98, 110, 124, 140, 157, 176, 198, 223, 251, 282, 317, 356, 400];
type C = (f32, f32);

// ---------------------------------------------------------------- the trained part
struct Layer { idx: Vec<u16>, w: Vec<i8>, scale: Vec<f32>, bias: Vec<f32>, diag: Vec<f32> }
struct Net { c1w: Vec<f32>, c1b: Vec<f32>, c2: Layer, gru: [[Layer; 2]; 3], ow: Vec<f32>, ob: Vec<f32>, vw: Vec<f32>, vb: Vec<f32>, fast: bool }
const N: usize = 384; // of each layer
fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(|| {
        let (d, at) = (crate::noise(), std::cell::Cell::new(0));
        let take = |n: usize| { let a = at.get(); at.set(a + n); &d[a..a + n] };
        let fl = |n: usize| take(n * 4).chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<f32>>();
        let num = || u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
        let layer = |rows: usize, diag: bool| {
            let (w, i) = (num(), num());
            let mut idx: Vec<u16> = take(i * 2).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            if idx.is_empty() { for _ in 0..rows / 8 { idx.push(N as u16 / 4); idx.extend((0..N as u16).step_by(4)) } }
            Layer { idx, w: take(w).iter().map(|x| *x as i8).collect(), scale: fl(rows), bias: fl(rows), diag: if diag { fl(rows) } else { vec![] } }
        };
        let (c1w, c1b, c2) = (fl(3 * SEES * 128), fl(128), layer(N, false));
        let gru = std::array::from_fn(|_| [layer(3 * N, false), layer(3 * N, true)]);
        Net { c1w, c1b, c2, gru, ow: fl(N * BANDS), ob: fl(BANDS), vw: fl(N), vb: fl(1), fast: std::is_x86_feature_detected!("avx2") }
    })
}
fn tanh(x: f32) -> f32 { let q = x * x; ((0.60863042 * q + 96.39235687) * q + 952.52801514) * x / ((11.88600922 * q + 413.36801147) * q + 952.72399902) }
fn tansig(x: f32) -> f32 { tanh(x).clamp(-1.0, 1.0) }
fn sigmoid(x: f32) -> f32 { 0.5 + 0.5 * tansig(0.5 * x) }
fn add(sum: &mut [f32], w: &[f32], x: &[f32]) { let n = sum.len(); for (j, x) in x.iter().enumerate() { for (s, w) in sum.iter_mut().zip(&w[j * n..(j + 1) * n]) { *s += w * x } } }
/// Eight rows by four columns at a time, only where there is something
fn sums(l: &Layer, x: &[u8], out: &mut [i32]) {
    let (mut i, mut w) = (0, 0);
    for o in out.chunks_exact_mut(8) {
        let n = l.idx[i] as usize;
        for p in &l.idx[i + 1..=i + n] {
            let x = &x[*p as usize..*p as usize + 4];
            for (r, o) in o.iter_mut().enumerate() { *o += (0..4).map(|c| l.w[w + r * 4 + c] as i32 * x[c] as i32).sum::<i32>() }
            w += 32;
        }
        i += n + 1;
    }
}
#[target_feature(enable = "avx2")]
unsafe fn sums_fast(l: &Layer, x: &[u8], out: &mut [i32]) {
    use std::arch::x86_64::*;
    let (mut i, mut w) = (0, l.w.as_ptr());
    let zero = _mm256_setzero_si256();
    for o in out.chunks_exact_mut(8) {
        let n = l.idx[i] as usize;
        let (mut a, mut b) = (zero, zero);
        for p in &l.idx[i + 1..=i + n] {
            let x = &x[*p as usize..*p as usize + 4];
            let x = _mm256_cvtepu8_epi16(_mm_set1_epi32(i32::from_le_bytes([x[0], x[1], x[2], x[3]])));
            a = _mm256_add_epi32(a, _mm256_madd_epi16(x, _mm256_cvtepi8_epi16(_mm_loadu_si128(w as *const _))));
            b = _mm256_add_epi32(b, _mm256_madd_epi16(x, _mm256_cvtepi8_epi16(_mm_loadu_si128(w.add(16) as *const _))));
            w = w.add(32);
        }
        let s = _mm256_permutevar8x32_epi32(_mm256_hadd_epi32(a, b), _mm256_set_epi32(7, 6, 3, 2, 5, 4, 1, 0));
        _mm256_storeu_si256(o.as_mut_ptr() as *mut _, s);
        i += n + 1;
    }
}
fn linear(l: &Layer, x: &[f32], fast: bool) -> Vec<f32> {
    let mut s = vec![0i32; l.bias.len()];
    let q: Vec<u8> = x.iter().map(|x| (127.0 + (0.5 + 127.0 * x).floor()) as u8).collect();
    if fast { unsafe { sums_fast(l, &q, &mut s) } } else { sums(l, &q, &mut s) }
    let mut o: Vec<f32> = (0..s.len()).map(|i| s[i] as f32 * l.scale[i] + l.bias[i]).collect();
    if !l.diag.is_empty() { for (o, d) in o.chunks_exact_mut(N).zip(l.diag.chunks_exact(N)) { for i in 0..N { o[i] += d[i] * x[i] } } }
    o
}
fn gru(g: &[Layer; 2], st: &mut [f32], x: &[f32], fast: bool) {
    let (a, b) = (linear(&g[0], x, fast), linear(&g[1], st, fast));
    for i in 0..N {
        let (z, r) = (sigmoid(a[i] + b[i]), sigmoid(a[N + i] + b[N + i]));
        st[i] = z * st[i] + (1.0 - z) * tansig(a[2 * N + i] + b[2 * N + i] * r);
    }
}

// ---------------------------------------------------------------- 960 points: 4 x 4 x 4 x 3 x 5
struct Fft { tw: Vec<C> }
fn fft_new() -> &'static Fft { static F: OnceLock<Fft> = OnceLock::new(); F.get_or_init(|| Fft { tw: (0..WIN).map(|i| { let a = -2.0 * std::f64::consts::PI * i as f64 / WIN as f64; (a.cos() as f32, a.sin() as f32) }).collect() }) }
fn mul(a: C, b: C) -> C { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
fn part(f: &Fft, x: &[C], out: &mut [C], step: usize) {
    let n = out.len();
    if n == 1 { out[0] = x[0]; return; }
    let r = if n % 4 == 0 { 4 } else if n % 3 == 0 { 3 } else { 5 };
    let m = n / r;
    for q in 0..r { part(f, &x[q * step..], &mut out[q * m..(q + 1) * m], step * r) }
    let mut t = [(0.0f32, 0.0f32); 5];
    for k in 0..m {
        for (q, t) in t.iter_mut().enumerate().take(r) { *t = mul(out[q * m + k], f.tw[q * k * step % WIN]) }
        if r == 4 {
            let (a, b, c, d) = ((t[0].0 + t[2].0, t[0].1 + t[2].1), (t[0].0 - t[2].0, t[0].1 - t[2].1), (t[1].0 + t[3].0, t[1].1 + t[3].1), (t[1].0 - t[3].0, t[1].1 - t[3].1));
            out[k] = (a.0 + c.0, a.1 + c.1);
            out[k + m] = (b.0 + d.1, b.1 - d.0);
            out[k + 2 * m] = (a.0 - c.0, a.1 - c.1);
            out[k + 3 * m] = (b.0 - d.1, b.1 + d.0);
        } else {
            for p in 0..r {
                let mut s = t[0];
                for (q, t) in t.iter().enumerate().take(r).skip(1) { let v = mul(*t, f.tw[p * q * (WIN / r) % WIN]); s = (s.0 + v.0, s.1 + v.1) }
                out[k + p * m] = s;
            }
        }
    }
}
/// Of real numbers, windowed: the lower half
pub fn spectrum(x: &[f32; WIN]) -> Vec<C> {
    let v: Vec<C> = x.iter().map(|x| (*x, 0.0)).collect();
    let mut o = vec![(0.0, 0.0); WIN];
    part(fft_new(), &v, &mut o, 1);
    o.truncate(FREQ);
    for c in &mut o { c.0 /= WIN as f32; c.1 /= WIN as f32 }
    o
}
fn back(x: &[C]) -> [f32; WIN] {
    let mut v = x.to_vec();
    for i in FREQ..WIN { let c = v[WIN - i]; v.push((c.0, -c.1)) }
    let mut o = vec![(0.0, 0.0); WIN];
    part(fft_new(), &v, &mut o, 1);
    std::array::from_fn(|i| o[(WIN - i) % WIN].0)
}
pub fn window(x: &mut [f32; WIN]) {
    static W: OnceLock<Vec<f32>> = OnceLock::new();
    let w = W.get_or_init(|| (0..FRAME).map(|i| { let s = (0.5 * PI * (i as f32 + 0.5) / FRAME as f32).sin(); (0.5 * PI * s * s).sin() }).collect());
    for i in 0..FRAME { x[i] *= w[i]; x[WIN - 1 - i] *= w[i] }
}

// ---------------------------------------------------------------- bands
fn bands(f: impl Fn(usize) -> f32) -> [f32; BANDS] {
    let mut s = [0.0; BANDS + 2];
    for i in 0..=BANDS {
        let n = EDGE[i + 1] - EDGE[i];
        for j in 0..n { let (q, v) = (j as f32 / n as f32, f(EDGE[i] + j)); s[i] += (1.0 - q) * v; s[i + 1] += q * v }
    }
    s[1] = (s[0] + s[1]) * 2.0 / 3.0;
    s[BANDS] = (s[BANDS] + s[BANDS + 1]) * 2.0 / 3.0;
    std::array::from_fn(|i| s[i + 1])
}
fn energy(x: &[C]) -> [f32; BANDS] { bands(|i| x[i].0 * x[i].0 + x[i].1 * x[i].1) }
fn spread(g: &[f32; BANDS]) -> [f32; FREQ] {
    let mut o = [0.0; FREQ];
    for i in 1..BANDS { let n = EDGE[i + 1] - EDGE[i]; for j in 0..n { let q = j as f32 / n as f32; o[EDGE[i] + j] = (1.0 - q) * g[i - 1] + q * g[i] } }
    o[..EDGE[1]].fill(g[0]);
    o[EDGE[BANDS]..EDGE[BANDS + 1]].fill(g[BANDS - 1]);
    o
}
fn dct(x: &[f32; BANDS]) -> [f32; BANDS] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    let t = T.get_or_init(|| (0..BANDS * BANDS).map(|k| { let (i, j) = (k / BANDS, k % BANDS); let c = ((i as f32 + 0.5) * j as f32 * PI / BANDS as f32).cos(); if j == 0 { c * 0.5f32.sqrt() } else { c } }).collect());
    std::array::from_fn(|i| (0..BANDS).map(|j| x[j] * t[j * BANDS + i]).sum::<f32>() * (2.0f32 / 22.0).sqrt())
}

// ---------------------------------------------------------------- how high the voice is
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (mut s, n) = ([0.0f32; 8], a.len().min(b.len()));
    let (a, b) = (&a[..n], &b[..n]);
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) { for k in 0..8 { s[k] += x[k] * y[k] } }
    s.iter().sum::<f32>() + a.chunks_exact(8).remainder().iter().zip(b.chunks_exact(8).remainder()).map(|(x, y)| x * y).sum::<f32>()
}
fn halved(x: &[f32]) -> Vec<f32> {
    let n = x.len() / 2;
    let mut l: Vec<f32> = (0..n).map(|i| if i == 0 { 0.5 * (0.5 * x[1] + x[0]) } else { 0.5 * (0.5 * (x[2 * i - 1] + x[2 * i + 1]) + x[2 * i]) }).collect();
    let mut ac: [f32; 5] = std::array::from_fn(|k| dot(&l[k..], &l[..n - k]));
    ac[0] *= 1.0001;
    for (i, a) in ac.iter_mut().enumerate().skip(1) { *a -= *a * (0.008 * i as f32) * (0.008 * i as f32) }
    let mut p = [0.0f32; 4];
    let mut e = ac[0];
    if ac[0] != 0.0 {
        for i in 0..4 {
            let r = -((0..i).map(|j| p[j] * ac[i - j]).sum::<f32>() + ac[i + 1]) / e;
            p[i] = r;
            for j in 0..i.div_ceil(2) { let (a, b) = (p[j], p[i - 1 - j]); p[j] = a + r * b; p[i - 1 - j] = b + r * a }
            e -= r * r * e;
            if e < 0.001 * ac[0] { break; }
        }
    }
    let mut t = 1.0;
    for p in &mut p { t *= 0.9; *p *= t }
    let q = [p[0] + 0.8, p[1] + 0.8 * p[0], p[2] + 0.8 * p[1], p[3] + 0.8 * p[2], 0.8 * p[3]];
    let mut m = [0.0f32; 5];
    for x in &mut l { let y = *x + (0..5).map(|k| q[k] * m[k]).sum::<f32>(); m = [*x, m[0], m[1], m[2], m[3]]; *x = y }
    l
}
fn best(xc: &[f32], y: &[f32], len: usize) -> [usize; 2] {
    let (mut s, mut num, mut den, mut p) = (1.0 + dot(&y[..len], &y[..len]), [-1.0f32; 2], [0.0f32; 2], [0usize, 1]);
    for (i, x) in xc.iter().enumerate() {
        if *x > 0.0 {
            let q = x * 1e-12;
            let n = q * q;
            if n * den[1] > num[1] * s {
                if n * den[0] > num[0] * s { (num[1], den[1], p[1]) = (num[0], den[0], p[0]); (num[0], den[0], p[0]) = (n, s, i) } else { (num[1], den[1], p[1]) = (n, s, i) }
            }
        }
        if i + len < y.len() { s += y[i + len] * y[i + len] - y[i] * y[i] }
        s = s.max(1.0);
    }
    p
}
fn search(x: &[f32], y: &[f32], len: usize, max: usize) -> usize {
    let x4: Vec<f32> = (0..len / 4).map(|j| x[2 * j]).collect();
    let y4: Vec<f32> = (0..(len + max) / 4).map(|j| y[2 * j]).collect();
    let c: Vec<f32> = (0..max / 4).map(|i| dot(&x4, &y4[i..])).collect();
    let b = best(&c, &y4, len / 4);
    let near = |i: usize, b: usize| (i as i32 - 2 * b as i32).abs() <= 2;
    let c: Vec<f32> = (0..max / 2).map(|i| if near(i, b[0]) || near(i, b[1]) { dot(&x[..len / 2], &y[i..]).max(-1.0) } else { 0.0 }).collect();
    let p = best(&c, y, len / 2)[0];
    let o = if p > 0 && p < max / 2 - 1 { let (a, b, c) = (c[p - 1], c[p], c[p + 1]); if c - a > 0.7 * (b - a) { 1 } else if a - c > 0.7 * (b - c) { -1 } else { 0 } } else { 0 };
    (2 * p as i32 - o).max(0) as usize
}
/// Not one voice twice as high or low as it is
fn single(x: &[f32], t0: usize, last: usize, gain: f32) -> (usize, f32) {
    let (max, min, n, last) = (PMAX / 2, PMIN / 2, WIN / 2, last as i32 / 2);
    let t0 = (t0 / 2).min(max - 1);
    let at = |t: usize| dot(&x[max..max + n], &x[max - t..max - t + n]);
    let (xx, xy) = (at(0), at(t0));
    let mut yl = vec![xx; max + 1];
    let mut yy = xx;
    for i in 1..=max { yy += x[max - i] * x[max - i] - x[max + n - i] * x[max + n - i]; yl[i] = yy.max(0.0) }
    let g_of = |xy: f32, yy: f32| xy / (1.0 + xx * yy).sqrt();
    let (mut bxy, mut byy, g0) = (xy, yl[t0], g_of(xy, yl[t0]));
    let (mut t, mut g) = (t0, g0);
    const CHECK: [usize; 16] = [0, 0, 3, 2, 3, 2, 5, 2, 3, 2, 3, 2, 5, 2, 3, 2];
    for k in 2..=15 {
        let t1 = (2 * t0 + k) / (2 * k);
        if t1 < min { break; }
        let t2 = if k == 2 { if t1 + t0 > max { t0 } else { t0 + t1 } } else { (2 * CHECK[k] * t0 + k) / (2 * k) };
        let (xy, yy) = (0.5 * (at(t1) + at(t2)), 0.5 * (yl[t1] + yl[t2]));
        let g1 = g_of(xy, yy);
        let d = (t1 as i32 - last).abs();
        let cont = if d <= 1 { gain } else if d <= 2 && 5 * k * k < t0 { 0.5 * gain } else { 0.0 };
        let th = if t1 < 3 * min { (0.85 * g0 - cont).max(0.4) } else { (0.7 * g0 - cont).max(0.3) };
        if g1 > th { (bxy, byy, t, g) = (xy, yy, t1, g1) }
    }
    let bxy = bxy.max(0.0);
    let pg = if byy <= bxy { 1.0 } else { bxy / (byy + 1.0) };
    let c = [at(t.saturating_sub(1)), at(t), at(t + 1)];
    let o = if c[2] - c[0] > 0.7 * (c[1] - c[0]) { 1 } else if c[0] - c[2] > 0.7 * (c[1] - c[2]) { -1 } else { 0 };
    (((2 * t as i32 + o) as usize).max(PMIN), pg.min(g))
}

// ---------------------------------------------------------------- one voice
struct Past { s: Vec<C>, ps: Vec<C>, ex: [f32; BANDS], ep: [f32; BANDS], exp: [f32; BANDS] }
pub struct Rnn { before: [f32; FRAME], after: [f32; FRAME], pitch: Vec<f32>, gain: f32, period: usize, hp: [f32; 2], last: [f32; BANDS], past: Past, c1: Vec<f32>, c2: Vec<f32>, st: [Vec<f32>; 3] }
impl Rnn {
    pub fn new() -> Rnn {
        let past = Past { s: vec![(0.0, 0.0); FREQ], ps: vec![(0.0, 0.0); FREQ], ex: [0.0; BANDS], ep: [0.0; BANDS], exp: [0.0; BANDS] };
        Rnn { before: [0.0; FRAME], after: [0.0; FRAME], pitch: vec![0.0; PBUF], gain: 0.0, period: 0, hp: [0.0; 2], last: [0.0; BANDS], past, c1: vec![0.0; 3 * SEES], c2: vec![0.0; N], st: std::array::from_fn(|_| vec![0.0; N]) }
    }
    /// The height of the voice in Hz, 0 = there is none
    pub fn high(&self) -> f32 { if self.gain > 0.5 { 48000.0 / self.period as f32 } else { 0.0 } }
    /// 10 ms in (-1 to 1), 20 ms later out; and how sure it is that this is a voice, 0 to 1
    pub fn frame(&mut self, x: &mut [f32]) -> f32 {
        let mut a = [0.0f32; FRAME];
        for (a, x) in a.iter_mut().zip(x.iter()) { // no rumble
            let x = *x as f64 * 32768.0;
            let y = (x + self.hp[0] as f64) as f32;
            self.hp[0] = (self.hp[1] as f64 + (-2.0 * x + 1.99599f32 as f64 * y as f64)) as f32;
            self.hp[1] = (x - 0.99600f32 as f64 * y as f64) as f32;
            *a = y;
        }
        let mut w: [f32; WIN] = std::array::from_fn(|i| if i < FRAME { self.before[i] } else { a[i - FRAME] });
        self.before = a;
        window(&mut w);
        let s = spectrum(&w);
        let ex = energy(&s);
        self.pitch.copy_within(FRAME.., 0);
        self.pitch[PBUF - FRAME..].copy_from_slice(&a);
        let l = halved(&self.pitch);
        let p = PMAX - search(&l[PMAX / 2..], &l, WIN, PMAX - 3 * PMIN);
        (self.period, self.gain) = single(&l, p, self.period, self.gain);
        let at = PBUF - WIN - self.period;
        let mut w: [f32; WIN] = std::array::from_fn(|i| self.pitch[at + i]);
        window(&mut w);
        let ps = spectrum(&w);
        let ep = energy(&ps);
        let mut exp = bands(|i| s[i].0 * ps[i].0 + s[i].1 * ps[i].1);
        for i in 0..BANDS { exp[i] /= (0.001 + ex[i] * ep[i]).sqrt() }
        let mut sure = 0.0;
        // what is played now is what came one step ago: the net has heard a little further
        let old = std::mem::replace(&mut self.past, Past { s, ps, ex, ep, exp });
        let mut s = old.s;
        if ex.iter().sum::<f32>() >= 0.04 {
            let mut f = [0.0f32; SEES];
            let (mut top, mut fol) = (-2.0f32, -2.0f32);
            let ly: [f32; BANDS] = std::array::from_fn(|i| { let v = (0.01 + ex[i]).log10().max(fol - 1.5).max(top - 7.0); top = top.max(v); fol = (fol - 1.5).max(v); v });
            f[..BANDS].copy_from_slice(&dct(&ly));
            f[0] -= 12.0;
            f[1] -= 4.0;
            f[BANDS..2 * BANDS].copy_from_slice(&dct(&exp));
            f[2 * BANDS] = 0.01 * (self.period as f32 - 300.0);
            let n = net();
            self.c1.copy_within(SEES.., 0);
            self.c1[2 * SEES..].copy_from_slice(&f);
            let mut a = n.c1b.clone();
            add(&mut a, &n.c1w, &self.c1);
            self.c2.copy_within(128.., 0);
            for (c, a) in self.c2[N - 128..].iter_mut().zip(&a) { *c = tansig(*a) }
            let mut x = linear(&n.c2, &self.c2, n.fast);
            for x in &mut x { *x = tansig(*x) }
            for (g, st) in n.gru.iter().zip(&mut self.st) { gru(g, st, &x, n.fast); x.copy_from_slice(st) }
            let (mut o, mut v) = (n.ob.clone(), n.vb.clone());
            add(&mut o, &n.ow, &x);
            add(&mut v, &n.vw, &x);
            sure = sigmoid(v[0]);
            let mut g: [f32; BANDS] = std::array::from_fn(|i| sigmoid(o[i]));
            // the tone of the voice is made clearer between its harmonics
            let r = spread(&std::array::from_fn(|i| { let (e, g2) = (old.exp[i] * old.exp[i], g[i] * g[i]); (if old.exp[i] > g[i] { 1.0 } else { (e * (1.0 - g2) / (0.001 + g2 * (1.0 - e))).clamp(0.0, 1.0).sqrt() }) * (old.ex[i] / (1e-8 + old.ep[i])).sqrt() }));
            for i in 0..FREQ { s[i].0 += r[i] * old.ps[i].0; s[i].1 += r[i] * old.ps[i].1 }
            let ne = energy(&s);
            let q = spread(&std::array::from_fn(|i| (old.ex[i] / (1e-8 + ne[i])).sqrt()));
            for i in 0..BANDS { g[i] = g[i].max(0.6 * self.last[i]) }
            self.last = g;
            let g = spread(&g);
            for i in 0..FREQ { let k = q[i] * g[i]; s[i].0 *= k; s[i].1 *= k }
        }
        let mut o = back(&s);
        window(&mut o);
        for i in 0..FRAME { x[i] = (o[i] + self.after[i]) / 32768.0 }
        self.after.copy_from_slice(&o[FRAME..]);
        sure
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let x: [f32; WIN] = std::array::from_fn(|i| ((i * i) as f32 * 0.01).sin());
        let y = back(&spectrum(&x));
        assert!(x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 1e-3));
        let s = spectrum(&std::array::from_fn(|i| (2.0 * PI * 37.0 * i as f32 / WIN as f32).cos()));
        assert!((s[37].0 - 0.5).abs() < 1e-3 && s[36].0.abs() < 1e-3);
    }
    #[test]
    fn slow_way_is_the_same() {
        let n = net();
        let x: Vec<u8> = (0..N).map(|i| (i * 37 % 255) as u8).collect();
        for l in [&n.c2, &n.gru[0][0], &n.gru[2][1]] {
            let (mut a, mut b) = (vec![0; l.bias.len()], vec![0; l.bias.len()]);
            sums(l, &x, &mut a);
            if n.fast { unsafe { sums_fast(l, &x, &mut b) }; assert!(a == b) }
        }
    }
    #[test]
    fn hiss_goes() {
        let (mut r, mut seed, mut sum) = (Rnn::new(), 1u32, 0.0);
        for k in 0..200 { let mut x: Vec<f32> = (0..FRAME).map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed as f32 / u32::MAX as f32 - 0.5) * 0.02 }).collect(); let v = r.frame(&mut x); if k > 100 { sum += x.iter().map(|x| x * x).sum::<f32>() / FRAME as f32 / 99.0; assert!(v < 0.6) } }
        assert!(sum.sqrt() < 0.0001, "{}", sum.sqrt());
    }
    /// Beside the plug-in: MICPCM = folder; writes what comes out and how sure it was
    #[test]
    #[ignore]
    fn rnn_recordings() {
        for f in std::fs::read_dir(std::env::var("MICPCM").unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pcm")) {
            let mut x: Vec<f32> = std::fs::read(&f).unwrap().chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
            let (mut r, at) = (Rnn::new(), std::time::Instant::now());
            for c in x.chunks_exact_mut(FRAME) { r.frame(c); }
            println!("{} {:?}", f.display(), at.elapsed());
            std::fs::write(f.with_extension("rnn"), x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        }
    }
}
