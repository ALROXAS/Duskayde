//! Drives the object the way Windows does, beside one that Microsoft made. Nothing here goes near the real sound.
use super::*;
use std::{f32::consts::PI, sync::Mutex, time::Instant};
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
pub static NOTES: Mutex<Vec<(String, String, String)>> = Mutex::new(vec![]);
const LFX: &str = "{62dc1a93-ae24-464c-a43e-452f824c4250}"; // of Windows

unsafe extern "system" fn no(_: P, _: *const GUID, o: *mut P) -> Hr { *o = null_mut(); NO_INTERFACE }
unsafe extern "system" fn yes(p: P, _: *const GUID, o: *mut P) -> Hr { *o = p; OK }
unsafe extern "system" fn cnt(_: P) -> u32 { 1 }
unsafe extern "system" fn zero(_: P, o: *mut i32) -> Hr { *o = 0; OK }
#[repr(C)] struct Media { face: *const P, wave: [u8; 40] }
unsafe extern "system" fn equal(a: P, b: P, o: *mut u32) -> Hr { let e = (*(a as *const Media)).wave == (*(b as *const Media)).wave; *o = if e { 15 } else { 0 }; if e { OK } else { FALSE } }
unsafe extern "system" fn wave(p: P) -> *const u8 { (*(p as *const Media)).wave.as_ptr() }
unsafe extern "system" fn plain(p: P, o: *mut u8) -> Hr {
    // UNCOMPRESSEDAUDIOFORMAT: guid, samples per frame, bytes per sample, valid bits, frames per second, mask
    let w = &(*(p as *const Media)).wave;
    std::ptr::copy_nonoverlapping(w[24..].as_ptr(), o, 16);
    let (ch, rate) = (u16::from_le_bytes([w[2], w[3]]) as u32, u32::from_le_bytes(w[4..8].try_into().unwrap()));
    let q = o.add(16) as *mut u32;
    q.write_unaligned(ch); q.add(1).write_unaligned(4); q.add(2).write_unaligned(32); (q.add(3) as *mut f32).write_unaligned(rate as f32); q.add(4).write_unaligned(u32::from_le_bytes(w[20..24].try_into().unwrap()));
    OK
}
static MT: Table<7> = Table(table![no, cnt, cnt, zero, equal, wave, plain]);
fn media(rate: u32, ch: u16, bits: u16) -> Media {
    let mut w = vec![];
    let mask: u32 = match ch { 1 => 4, 2 => 3, 8 => 0x63f, _ => 0 };
    for x in [0xfffe, ch] { w.extend(x.to_le_bytes()) }
    w.extend(rate.to_le_bytes()); w.extend((rate * ch as u32 * bits as u32 / 8).to_le_bytes());
    for x in [ch * bits / 8, bits, 22, bits] { w.extend(x.to_le_bytes()) }
    w.extend(mask.to_le_bytes());
    w.extend([if bits == 32 { 3 } else { 1 }, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
    Media { face: MT.0.as_ptr(), wave: w.try_into().unwrap() }
}
#[repr(C)] struct Store { face: *const P, name: Vec<u16> }
unsafe extern "system" fn value(p: P, k: *const Key, v: *mut Variant) -> Hr {
    v.write(std::mem::zeroed());
    if (*k).id == 4 && (*k).fmt.data1 == 0x1da5d803 { let n = &(*(p as *const Store)).name; let m = CoTaskMemAlloc(n.len() * 2) as *mut u16; std::ptr::copy_nonoverlapping(n.as_ptr(), m, n.len()); (*v).vt = 31; (*v).p = m as P }
    OK
}
unsafe extern "system" fn nope(_: P) -> Hr { FAIL }
static ST: Table<8> = Table(table![yes, cnt, cnt, nope, nope, value, nope, nope]);
fn store(n: &str) -> Store { Store { face: ST.0.as_ptr(), name: n.encode_utf16().chain([0]).collect() } }

/// One of them, with all its faces
struct A { apo: P, rt: P, cfg: P, whole: P }
impl Drop for A { fn drop(&mut self) { unsafe { for p in [self.apo, self.rt, self.cfg, self.whole] { let_go(p) } } } }
unsafe fn make(slot: u8, outer: P) -> P {
    let (mut fac, mut o) = (null_mut(), null_mut());
    assert_eq!(DllGetClassObject(&ours(slot), &FACTORY, &mut fac), OK);
    assert_eq!(f::<unsafe extern "system" fn(P, P, *const GUID, *mut P) -> Hr>(fac, 3)(fac, outer, &UNKNOWN, &mut o), OK);
    o
}
unsafe fn faces(whole: P) -> A { let a = A { apo: ask(whole, &APO), rt: ask(whole, &RT), cfg: ask(whole, &CONFIG), whole }; assert!(!a.apo.is_null() && !a.rt.is_null() && !a.cfg.is_null() && !ask(whole, &EFFECTS).is_null()); a }
unsafe fn theirs() -> A { let mut p = null_mut(); assert!(CoCreateInstance(&guid(LFX).unwrap(), null_mut(), CLSCTX_INPROC_SERVER, &UNKNOWN, &mut p) >= 0); faces(p) }
unsafe fn start(a: &A, id: GUID, dev: &str) -> Hr {
    let s = store(dev);
    let i = Init { size: size_of::<Init>() as u32, clsid: id, endpoint: &s as *const _ as P, effects: &s as *const _ as P, reserved: null_mut(), devices: null_mut() };
    f::<unsafe extern "system" fn(P, u32, *const Init) -> Hr>(a.apo, 6)(a.apo, i.size, &i)
}
unsafe fn lock_it(a: &A, m: &Media, n: &Media, most: u32, x: &mut [f32], y: &mut [f32]) -> Hr {
    let d = |m: &Media, b: *mut f32| Descriptor { kind: 1, buffer: b as usize, most, form: m as *const _ as P, sign: u32::from_be_bytes(*b"SDCA") };
    let (i, o) = (d(m, x.as_mut_ptr()), d(n, y.as_mut_ptr()));
    let (i, o) = ([&i as *const Descriptor], [&o as *const Descriptor]);
    f::<unsafe extern "system" fn(P, u32, *const *const Descriptor, u32, *const *const Descriptor) -> Hr>(a.cfg, 3)(a.cfg, 1, i.as_ptr(), 1, o.as_ptr())
}
unsafe fn unlock_it(a: &A) -> Hr { f::<unsafe extern "system" fn(P) -> Hr>(a.cfg, 4)(a.cfg) }
unsafe fn go(a: &A, x: &mut [f32], y: *mut f32, ch: usize, flags: i32) -> i32 {
    let s = u32::from_be_bytes(*b"PCPA");
    let mut i = Property { buffer: x.as_mut_ptr() as usize, frames: (x.len() / ch) as u32, flags, sign: s };
    let mut o = Property { buffer: y as usize, frames: 0, flags: INVALID, sign: s };
    let (i, q) = ([&mut i as *mut Property], [&mut o as *mut Property]);
    f::<unsafe extern "system" fn(P, u32, *const *mut Property, u32, *const *mut Property)>(a.rt, 3)(a.rt, 1, i.as_ptr(), 1, q.as_ptr());
    assert_eq!(o.frames as usize, x.len() / ch);
    o.flags
}
fn tone(at: usize, n: usize, ch: usize, rate: u32, v: f32) -> Vec<f32> { (at..at + n).flat_map(|i| std::iter::repeat((2.0 * PI * 1000.0 * (i % rate as usize) as f32 / rate as f32).sin() * v).take(ch)).collect() }
fn db(x: &[f32]) -> f32 { 10.0 * (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32 * 2.0).max(1e-20).log10() }
fn place(id: &str, text: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("duskayde-sound-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(format!("{id}.txt"));
    std::fs::write(&p, text).unwrap();
    let mut n = NOTES.lock().unwrap();
    if !n.iter().any(|n| n.1 == "Folder") { n.push(("".into(), "Folder".into(), d.to_string_lossy().into())) }
    p
}
fn com() { unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32); } }
const V: &str = "Voice: 2 3 80 0 0.5 28 2 0 -50 -14 0 -20 2 0 0 1 0";

#[test]
fn the_one_of_windows_has_the_same_shape() { unsafe {
    com();
    for (a, id, us) in [(theirs(), guid(LFX).unwrap(), false), (faces(make(5, null_mut())), ours(5), true)] {
        let mut p: *mut Props = null_mut();
        assert_eq!(f::<unsafe extern "system" fn(P, *mut *mut Props) -> Hr>(a.apo, 5)(a.apo, &mut p), OK);
        let q = &*p;
        println!("{us} {} flags {} in {}-{} out {}-{} n {}", String::from_utf16_lossy(&q.name).trim_end_matches('\0'), q.flags, q.min_in, q.max_in, q.min_out, q.max_out, q.n);
        assert!(same(&q.clsid, &id) && (q.min_in, q.max_in, q.min_out, q.max_out) == (1, 1, 1, 1) && q.n >= 1);
        CoTaskMemFree(p as P);
        let (m, pcm, mut x, mut y) = (media(48000, 2, 32), media(48000, 2, 16), vec![0.1f32; 960], vec![0f32; 960]);
        println!("  lock before start {:x}", lock_it(&a, &m, &m, 480, &mut x, &mut y));
        assert_eq!(start(&a, id, "{11111111-0000-0000-0000-000000000000}"), OK);
        println!("  start twice {:x}, unlock too early {:x}", start(&a, id, "x"), unlock_it(&a));
        for (w, n) in [(&m, "float"), (&pcm, "16 bit")] { let mut g = null_mut(); let r = f::<unsafe extern "system" fn(P, P, P, *mut P) -> Hr>(a.apo, 7)(a.apo, null_mut(), w as *const _ as P, &mut g); println!("  {n}: {r:x} gives {}", !g.is_null()); if n == "float" { assert_eq!(r, OK) } }
        assert_eq!(lock_it(&a, &m, &m, 480, &mut x, &mut y), OK);
        println!("  lock twice {:x}", lock_it(&a, &m, &m, 480, &mut x, &mut y));
        let (mut n, mut t) = (0u32, 0i64);
        assert_eq!((f::<unsafe extern "system" fn(P, *mut u32) -> Hr>(a.apo, 9)(a.apo, &mut n), n), (OK, 2));
        assert_eq!(f::<unsafe extern "system" fn(P, *mut i64) -> Hr>(a.apo, 4)(a.apo, &mut t), OK);
        assert_eq!(f::<unsafe extern "system" fn(P, u32) -> u32>(a.rt, 4)(a.rt, 480), 480);
        let g = go(&a, &mut x, y.as_mut_ptr(), 2, VALID);
        println!("  flags {g}, 0.1 becomes {}", y[900]);
        assert!(g == VALID && (!us || y == x));
        assert_eq!(unlock_it(&a), OK);
    }
} }
#[test]
fn headphones() { unsafe {
    com();
    let id = "{22222222-0000-0000-0000-000000000000}";
    let p = place(id, "Preamp: -6 dB\nFilter: ON PK Fc 1000 Hz Gain 4 dB Q 1\n");
    for (rate, ch) in [(48000u32, 2u16), (96000, 8), (192_000, 2)] {
        let (m, c, n) = (media(rate, ch, 32), ch as usize, rate as usize / 100);
        let a = faces(make(6, null_mut()));
        assert_eq!(start(&a, ours(6), id), OK);
        let mut y = vec![0f32; n * c];
        assert_eq!(lock_it(&a, &m, &m, n as u32, &mut y.clone(), &mut y), OK);
        let mut o = vec![];
        for i in 0..50 { let mut x = tone(i * n, n, c, rate, 0.1); if i % 2 == 0 { go(&a, &mut x, y.as_mut_ptr(), c, VALID); o.extend(&y) } else { let q = x.as_mut_ptr(); go(&a, &mut x, q, c, VALID); o.extend(&x) } } // also in the same place
        for k in 0..c { let z: Vec<f32> = o[o.len() / 2..].iter().skip(k).step_by(c).copied().collect(); assert!((db(&z) + 22.0).abs() < 0.05, "{rate} {ch} {k} {}", db(&z)) }
        // rings out, then rests, and is there again
        let last = (0..400).map(|_| go(&a, &mut vec![9.0; n * c], y.as_mut_ptr(), c, SILENT)).last().unwrap();
        assert_eq!(last, SILENT);
        let mut x = tone(0, n, c, rate, 0.1);
        assert_eq!(go(&a, &mut x, y.as_mut_ptr(), c, VALID), VALID);
        assert!(db(&y) > -30.0);
    }
    let _ = p;
} }
#[test]
fn a_new_text_while_it_plays() { unsafe {
    com();
    let id = "{33333333-0000-0000-0000-000000000000}";
    let p = place(id, "Preamp: 0 dB");
    let m = media(48000, 2, 32);
    let a = faces(make(6, null_mut()));
    start(&a, ours(6), id);
    let mut y = vec![0f32; 960];
    assert_eq!(lock_it(&a, &m, &m, 480, &mut y.clone(), &mut y), OK);
    let (mut o, t) = (vec![], Instant::now());
    let mut i = 0;
    for (at, text) in [(0.5, "Preamp: -12 dB"), (1.4, "\0\u{fffd}Filter: ON PK Fc"), (2.3, "Preamp: -6 dB")] {
        while t.elapsed().as_secs_f32() < at { let mut x = tone(i * 480, 480, 2, 48000, 0.1); go(&a, &mut x, y.as_mut_ptr(), 2, VALID); o.push((at, db(&y), y.clone())); i += 1; std::thread::sleep(std::time::Duration::from_millis(3)) }
        std::fs::write(&p, text).unwrap();
    }
    let last = |at: f32| o.iter().filter(|x| x.0 == at).last().unwrap().1;
    println!("{} {} {}", last(0.5), last(1.4), last(2.3));
    assert!((last(0.5) + 20.0).abs() < 0.1 && (last(1.4) + 32.0).abs() < 0.1 && (last(2.3) + 20.0).abs() < 0.1);
    // no click: a wave of 1000 Hz can only move so far from one sample to the next
    let all: Vec<f32> = o.iter().flat_map(|x| x.2.iter().step_by(2).copied()).collect();
    let far = all.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(far < 0.0135, "{far}");
} }
#[test]
fn microphone() { unsafe {
    com();
    let id = "{44444444-0000-0000-0000-000000000000}";
    place(id, V);
    for (rate, ch) in [(48000u32, 1u16), (96000, 2), (44100, 2), (16000, 1)] {
        let (m, c, n) = (media(rate, ch, 32), ch as usize, rate as usize / 100);
        let a = faces(make(5, null_mut()));
        start(&a, ours(5), id);
        let mut y = vec![0f32; n * c];
        assert_eq!(lock_it(&a, &m, &m, n as u32, &mut y.clone(), &mut y), OK);
        let mut o = vec![];
        for i in 0..100 { let mut x = tone(i * n, n, c, rate, 0.1); go(&a, &mut x, y.as_mut_ptr(), c, VALID); o.extend(&y) }
        assert!((db(&o[o.len() / 2..]) + 17.0).abs() < 0.2, "{rate} {}", db(&o[o.len() / 2..]));
        if c == 2 { assert!(o.chunks(2).all(|x| x[0] == x[1])) }
    }
} }
#[test]
fn what_was_there_before_still_works() { unsafe {
    com();
    let id = "{55555555-0000-0000-0000-000000000000}";
    place(id, "Preamp: -6 dB");
    NOTES.lock().unwrap().push((id.into(), "before 5".into(), LFX.into()));
    NOTES.lock().unwrap().push((id.into(), "before 6".into(), "{00000000-1234-0000-0000-000000000000}".into())); // no longer there
    NOTES.lock().unwrap().push((id.into(), "before 7".into(), "{6e645a10-3c1f-4d52-9b7e-4475736b6107}".into())); // itself
    let m = media(48000, 2, 32);
    let w = theirs();
    start(&w, guid(LFX).unwrap(), id);
    let mut y = vec![0f32; 960];
    assert_eq!(lock_it(&w, &m, &m, 480, &mut y.clone(), &mut y), OK);
    let mut x = tone(0, 480, 2, 48000, 0.1);
    go(&w, &mut x, y.as_mut_ptr(), 2, VALID);
    let alone = db(&y);
    for (slot, there) in [(5, true), (6, false), (7, false)] {
        let a = faces(make(slot, null_mut()));
        assert_eq!(start(&a, ours(slot), id), OK);
        assert_eq!(lock_it(&a, &m, &m, 480, &mut y.clone(), &mut y), OK);
        let o = &*obj::<1>(a.apo);
        assert_eq!(o.child.as_ref().is_some_and(|c| c.locked), there, "{slot}");
        let mut x = tone(0, 480, 2, 48000, 0.1);
        assert_eq!(go(&a, &mut x, y.as_mut_ptr(), 2, VALID), VALID);
        assert!((db(&y) - if there { alone } else { -20.0 } + 6.0).abs() < 0.05, "{slot} {} {alone}", db(&y));
    }
} }
#[test]
fn nothing_written_changes_nothing() { unsafe {
    com();
    let m = media(48000, 2, 32);
    for dev in ["{66666666-0000-0000-0000-000000000000}", r"..\..\secret", ""] {
        let a = faces(make(6, null_mut()));
        assert_eq!(start(&a, ours(6), dev), OK);
        let mut y = vec![0f32; 960];
        assert_eq!(lock_it(&a, &m, &m, 480, &mut y.clone(), &mut y), OK);
        let mut x: Vec<f32> = (0..960).map(|i| (i as f32).sin()).collect();
        go(&a, &mut x, y.as_mut_ptr(), 2, VALID);
        assert_eq!(x, y);
        assert_eq!((*obj::<1>(a.apo)).dev.is_some(), dev.starts_with("{6"));
    }
    let a = faces(make(6, null_mut()));
    start(&a, ours(6), "");
    let mut y = vec![0f32; 960];
    assert_eq!(lock_it(&a, &m, &media(96000, 2, 32), 480, &mut y.clone(), &mut y), FORMAT);
    assert_eq!(lock_it(&a, &media(48000, 2, 16), &m, 480, &mut y.clone(), &mut y), FORMAT);
} }
#[repr(C)] struct Around { face: *const P, inner: P, n: AtomicU32 }
unsafe extern "system" fn a_ask(p: P, id: *const GUID, o: *mut P) -> Hr { let a = &*(p as *const Around); if same(&*id, &UNKNOWN) { a.n.fetch_add(1, Relaxed); *o = p; return OK; } f::<unsafe extern "system" fn(P, *const GUID, *mut P) -> Hr>(a.inner, 0)(a.inner, id, o) }
unsafe extern "system" fn a_add(p: P) -> u32 { (*(p as *const Around)).n.fetch_add(1, Relaxed) + 1 }
unsafe extern "system" fn a_rel(p: P) -> u32 { (*(p as *const Around)).n.fetch_sub(1, Relaxed) - 1 }
static AT: Table<3> = Table(table![a_ask, a_add, a_rel]);
#[test]
fn inside_another_object() { unsafe {
    com();
    let mut a = Around { face: AT.0.as_ptr(), inner: null_mut(), n: AtomicU32::new(1) };
    let p = addr_of_mut!(a) as P;
    a.inner = make(5, p);
    for id in [APO, RT, CONFIG, EFFECTS] {
        let i = ask(p, &id);
        assert!(!i.is_null());
        assert_eq!(ask(i, &UNKNOWN), p); // it is one with the one around it
        let_go(p);
        let_go(i);
    }
    assert_eq!(a.n.load(Relaxed), 1);
    assert_eq!(f::<unsafe extern "system" fn(P) -> u32>(a.inner, 2)(a.inner), 0);
} }
/// cargo test --release -- --ignored --nocapture
#[test]
#[ignore]
fn how_fast() {
    let mut b: String = "Preamp: -3 dB\n".into();
    for i in 1..=12 { b += &format!("Filter: ON PK Fc {} Hz Gain 2 dB Q 1\n", i * 400) }
    for (n, t, rate, ch) in [("headphones 7.1 96k", b.as_str(), 96000usize, 8usize), ("headphones 48k", &b, 48000, 2), ("microphone all on 48k", "Voice: 2 3 80 1 0.5 28 2 1 -50 -14 1 -20 2 6 1 1 -20", 48000, 2), ("microphone all on 96k", "Voice: 2 3 80 1 0.5 28 2 1 -50 -14 1 -20 2 6 1 1 -20", 96000, 2)] {
        let mut e = Live::new(None, Form { rate, ch, mask: 3 }, rate / 100);
        *e.now_mut() = Engine::new(t, Form { rate, ch, mask: 3 });
        let (mut all, mut worst) = (0.0, 0.0f64);
        for i in 0..1000 { let mut x: Vec<f32> = tone(i * rate / 100, rate / 100, ch, rate as u32, 0.1); let t = Instant::now(); e.run(&mut x); let d = t.elapsed().as_secs_f64() * 1e3; all += d; worst = worst.max(d) }
        println!("{n}: {:.3} ms of 10, worst {worst:.3}", all / 1000.0);
    }
}
use crate::engine::Engine;
#[test]
fn broken_on_purpose() { assert_eq!(1, 2) }
