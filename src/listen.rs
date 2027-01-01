//! What the PC plays right now, for the lights of UPROAR: friends in a call, a video, a song, a game, whatever comes out where you hear. Never the microphone, and nothing is kept:
//! only how loud twenty bands are at this moment. It opens the sound only while something plays, so it never keeps the PC awake.
use crate::{ears, gfx::*, rnn, vc};
use std::{ptr::{null, null_mut}, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::System::{Com::CoTaskMemFree, SystemInformation::GetTickCount64}};

pub const BANDS: usize = 20;
const CLIENT: GUID = GUID::from_u128(0x1cb9ad4c_dbfa_4c32_b178_c2f568a703b2);
const CAPTURE: GUID = GUID::from_u128(0xc8adbd64_e71e_48a0_a4de_185c395cd317);
const METER: GUID = GUID::from_u128(0xc02216f6_8c67_4b5b_9d00_d008e73e0064);
static NOW: Mutex<[f32; BANDS]> = Mutex::new([0.0; BANDS]);
/// Someone wants it until then; 0 = nobody listens
static TILL: AtomicU64 = AtomicU64::new(0);
static RUNS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// How loud each band is, 0 - 1. Asked again and again: two seconds after the last time it stops by itself
pub fn bands() -> [f32; BANDS] {
    TILL.store(unsafe { GetTickCount64() } + 2000, Relaxed);
    if !RUNS.swap(true, Relaxed) {
        std::thread::spawn(|| { unsafe { if let Some(t) = crate::tune::test() { paper(&t) } else { let c = co_start(); work(); if c { co_stop() } } } *NOW.lock().unwrap() = [0.0; BANDS]; RUNS.store(false, Relaxed) });
    }
    *NOW.lock().unwrap()
}
fn wanted() -> bool { unsafe { GetTickCount64() < TILL.load(Relaxed) } }
unsafe fn work() {
    let Some(e) = ears::made(&GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e), &GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6)) else { return std::thread::sleep(Duration::from_secs(5)) };
    while wanted() {
        // where you hear, asked anew each time: headphones come and go
        let Some(d) = ears::first(&e, 0) else { std::thread::sleep(Duration::from_millis(1000)); continue };
        let Some(m) = ears::part(&d, &METER) else { std::thread::sleep(Duration::from_millis(1000)); continue };
        let loud = || { let mut v = 0f32; if vc!(m.0, 3, (*mut f32) -> i32; &mut v) < 0 { -1.0 } else { v } };
        let mut n = 0;
        let v = loop { let v = loud(); if v != 0.0 || n > 20 || !wanted() { break v } n += 1; std::thread::sleep(Duration::from_millis(100)) };
        if v < 0.0 { std::thread::sleep(Duration::from_millis(1000)); continue; }
        if v > 0.0 { if hear(&e, &d).is_none() { std::thread::sleep(Duration::from_millis(1500)) } *NOW.lock().unwrap() = [0.0; BANDS]; }
    }
}
/// Until it is quiet for eight seconds, or the sound comes out somewhere else
unsafe fn hear(e: &Com, d: &Com) -> Option<()> {
    let id = ears::id(d);
    let c = ears::part(d, &CLIENT)?;
    let (mut f, mut r) = (null_mut::<u8>(), null_mut());
    if vc!(c.0, 8, (*mut *mut u8) -> i32; &mut f) < 0 || f.is_null() { return None; }
    let g = |o: usize| u16::from_le_bytes([*f.add(o), *f.add(o + 1)]);
    let (tag, ch, rate, bits) = (g(0), g(2).max(1) as usize, u32::from_le_bytes([*f.add(4), *f.add(5), *f.add(6), *f.add(7)]), g(14));
    let float = tag == 3 || tag == 0xFFFE && g(24) == 3;
    let ok = vc!(c.0, 3, (i32, u32, i64, i64, *const u8, *const GUID) -> i32; 0, 0x20000, 2_000_000, 0, f, null()); // what it plays, not what it records
    CoTaskMemFree(f as _);
    if ok < 0 || vc!(c.0, 14, (*const GUID, *mut Ptr) -> i32; &CAPTURE, &mut r) < 0 || r.is_null() { return None; }
    let r = Com(r);
    if vc!(c.0, 10, () -> i32;) < 0 { return None; }
    let (mut x, mut last, mut look, mut top) = ([0f32; 960], Instant::now(), Instant::now(), 0.02f32);
    while wanted() && last.elapsed() < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(30));
        if look.elapsed() > Duration::from_secs(2) { look = Instant::now(); if ears::first(e, 0).is_none_or(|n| ears::id(&n) != id) { break } }
        let mut any = false;
        loop {
            let (mut n, mut b, mut n2, mut fl) = (0u32, null_mut::<u8>(), 0u32, 0u32);
            if vc!(r.0, 5, (*mut u32) -> i32; &mut n) < 0 { return None; }
            if n == 0 { break; }
            if vc!(r.0, 3, (*mut *mut u8, *mut u32, *mut u32, *mut u64, *mut u64) -> i32; &mut b, &mut n2, &mut fl, null_mut(), null_mut()) < 0 { return None; }
            // only the last moment counts
            let from = (n2 as usize).saturating_sub(960);
            let new = n2 as usize - from;
            x.copy_within(new.., 0);
            for i in from..n2 as usize {
                let one = |j: usize| { let o = i * ch + j; match (float, bits) { (true, 32) => (b as *const f32).add(o).read_unaligned(), (_, 16) => (b as *const i16).add(o).read_unaligned() as f32 / 32768.0, (_, 32) => (b as *const i32).add(o).read_unaligned() as f32 / 2_147_483_648.0, _ => 0.0 } };
                x[960 - new + i - from] = if fl & 2 != 0 || b.is_null() { 0.0 } else { (0..ch.min(2)).map(one).sum::<f32>() / ch.min(2) as f32 };
            }
            vc!(r.0, 4, (u32) -> i32; n2);
            any = true;
        }
        if !any { x = [0.0; 960] } // nothing plays: nothing comes
        if x.iter().any(|v| v.abs() > 0.0004) { last = Instant::now() }
        *NOW.lock().unwrap() = split(&x, rate, &mut top);
    }
    vc!(c.0, 11, () -> i32;);
    Some(())
}
/// A moment of sound in twenty bands. top = the loudest of late: a quiet voice makes the lights dance as well as a loud game
pub fn split(x: &[f32; 960], rate: u32, top: &mut f32) -> [f32; BANDS] {
    let mut w = *x;
    rnn::window(&mut w);
    let s = rnn::spectrum(&w);
    let hz = rate as f32 / 960.0;
    let l: [f32; BANDS] = std::array::from_fn(|i| {
        let f = |i: f32| 45.0 * 260f32.powf(i / BANDS as f32); // 45 to 11700 Hz
        let (a, b) = ((f(i as f32) / hz) as usize, (f(i as f32 + 1.0) / hz).ceil() as usize);
        let (a, b) = (a.clamp(1, 479), b.clamp(2, 480));
        let v = s[a..b.max(a + 1)].iter().map(|c| (c.0 * c.0 + c.1 * c.1).sqrt()).fold(0.0, f32::max);
        v * (1.0 + i as f32 * 0.22) // high tones are weaker by nature
    });
    let now = l.iter().fold(0.0f32, |a, v| a.max(*v));
    *top = if now > *top { *top + (now - *top) * 0.5 } else { (*top * 0.988).max(0.0015) };
    if now < 0.0002 { return [0.0; BANDS]; }
    let all = (now / *top).clamp(0.0, 1.0); // one voice fills only a few bands: how loud it is as a whole lifts every house a little
    l.map(|v| (v / *top).clamp(0.0, 1.0).powf(0.4) * 0.82 + all * 0.18)
}
/// A test has a text instead: how loud all bands are
fn paper(t: &std::path::Path) { while wanted() { let v = std::fs::read_to_string(t.join("loud.txt")).ok().and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0); *NOW.lock().unwrap() = std::array::from_fn(|i| v * (0.55 + 0.45 * (i as f32 * 1.7).sin())); std::thread::sleep(Duration::from_millis(100)) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn low_and_high() {
        let tone = |hz: f32, a: f32| std::array::from_fn::<f32, 960, _>(|i| a * (i as f32 * hz * std::f32::consts::TAU / 48000.0).sin());
        let best = |l: [f32; BANDS]| (0..BANDS).max_by(|a, b| l[*a].total_cmp(&l[*b])).unwrap();
        let mut top = 0.02;
        let (a, b) = (best(split(&tone(100.0, 0.3), 48000, &mut top)), best(split(&tone(4000.0, 0.3), 48000, &mut top)));
        assert!(a < 5 && b > 13, "{a} {b}");
        // a quiet voice comes up after a while, silence stays dark
        for _ in 0..1500 { split(&tone(300.0, 0.01), 48000, &mut top); }
        assert!(split(&tone(300.0, 0.01), 48000, &mut top).iter().fold(0f32, |a, v| a.max(*v)) > 0.8);
        assert!(split(&[0.0; 960], 48000, &mut top) == [0.0; BANDS]);
    }
}
