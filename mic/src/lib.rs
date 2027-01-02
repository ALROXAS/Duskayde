//! Duskayde's microphone filter where the sound of Windows is worked on: Equalizer APO loads it like any other plug-in.
//! Everything it does is in dsp.rs and rnn.rs, the same as Duskayde tries out. Here: the door, other rates than 48000, and that nothing can go wrong.
#![allow(dead_code)]
#[path = "../../src/dsp.rs"]
mod dsp;
#[path = "../../src/rnn.rs"]
mod rnn;
fn noise() -> &'static [u8] { include_bytes!("../../src/noise.bin") }
mod voice;
use dsp::Set;
use voice::*;
use std::{ffi::c_void, panic::{catch_unwind, AssertUnwindSafe}};

// ---------------------------------------------------------------- the door
type Call = unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize;
type Work = unsafe extern "C" fn(*mut Effect, *const *const f32, *const *mut f32, i32);
#[repr(C)]
pub struct Effect {
    magic: i32, call: Call, old: Work, set: unsafe extern "C" fn(*mut Effect, i32, f32), get: unsafe extern "C" fn(*mut Effect, i32) -> f32,
    programs: i32, params: i32, ins: i32, outs: i32, flags: i32, r1: isize, r2: isize, delay: i32, q1: i32, q2: i32, ratio: f32,
    object: *mut Mic, user: *mut c_void, id: i32, version: i32, work: Work, work64: *const c_void, future: [u8; 56],
}
unsafe extern "C" fn set(_: *mut Effect, _: i32, _: f32) {}
unsafe extern "C" fn get(_: *mut Effect, _: i32) -> f32 { 0.0 }
unsafe extern "C" fn call(e: *mut Effect, what: i32, _: i32, n: isize, p: *mut c_void, f: f32) -> isize {
    if e.is_null() { return 0; }
    let word = |s: &[u8]| { if !p.is_null() { std::ptr::copy_nonoverlapping(s.as_ptr(), p as *mut u8, s.len()) } 1 };
    catch_unwind(AssertUnwindSafe(|| match what {
        1 => { drop(Box::from_raw((*e).object)); drop(Box::from_raw(e)); 1 }
        10 => { let m = &mut *(*e).object; m.rate = f.round() as usize; m.on = None; 0 }
        12 => { let m = &mut *(*e).object; if n != 0 { m.start() } else { m.on = None } 0 }
        24 if !p.is_null() && (1..4096).contains(&n) => {
            let m = &mut *(*e).object;
            m.set = std::str::from_utf8(std::slice::from_raw_parts(p as *const u8, n as usize)).ok().and_then(|s| Set::read(s.trim_end_matches('\0').trim()));
            m.on = None;
            m.set.is_some() as isize
        }
        45 | 48 => word(b"Duskayde Microphone\0"),
        47 => word(b"Duskayde\0"),
        58 => 2400,
        _ => 0,
    })).unwrap_or(0)
}
unsafe extern "C" fn work(e: *mut Effect, i: *const *const f32, o: *const *mut f32, n: i32) {
    if e.is_null() || i.is_null() || o.is_null() || n <= 0 { return; }
    let n = n as usize;
    let (a, b, l, r) = (*i, *i.add(1), *o, *o.add(1));
    if a.is_null() || l.is_null() { return; }
    // in and out may be the same place
    let (a, b) = (std::slice::from_raw_parts(a, n).to_vec(), std::slice::from_raw_parts(if b.is_null() { a } else { b }, n).to_vec());
    let mut y = vec![0.0f32; n];
    let m = &mut *(*e).object;
    let was = round_small();
    let ok = catch_unwind(AssertUnwindSafe(|| m.run(&a, &b, &mut y))).is_ok();
    as_before(was);
    if !ok { let _ = catch_unwind(AssertUnwindSafe(|| m.on = None)); m.set = None; mix(&a, &b, [1.0; 2], &mut y) } // unfiltered is better than nothing
    std::ptr::copy_nonoverlapping(y.as_ptr(), l, n);
    if !r.is_null() { std::ptr::copy_nonoverlapping(y.as_ptr(), r, n) }
}
#[no_mangle]
pub unsafe extern "C" fn VSTPluginMain(_host: *const c_void) -> *mut Effect {
    std::panic::set_hook(Box::new(|_| {}));
    Box::into_raw(Box::new(Effect {
        magic: 0x5673_7450, call, old: work, set, get, programs: 1, params: 0, ins: 2, outs: 2, flags: 16 | 32, r1: 0, r2: 0, delay: 0, q1: 0, q2: 0, ratio: 1.0,
        object: Box::into_raw(Box::new(Mic { rate: 48000, set: None, on: None })), user: std::ptr::null_mut(), id: i32::from_be_bytes(*b"DKmc"), version: 1, work, work64: std::ptr::null(), future: [0; 56],
    }))
}

#[cfg(test)]
mod door {
    use super::*;
    fn set() -> Set { Set::read("2 3 80 0 0.5 28 2 0 -50 -14 0 -20 2 0 0 1 0").unwrap() }
    fn through(rate: usize, step: usize, f: f32) -> Vec<f32> {
        let x: Vec<f32> = (0..rate).map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / rate as f32).sin() * 0.1).collect();
        let mut m = Mic { rate, set: Some(set()), on: None };
        x.chunks(step).flat_map(|c| { let mut y = vec![0.0; c.len()]; m.run(c, c, &mut y); y }).collect()
    }
    #[test]
    fn broken_on_purpose() { assert_eq!(1, 2) }
    #[test]
    fn any_rate_any_piece() {
        for r in [16000, 44100, 48000, 96000, 192_000] { for s in [r / 100, 441, 1024, 77] {
            let y = through(r, s, 1000.0);
            assert_eq!(y.len(), r);
            let l = |x: &[f32]| (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
            for p in y[r / 5..r - r % 100].chunks_exact(r / 20) { assert!((20.0 * (l(p) / 0.0707).log10() - 3.0).abs() < 0.15, "{r} {s} {}", 20.0 * (l(p) / 0.0707).log10()) } // no hole anywhere
            let quiet = y.iter().position(|x| x.abs() > 0.01).unwrap() as f32 / r as f32;
            assert!(quiet < 0.035, "{r} {s} {quiet}");
        } }
    }
    #[test]
    fn nonsense_does_no_harm() {
        let mut m = Mic { rate: 96000, set: Set::read("2 3 80 1 0.5 28 2 1 -50 -14 1 -20 2 6 1 1 -20"), on: None };
        for x in [f32::NAN, f32::INFINITY, 1e30, -1e30, 0.0, 1e-39, 5.0] { let mut y = vec![0.0; 960]; for _ in 0..20 { m.run(&[x; 960], &[-x; 960], &mut y); assert!(y.iter().all(|y| y.is_finite() && y.abs() < 9.0)) } }
        let mut m = Mic { rate: 7, set: Some(set()), on: None };
        let mut y = [0.0; 3];
        m.run(&[0.5; 3], &[0.5; 3], &mut y);
        assert_eq!(y, [0.5; 3]);
    }
}
