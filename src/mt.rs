//! A translator that runs on this PC: English to Arabic and other languages (tongues.rs), no internet, no limit.
//! The models are Helsinki-NLP's opus-mt, run by Microsoft's onnxruntime.dll. Both are files beside Duskayde, not part of it.
use std::{collections::HashMap, ffi::{c_char, c_void, CStr, CString}, path::Path, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, System::LibraryLoader::*};
use crate::{gfx::wide, tongues};

type P = *mut c_void;
/// The functions of the runtime stand in one long table; these are their places in it
mod at { pub const MESSAGE: usize = 2; pub const ENV: usize = 3; pub const SESSION: usize = 7; pub const RUN: usize = 9; pub const OPTIONS: usize = 10; pub const LEVEL: usize = 23; pub const THREADS: usize = 24;
    pub const TENSOR: usize = 49; pub const DATA: usize = 51; pub const DIMS: usize = 61; pub const DIM: usize = 62; pub const SHAPE: usize = 65; pub const MEMORY: usize = 69; pub const CONFIG: usize = 130;
    pub const FREE_ENV: usize = 92; pub const FREE_STATUS: usize = 93; pub const FREE_MEMORY: usize = 94; pub const FREE_SESSION: usize = 95; pub const FREE_VALUE: usize = 96; pub const FREE_SHAPE: usize = 99; pub const FREE_OPTIONS: usize = 100; }
const API: u32 = 32;
macro_rules! f { ($s:expr, $i:expr, ($($t:ty),*) -> $r:ty; $($a:expr),*) => { std::mem::transmute::<P, unsafe extern "system" fn($($t),*) -> $r>(*$s.api.add($i))($($a),*) }; }

struct Ort { api: *const P, dll: HMODULE, env: P, mem: P }
impl Ort {
    unsafe fn ok(&self, st: P) -> Result<(), String> {
        if st.is_null() { return Ok(()); }
        let m = CStr::from_ptr(f!(self, at::MESSAGE, (P) -> *const c_char; st)).to_string_lossy().into_owned();
        f!(self, at::FREE_STATUS, (P) -> (); st);
        Err(m)
    }
    unsafe fn open(dll: &Path) -> Result<Ort, String> {
        let h = LoadLibraryExW(wide(&dll.to_string_lossy()).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() { return Err("the runtime does not open".into()); }
        let mut o = Ort { api: null(), dll: h, env: null_mut(), mem: null_mut() };
        let Some(g) = GetProcAddress(h, c"OrtGetApiBase".as_ptr() as *const u8) else { return Err("not the runtime".into()) };
        let base = std::mem::transmute::<_, unsafe extern "system" fn() -> *const P>(g)();
        o.api = std::mem::transmute::<P, unsafe extern "system" fn(u32) -> *const P>(*base)(API);
        if o.api.is_null() { return Err("the runtime is too old".into()); }
        let mut e = null_mut();
        o.ok(f!(o, at::ENV, (i32, *const c_char, *mut P) -> P; 3, c"nd".as_ptr(), &mut e))?;
        o.env = e;
        o.ok(f!(o, at::MEMORY, (i32, i32, *mut P) -> P; 0, 0, &mut e))?;
        o.mem = e;
        Ok(o)
    }
    /// unpacked: its big table is unpacked once, when it opens, and not again for every word (three times as fast, 180 MB more)
    unsafe fn session(&self, file: &Path, threads: i32, unpacked: bool) -> Result<P, String> {
        let (mut o, mut s) = (null_mut(), null_mut());
        self.ok(f!(self, at::OPTIONS, (*mut P) -> P; &mut o))?;
        self.ok(f!(self, at::THREADS, (P, i32) -> P; o, threads))?;
        self.ok(f!(self, at::LEVEL, (P, i32) -> P; o, 99))?;
        // its threads sleep while there is nothing to do, so the game gets the processor
        self.ok(f!(self, at::CONFIG, (P, *const c_char, *const c_char) -> P; o, c"session.intra_op.allow_spinning".as_ptr(), c"0".as_ptr()))?;
        if unpacked { self.ok(f!(self, at::CONFIG, (P, *const c_char, *const c_char) -> P; o, c"session.disable_quant_qdq".as_ptr(), c"1".as_ptr()))? }
        let r = self.ok(f!(self, at::SESSION, (P, *const u16, P, *mut P) -> P; self.env, wide(&file.to_string_lossy()).as_ptr(), o, &mut s));
        f!(self, at::FREE_OPTIONS, (P) -> (); o);
        r.map(|_| s)
    }
    /// kind: 1 = f32, 7 = i64, 9 = bool. The numbers must stay where they are as long as the value lives.
    unsafe fn tensor<T>(&self, d: &[T], shape: &[i64], kind: i32) -> Result<Val<'_>, String> {
        let mut v = null_mut();
        self.ok(f!(self, at::TENSOR, (P, *const c_void, usize, *const i64, usize, i32, *mut P) -> P; self.mem, d.as_ptr() as _, size_of_val(d), shape.as_ptr(), shape.len(), kind, &mut v))?;
        Ok(Val(self, v))
    }
    unsafe fn run(&self, s: P, ins: &[(&CStr, &Val)], outs: &[CString]) -> Result<Vec<Val<'_>>, String> {
        let (n, v): (Vec<_>, Vec<_>) = ins.iter().map(|x| (x.0.as_ptr(), x.1.1)).unzip();
        let on: Vec<_> = outs.iter().map(|x| x.as_ptr()).collect();
        let mut o = vec![null_mut(); outs.len()];
        self.ok(f!(self, at::RUN, (P, P, *const *const c_char, *const P, usize, *const *const c_char, usize, *mut P) -> P; s, null_mut(), n.as_ptr(), v.as_ptr(), n.len(), on.as_ptr(), on.len(), o.as_mut_ptr()))?;
        Ok(o.into_iter().map(|p| Val(self, p)).collect())
    }
}
struct Val<'a>(&'a Ort, P);
impl Val<'_> {
    unsafe fn get(&self) -> Result<(Vec<i64>, &[f32]), String> {
        let (o, mut t, mut n, mut d) = (self.0, null_mut(), 0usize, null_mut::<f32>());
        o.ok(f!(o, at::SHAPE, (P, *mut P) -> P; self.1, &mut t))?;
        o.ok(f!(o, at::DIMS, (P, *mut usize) -> P; t, &mut n))?;
        let mut s = vec![0i64; n];
        o.ok(f!(o, at::DIM, (P, *mut i64, usize) -> P; t, s.as_mut_ptr(), n))?;
        f!(o, at::FREE_SHAPE, (P) -> (); t);
        o.ok(f!(o, at::DATA, (P, *mut *mut f32) -> P; self.1, &mut d))?;
        let len = s.iter().product::<i64>() as usize;
        Ok((s, if len == 0 { &[] } else { std::slice::from_raw_parts(d, len) }))
    }
}
impl Drop for Val<'_> { fn drop(&mut self) { if !self.1.is_null() { unsafe { f!(self.0, at::FREE_VALUE, (P) -> (); self.1) } } } }
impl Drop for Ort { fn drop(&mut self) { unsafe {
    if !self.mem.is_null() { f!(self, at::FREE_MEMORY, (P) -> (); self.mem) }
    if !self.env.is_null() { f!(self, at::FREE_ENV, (P) -> (); self.env) }
    let _ = self.dll; // stays loaded: its threads may still be on their way out
} } }

// ---------------------------------------------------------------- words to numbers
/// The pieces of source.spm with how likely each is
fn pieces(d: &[u8]) -> HashMap<String, f32> {
    fn num(d: &[u8], i: &mut usize) -> Option<u64> { let (mut v, mut s) = (0u64, 0); loop { let b = *d.get(*i)?; *i += 1; v |= ((b & 127) as u64) << s; if b < 128 { return Some(v); } s += 7; if s > 63 { return None; } } }
    /// one field: number, its bytes
    fn field<'a>(d: &'a [u8], i: &mut usize) -> Option<(u64, &'a [u8])> {
        let k = num(d, i)?;
        let n = match k & 7 { 0 => { let a = *i; num(d, i)?; return Some((k >> 3, &d[a..*i])) } 1 => 8, 5 => 4, 2 => num(d, i)? as usize, _ => return None };
        let r = d.get(*i..i.checked_add(n)?)?;
        *i += n;
        Some((k >> 3, r))
    }
    let (mut m, mut i) = (HashMap::new(), 0);
    while let Some((k, v)) = field(d, &mut i) {
        if k != 1 { continue; }
        let (mut j, mut s, mut p, mut kind) = (0, String::new(), 0f32, 1u8);
        while let Some((k, v)) = field(v, &mut j) { match k { 1 => s = String::from_utf8_lossy(v).into(), 2 => p = v.try_into().map_or(0.0, f32::from_le_bytes), 3 => kind = v[0], _ => {} } }
        if kind == 1 { m.insert(s, p); }
    }
    m
}
/// The most likely way to cut a text into pieces
fn cut(t: &str, m: &HashMap<String, f32>, longest: usize) -> Vec<String> {
    let c: Vec<char> = std::iter::once('\u{2581}').chain(t.split_whitespace().collect::<Vec<_>>().join("\u{2581}").chars()).collect();
    let mut best = vec![(f32::MIN, 0usize); c.len() + 1];
    best[0].0 = 0.0;
    for a in 0..c.len() {
        let mut s = String::new();
        for b in a..c.len().min(a + longest) {
            s.push(c[b]);
            let p = match m.get(&s) { Some(p) => *p, None if b == a => -30.0, _ => continue };
            if best[a].0 + p > best[b + 1].0 { best[b + 1] = (best[a].0 + p, a) }
        }
    }
    let (mut l, mut e) = (vec![], c.len());
    while e > 0 { l.push(c[best[e].1..e].iter().collect()); e = best[e].1 }
    l.reverse();
    l
}

pub fn sentences(t: &str) -> Vec<&str> {
    let (mut l, mut a) = (vec![], 0);
    let b = t.as_bytes();
    for i in 0..b.len() {
        if !(b[i] == b' ' && i > a && matches!(b[i - 1], b'.' | b'!' | b'?')) || !t[i..].trim_start().starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || matches!(c, '"' | '\'')) { continue; }
        let word = t[a..i - 1].rsplit(' ').next().unwrap_or("");
        if b[i - 1] == b'.' && (matches!(word, "Mr" | "Ms" | "Mrs" | "Dr" | "St" | "Prof" | "Sgt" | "Capt" | "Lt" | "vs" | "No") || word.len() == 1) { continue; }
        l.push(t[a..i].trim());
        a = i + 1;
    }
    l.push(t[a..].trim());
    l.retain(|x| !x.is_empty());
    l
}

/// ln of the sum of e^x over all words, eight at a time
fn weight(q: &[f32]) -> f32 {
    let mut m = [f32::MIN; 8];
    for c in q.chunks(8) { for (m, x) in m.iter_mut().zip(c) { *m = if *x > *m { *x } else { *m } } }
    let top = m.iter().cloned().fold(f32::MIN, f32::max);
    let one = |x: f32| { // e^x for x <= 0: 2^whole * 2^part
        let y = (x - top).max(-80.0) * std::f32::consts::LOG2_E + 127.0;
        let n = unsafe { y.to_int_unchecked::<i32>() }; // 11 to 127
        let f = (y - n as f32) * std::f32::consts::LN_2;
        f32::from_bits((n as u32) << 23) * (1.0 + f * (1.0 + f * (0.5 + f * (1.0 / 6.0 + f * (1.0 / 24.0 + f * (1.0 / 120.0 + f * (1.0 / 720.0)))))))
    };
    let mut s = [0f32; 8];
    let c = q.chunks_exact(8);
    let rest: f32 = c.remainder().iter().map(|x| one(*x)).sum();
    for c in c { let c: &[f32; 8] = c.try_into().unwrap(); for i in 0..8 { s[i] += one(c[i]) } }
    (s.iter().sum::<f32>() + rest).ln() + top
}

// ---------------------------------------------------------------- the translator
const LAYERS: usize = 6;
const HEADS: i64 = 8;
const SIZE: i64 = 64;
const END: i64 = 0;
const UNKNOWN: i64 = 1;
pub struct Mt { enc: P, dec: P, ort: Ort, pieces: HashMap<String, f32>, longest: usize, ids: HashMap<String, i64>, words: Vec<String>, pub tongue: usize, token: Option<i64>, pad: i64, past: Vec<CString>, outs: Vec<CString> }
unsafe impl Send for Mt {}
impl Drop for Mt { fn drop(&mut self) { unsafe { for s in [self.enc, self.dec] { if !s.is_null() { f!(self.ort, at::FREE_SESSION, (P) -> (); s) } } } } }

impl Mt {
    /// The folder with the runtime, and which language
    pub fn open(root: &Path, tongue: usize, threads: i32) -> Result<Mt, String> {
        let dir = &tongues::dir(root, tongue);
        let read = |n: &str| std::fs::read(dir.join(n)).map_err(|_| format!("{n} is missing"));
        let (spm, v) = (pieces(&read("source.spm")?), read("vocab.json")?);
        let v = crate::json::json(&String::from_utf8_lossy(&v));
        let ids: HashMap<String, i64> = v.obj().iter().map(|(k, x)| (k.clone(), x.num() as i64)).collect();
        let mut words = vec![String::new(); ids.len()];
        for (k, i) in &ids { if let Some(w) = words.get_mut(*i as usize) { *w = k.clone() } }
        let t = tongues::ALL[tongue].token;
        let token = if t.is_empty() { None } else { Some(*ids.get(t).ok_or("another model")?) };
        let pad = *ids.get("<pad>").ok_or("another model")?;
        if ids.get("</s>") != Some(&END) || ids.get("<unk>") != Some(&UNKNOWN) { return Err("another model".into()); }
        if spm.is_empty() { return Err("source.spm is broken".into()); }
        let name = |p: &str| -> Vec<CString> { (0..LAYERS).flat_map(|i| ["decoder.key", "decoder.value", "encoder.key", "encoder.value"].map(|x| CString::new(format!("{p}.{i}.{x}")).unwrap())).collect() };
        unsafe {
            let ort = Ort::open(&root.join(tongues::RUNTIME))?;
            let mut m = Mt { enc: null_mut(), dec: null_mut(), ort, longest: spm.keys().map(|k| k.chars().count()).max().unwrap_or(1), pieces: spm, ids, words, tongue, token, pad, past: name("past_key_values"), outs: [vec![c"logits".to_owned()], name("present")].concat() };
            m.enc = m.ort.session(&dir.join("encoder_model_quantized.onnx"), threads, false)?;
            m.dec = m.ort.session(&dir.join("decoder_model_merged_quantized.onnx"), threads, true)?;
            Ok(m)
        }
    }
    fn numbers(&self, t: &str) -> Vec<i64> {
        let mut v: Vec<i64> = self.token.into_iter().collect();
        for p in cut(&t.replace('\u{2026}', "..."), &self.pieces, self.longest) { v.push(*self.ids.get(&p).unwrap_or(&UNKNOWN)) }
        v.truncate(400);
        v.push(END);
        v
    }
    /// beams: how many ways it follows at once; 1 = fastest
    pub fn say(&self, t: &str, beams: usize) -> Result<String, String> {
        // one sentence at a time: of several at once it may leave a short one out
        sentences(t).into_iter().map(|x| self.sentence(x, beams)).collect::<Result<Vec<_>, _>>().map(|l| l.join(tongues::gap(self.tongue)))
    }
    fn sentence(&self, t: &str, beams: usize) -> Result<String, String> {
        let src = self.numbers(t);
        let ids = unsafe { self.search(&src, beams.max(1))? };
        let mut a: String = ids.iter().filter(|i| **i > UNKNOWN && **i != self.pad).filter_map(|i| self.words.get(*i as usize)).map(|s| s.as_str()).collect::<String>().replace('\u{2581}', " ").trim().into();
        // its end as in the game
        let end = |x: &str| x.trim_end().chars().rev().take_while(|c| ".!?".contains(*c)).collect::<Vec<_>>().into_iter().rev().collect::<String>();
        let (have, want) = (a.trim_end_matches(['.', '!', '?', '\u{61f}', '\u{2026}', '\u{3002}', '\u{ff1f}', '\u{ff01}', '\u{964}']).trim_end().len(), end(t));
        if !want.is_empty() && have > 0 { a.truncate(have); if tongues::ALL[self.tongue].id == "fr" && !want.starts_with('.') { a.push('\u{a0}') } a += &tongues::ends(self.tongue, &want) }
        Ok(tongues::neat(self.tongue, a))
    }
    unsafe fn search(&self, src: &[i64], n: usize) -> Result<Vec<i64>, String> {
        let (o, len, b) = (&self.ort, src.len(), n as i64);
        let one = vec![1i64; len];
        let hidden = {
            let (a, m) = (o.tensor(src, &[1, len as i64], 7)?, o.tensor(&one, &[1, len as i64], 7)?);
            let r = o.run(self.enc, &[(c"input_ids", &a), (c"attention_mask", &m)], &[c"last_hidden_state".to_owned()])?;
            r[0].get()?.1.repeat(n)
        };
        let mask = vec![1i64; len * n];
        let (hid, mask) = (o.tensor(&hidden, &[b, len as i64, HEADS * SIZE], 1)?, o.tensor(&mask, &[b, len as i64], 7)?);
        let mut past: Vec<(Vec<f32>, i64)> = vec![(vec![], 0); LAYERS * 4]; // numbers, how many words
        let mut live: Vec<(f32, Vec<i64>)> = vec![(0.0, vec![self.pad]); n];
        let mut done: Vec<(f32, Vec<i64>)> = vec![];
        let most = (len * 3 + 12).min(300);
        for step in 0..most {
            let last: Vec<i64> = live.iter().map(|l| *l.1.last().unwrap()).collect();
            let used = [step > 0];
            let r = {
                let (inp, flag) = (o.tensor(&last, &[b, 1], 7)?, o.tensor(&used, &[1], 9)?);
                let old: Vec<Val> = past.iter().map(|(d, l)| o.tensor(d, &[b, HEADS, *l, SIZE], 1)).collect::<Result<_, _>>()?;
                let mut ins: Vec<(&CStr, &Val)> = vec![(c"input_ids", &inp), (c"encoder_hidden_states", &hid), (c"encoder_attention_mask", &mask), (c"use_cache_branch", &flag)];
                ins.extend(self.past.iter().map(|x| x.as_c_str()).zip(&old));
                o.run(self.dec, &ins, &self.outs)?
            };
            // the likely next words of every way
            let (shape, lg) = r[0].get()?;
            let size = *shape.last().unwrap() as usize;
            let mut next: Vec<(f32, usize, i64)> = vec![];
            for (w, (score, l)) in live.iter().enumerate().take(if step == 0 { 1 } else { n }) {
                let q = &lg[w * size..(w + 1) * size];
                let sum = weight(q);
                let mut best: Vec<(f32, i64)> = vec![];
                for (i, x) in q.iter().enumerate() {
                    if (best.len() == n * 2 && *x <= best[best.len() - 1].0) || i as i64 == self.pad || i as i64 == UNKNOWN { continue; }
                    let at = best.partition_point(|b| b.0 >= *x);
                    best.insert(at, (*x, i as i64));
                    best.truncate(n * 2);
                }
                for (x, i) in best {
                    if l.len() > 3 && l.windows(4).any(|k| k[..3] == l[l.len() - 3..] && k[3] == i) { continue; } // never round in circles
                    next.push((score + x - sum, w, i));
                }
            }
            next.sort_by(|a, b| b.0.total_cmp(&a.0));
            let (mut from, mut new) = (vec![], vec![]);
            for (s, w, i) in next {
                if new.len() == n { break; }
                if i == END { if new.len() + done.len() < n * 2 { done.push((s / live[w].1.len() as f32, live[w].1[1..].to_vec())) } if n == 1 { break; } continue; }
                let mut l = live[w].1.clone();
                l.push(i);
                new.push((s, l));
                from.push(w);
            }
            let best = done.iter().map(|d| d.0).fold(f32::MIN, f32::max);
            if (n == 1 && !done.is_empty()) || done.len() >= n || new.is_empty() || new[0].0 / new[0].1.len() as f32 <= best - 0.4 { break; }
            while new.len() < n { new.push((f32::MIN / 2.0, new[0].1.clone())); from.push(from[0]) }
            live = new;
            for (k, p) in past.iter_mut().enumerate() {
                if step > 0 && k % 4 > 1 { continue; } // what it knows of the sentence stays the same
                let (s, d) = r[k + 1].get()?;
                let part = d.len() / n;
                let mut v = Vec::with_capacity(d.len());
                for w in &from { v.extend_from_slice(&d[w * part..(w + 1) * part]) }
                *p = (v, s[2]);
            }
        }
        done.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(done.into_iter().next().map_or_else(|| live[0].1[1..].to_vec(), |d| d.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuts_the_likely_way() {
        let m: HashMap<String, f32> = [("\u{2581}he", -2.0), ("llo", -2.0), ("\u{2581}hello", -3.0), ("\u{2581}", -5.0), ("h", -6.0)].map(|x| (x.0.to_string(), x.1)).into();
        assert_eq!(cut("hello  hello", &m, 8), ["\u{2581}hello", "\u{2581}hello"]);
        assert_eq!(cut("hx", &m, 8), ["\u{2581}", "h", "x"]);
    }
    #[test]
    fn weighs_like_the_slow_way() {
        let q: Vec<f32> = (0..62802u32).map(|i| (i.wrapping_mul(2654435761) >> 8) as f32 / 16777216.0 * 40.0 - 25.0).collect();
        for q in [&q[..], &q[..13], &[3.0, 3.0], &[-500.0, 2.0]] {
            let top = q.iter().cloned().fold(f32::MIN, f32::max) as f64;
            let slow = q.iter().map(|x| (*x as f64 - top).exp()).sum::<f64>().ln() + top;
            assert!((weight(q) as f64 - slow).abs() < 1e-4, "{} {slow}", weight(q));
        }
    }
    #[test]
    fn one_at_a_time() {
        assert_eq!(sentences("What? Get out! Ms. Moira left... None of it."), ["What?", "Get out!", "Ms. Moira left...", "None of it."]);
        assert_eq!(sentences("so little... and now 3.5 left"), ["so little... and now 3.5 left"]);
        assert!(sentences("  ").is_empty());
    }
    /// MT_DIR = folder with runtime and model, MT_IN = file with one sentence a line, MT_OUT = where the answers go
    #[test]
    fn real() {
        let (Ok(d), Ok(i), Ok(out)) = (std::env::var("MT_DIR"), std::env::var("MT_IN"), std::env::var("MT_OUT")) else { return };
        let th: i32 = std::env::var("MT_THREADS").ok().and_then(|x| x.parse().ok()).unwrap_or(2);
        let t = std::time::Instant::now();
        let m = Mt::open(Path::new(&d), std::env::var("MT_LANG").map_or(0, |l| tongues::ALL.iter().position(|t| t.id == l).unwrap()), th).unwrap();
        let mut s = format!("open {} ms\n", t.elapsed().as_millis());
        for l in std::fs::read_to_string(i).unwrap().lines() {
            for b in [1, 4] { let t = std::time::Instant::now(); let r = m.say(l, b).unwrap(); s += &format!("{b}|{}|{l}|{r}\n", t.elapsed().as_millis()) }
        }
        #[link(name = "kernel32")]
        extern "system" { fn K32GetProcessMemoryInfo(h: P, c: *mut usize, n: u32) -> i32; }
        let mut c = [0usize; 10];
        unsafe { K32GetProcessMemoryInfo(-1isize as P, c.as_mut_ptr(), 80) };
        s += &format!("memory now {} MB, most {} MB\n", c[2] >> 20, c[1] >> 20);
        std::fs::write(out, s).unwrap();
    }
}
