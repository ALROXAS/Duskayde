//! What one speaker or microphone goes through, from its text. A new text takes over while it plays, without a click.
use crate::{dsp::Set, eq::{self, Eq}, voice::Mic};
use std::{fs, path::PathBuf, sync::{atomic::{AtomicBool, AtomicPtr, Ordering::*}, Arc}, time::Duration};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Form { pub rate: usize, pub ch: usize, pub mask: u32 }
pub struct Engine { voice: Option<Mic>, eq: Eq, ch: usize, a: Vec<f32>, b: Vec<f32>, y: Vec<f32> }
impl Engine {
    pub fn new(t: &str, f: Form) -> Engine {
        let set = Set::from_words(t);
        let voice = set.map(|s| { let mut m = Mic { rate: f.rate, set: Some(s), on: None }; m.start(); m });
        Engine { voice, eq: Eq::new(&eq::read(t).0, f.rate, f.ch, f.mask), ch: f.ch, a: vec![], b: vec![], y: vec![] }
    }
    pub fn idle(&self) -> bool { self.voice.is_none() && self.eq.idle() }
    pub fn run(&mut self, x: &mut [f32]) {
        if let Some(m) = &mut self.voice {
            let ch = self.ch;
            self.a.clear(); self.b.clear();
            self.a.extend(x.iter().step_by(ch));
            self.b.extend(x[ch.min(2) - 1..].iter().step_by(ch));
            self.y.clear(); self.y.resize(self.a.len(), 0.0);
            m.run(&self.a, &self.b, &mut self.y);
            for (o, y) in x.chunks_exact_mut(ch).zip(&self.y) { o.fill(*y) }
        }
        self.eq.run(x);
    }
}

/// Where the text of a device is
#[derive(Clone)]
pub struct Text(pub PathBuf);
type Stamp = Option<(std::time::SystemTime, u64)>;
impl Text {
    fn stamp(&self) -> Stamp { let m = fs::metadata(&self.0).ok()?; Some((m.modified().ok()?, m.len())) }
    fn get(&self) -> String { if self.stamp().is_some_and(|s| s.1 <= 1 << 18) { fs::read(&self.0).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() } else { String::new() } }
}
#[derive(Default)]
struct Hand { next: AtomicPtr<Engine>, done: AtomicPtr<Engine>, end: AtomicBool }
fn drop_it(p: *mut Engine) { if !p.is_null() { drop(unsafe { Box::from_raw(p) }) } }
pub struct Live { now: Box<Engine>, new: Option<(Box<Engine>, usize)>, spare: Vec<f32>, form: Form, hand: Arc<Hand>, watch: Option<std::thread::JoinHandle<()>>, broken: bool }
impl Live {
    pub fn new(text: Option<Text>, form: Form, most: usize) -> Live {
        let hand = Arc::new(Hand::default());
        let was = text.as_ref().and_then(Text::stamp);
        let now = Box::new(Engine::new(&text.as_ref().map(Text::get).unwrap_or_default(), form));
        let watch = text.and_then(|t| { let h = hand.clone(); std::thread::Builder::new().name("duskayde sound".into()).spawn(move || watch(t, was, form, h)).ok() });
        Live { now, new: None, spare: Vec::with_capacity(most * form.ch), form, hand, watch, broken: false }
    }
    /// The piece in its place. Never fails: if something is wrong the sound goes on as it came
    pub fn run(&mut self, x: &mut [f32]) {
        if self.broken { return; }
        let was = unsafe { crate::voice::round_small() };
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.go(x))).is_ok();
        unsafe { crate::voice::as_before(was) };
        if !ok { self.broken = true }
        for v in x { if !v.is_finite() { *v = 0.0 } }
    }
    fn go(&mut self, x: &mut [f32]) {
        if self.new.is_none() { let p = self.hand.next.swap(std::ptr::null_mut(), AcqRel); if !p.is_null() { self.new = Some((unsafe { Box::from_raw(p) }, 0)) } }
        let Some((new, at)) = &mut self.new else { return self.now.run(x) };
        // the new one warms up unheard, then takes over
        let (wait, len, ch) = (self.form.rate / 10, self.form.rate / 25, self.form.ch);
        self.spare.clear();
        self.spare.extend_from_slice(x);
        self.now.run(x);
        new.run(&mut self.spare);
        for (o, n) in x.chunks_exact_mut(ch).zip(self.spare.chunks_exact(ch)) {
            let w = (at.saturating_sub(wait) as f32 / len as f32).min(1.0);
            for (o, n) in o.iter_mut().zip(n) { *o += (n - *o) * w }
            *at += 1;
        }
        if *at >= wait + len { let (n, _) = self.new.take().unwrap(); drop_it(self.hand.done.swap(Box::into_raw(std::mem::replace(&mut self.now, n)), AcqRel)) }
    }
    #[cfg(test)]
    pub fn now_mut(&mut self) -> &mut Engine { &mut self.now }
    /// Nobody waits to take over
    pub fn new_is_none(&self) -> bool { self.new.is_none() && self.hand.next.load(Acquire).is_null() }
    pub fn idle(&self) -> bool { self.broken || self.new.is_none() && self.now.idle() }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.hand.end.store(true, Release);
        if let Some(w) = self.watch.take() { w.thread().unpark(); let _ = w.join(); }
        for p in [&self.hand.next, &self.hand.done] { drop_it(p.swap(std::ptr::null_mut(), AcqRel)) }
    }
}
fn watch(t: Text, mut was: Stamp, form: Form, h: Arc<Hand>) {
    while !h.end.load(Acquire) {
        std::thread::park_timeout(Duration::from_millis(250));
        drop_it(h.done.swap(std::ptr::null_mut(), AcqRel));
        let now = t.stamp();
        if now == was { continue; }
        was = now;
        if let Ok(e) = std::panic::catch_unwind(|| Box::new(Engine::new(&t.get(), form))) { drop_it(h.next.swap(Box::into_raw(e), AcqRel)) }
    }
}
