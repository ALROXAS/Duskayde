//! Duskayde Sound: a part of the sound of Windows ("audio processing object") that is Duskayde's own. Nothing here is taken from another program.
//! It sits in one of three places of a device (each app, all together, the device itself). What was in that place before still works: it is called first.
#![allow(dead_code)]
#[path = "../../src/dsp.rs"]
mod dsp;
#[path = "../../src/rnn.rs"]
mod rnn;
fn noise() -> &'static [u8] { include_bytes!("../../src/noise.bin") }
#[path = "../../mic/src/voice.rs"]
mod voice;
mod engine;
mod eq;
use engine::{Form, Live, Text};
use std::{ffi::c_void, mem::size_of, panic::{catch_unwind, AssertUnwindSafe}, path::PathBuf, ptr::{addr_of_mut, null_mut}, sync::atomic::{AtomicU32, AtomicUsize, Ordering::*}};
#[cfg_attr(test, allow(unused_imports))]
use windows_sys::{core::GUID, Win32::System::{Com::{CoCreateInstance, CoTaskMemAlloc, CoTaskMemFree, CLSCTX_INPROC_SERVER}, Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ}}};

type P = *mut c_void;
type Hr = i32;
const OK: Hr = 0;
const FALSE: Hr = 1;
const NO_INTERFACE: Hr = 0x8000_4002u32 as i32;
const POINTER: Hr = 0x8000_4003u32 as i32;
const FAIL: Hr = 0x8000_4005u32 as i32;
const ARG: Hr = 0x8007_0057u32 as i32;
const NO_MEMORY: Hr = 0x8007_000Eu32 as i32;
const NO_CLASS: Hr = 0x8004_0111u32 as i32;
const NO_GROUP: Hr = 0x8004_0110u32 as i32;
const ALREADY: Hr = 0x887D_0001u32 as i32;
const NOT_READY: Hr = 0x887D_0002u32 as i32;
const FORMAT: Hr = 0x887D_0003u32 as i32;
const LOCKED: Hr = 0x887D_000Au32 as i32;
const CONNECTIONS: Hr = 0x887D_0007u32 as i32;
const UNLOCKED: Hr = 0x887D_0006u32 as i32;

const UNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const FACTORY: GUID = GUID::from_u128(0x00000001_0000_0000_c000_000000000046);
const APO: GUID = GUID::from_u128(0xfd7f2b29_24d0_4b5c_b177_592c39f9ca10);
const RT: GUID = GUID::from_u128(0x9e1d6a6d_ddbc_4e95_a4c7_ad64ba37846c);
const CONFIG: GUID = GUID::from_u128(0x0e5ed805_aba6_49c3_8f9a_2b8c889c4fa8);
const EFFECTS: GUID = GUID::from_u128(0x5fa00f27_add6_499a_8a9d_6b98521fa75b);
/// Duskayde Sound, by its place: 5 each app, 6 all together, 7 the device
pub const OURS: u128 = 0x6e64_5a10_3c1f_4d52_9b7e_4475736b6100;
fn ours(slot: u8) -> GUID { GUID::from_u128(OURS | slot as u128) }
fn same(a: &GUID, b: &GUID) -> bool { (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4) }

// ---------------------------------------------------------------- what Windows hands over
#[repr(C)] struct Wave { tag: u16, ch: u16, rate: u32, bytes: u32, align: u16, bits: u16, more: u16 }
#[repr(C, packed(2))] struct WaveMore { w: [u8; 18], valid: u16, mask: u32, sub: GUID }
#[repr(C)] struct Descriptor { kind: i32, buffer: usize, most: u32, form: P, sign: u32 }
#[repr(C)] struct Property { buffer: usize, frames: u32, flags: i32, sign: u32 }
#[repr(C)] struct Props { clsid: GUID, flags: i32, name: [u16; 256], copy: [u16; 256], major: u32, minor: u32, min_in: u32, max_in: u32, min_out: u32, max_out: u32, most: u32, n: u32, iid: [GUID; 1] }
#[repr(C)] struct Init { size: u32, clsid: GUID, endpoint: P, effects: P, reserved: P, devices: P }
#[repr(C)] struct Key { fmt: GUID, id: u32 }
#[repr(C)] struct Variant { vt: u16, r: [u16; 3], p: P, q: P }
const INVALID: i32 = 0;
const VALID: i32 = 1;
const SILENT: i32 = 2;

/// The n-th thing an interface can do
unsafe fn f<T: Copy>(o: P, n: usize) -> T { std::mem::transmute_copy(&*(*(o as *const *const P)).add(n)) }
unsafe fn ask(o: P, id: &GUID) -> P { let mut p = null_mut(); if o.is_null() || f::<unsafe extern "system" fn(P, *const GUID, *mut P) -> Hr>(o, 0)(o, id, &mut p) < 0 { null_mut() } else { p } }
unsafe fn let_go(o: P) { if !o.is_null() { f::<unsafe extern "system" fn(P) -> u32>(o, 2)(o); } }
unsafe fn form(t: P) -> Option<Form> {
    if t.is_null() { return None; }
    let w = f::<unsafe extern "system" fn(P) -> *const Wave>(t, 5)(t);
    if w.is_null() { return None; }
    let w1 = w.read_unaligned();
    let more = (w1.tag == 0xfffe && w1.more >= 22).then(|| (w as *const WaveMore).read_unaligned());
    let float = w1.tag == 3 || more.as_ref().is_some_and(|m| { let s = m.sub; s.data1 == 3 });
    let ok = float && w1.bits == 32 && (1..=32).contains(&w1.ch) && (4000..=768_000).contains(&w1.rate) && w1.align == w1.ch * 4;
    ok.then(|| Form { rate: w1.rate as usize, ch: w1.ch as usize, mask: more.map_or(0, |m| m.mask) })
}

// ---------------------------------------------------------------- what Duskayde wrote down for a device
#[cfg(not(test))]
fn note(sub: &str, name: &str) -> Option<String> {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (mut b, mut n) = ([0u16; 512], 1024u32);
    let k = if sub.is_empty() { r"SOFTWARE\Duskayde Sound".to_string() } else { format!(r"SOFTWARE\Duskayde Sound\{sub}") };
    if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w(&k).as_ptr(), w(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as P, &mut n) } != 0 { return None; }
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).min(512)]).trim_end_matches('\0').to_string())
}
#[cfg(test)]
fn note(sub: &str, name: &str) -> Option<String> { t::NOTES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|n| n.0 == sub && n.1 == name).map(|n| n.2.clone()) }
fn guid(s: &str) -> Option<GUID> { let h: String = s.trim().strip_prefix('{')?.strip_suffix('}')?.split('-').collect(); if h.len() == 32 { u128::from_str_radix(&h, 16).ok().map(GUID::from_u128) } else { None } }
/// The name of the device: the only thing that goes into a path, so it has to look like one
unsafe fn device(endpoint: P) -> Option<String> {
    if endpoint.is_null() { return None; }
    let key = Key { fmt: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), id: 4 };
    let mut v = Variant { vt: 0, r: [0; 3], p: null_mut(), q: null_mut() };
    if f::<unsafe extern "system" fn(P, *const Key, *mut Variant) -> Hr>(endpoint, 5)(endpoint, &key, &mut v) < 0 || v.vt != 31 || v.p.is_null() { return None; }
    let s = v.p as *const u16;
    let n = (0..64).find(|i| *s.add(*i) == 0);
    let o = n.map(|n| String::from_utf16_lossy(std::slice::from_raw_parts(s, n)).to_lowercase());
    CoTaskMemFree(v.p);
    o.filter(|s| guid(s).is_some())
}

// ---------------------------------------------------------------- the one before us
struct Child { apo: P, rt: P, config: P, locked: bool }
unsafe impl Send for Child {}
impl Child {
    unsafe fn new(id: &GUID, data: *const u8, n: u32) -> Option<Child> {
        if OURS & !0xff == u128_of(id) & !0xff { return None; } // never ourselves
        let mut p = null_mut();
        if CoCreateInstance(id, null_mut(), CLSCTX_INPROC_SERVER, &UNKNOWN, &mut p) < 0 || p.is_null() { return None; }
        let c = Child { apo: ask(p, &APO), rt: ask(p, &RT), config: ask(p, &CONFIG), locked: false };
        let_go(p);
        if c.apo.is_null() || c.rt.is_null() || c.config.is_null() { return None; }
        // it hears its own name
        let mut d = vec![0u64; (n as usize).div_ceil(8)];
        std::ptr::copy_nonoverlapping(data, d.as_mut_ptr() as *mut u8, n as usize);
        (d.as_mut_ptr() as *mut u8).add(4).cast::<GUID>().write_unaligned(*id);
        if f::<unsafe extern "system" fn(P, u32, *const u8) -> Hr>(c.apo, 6)(c.apo, n, d.as_ptr() as *const u8) < 0 { return None; }
        Some(c)
    }
    unsafe fn lock(&mut self, a: u32, i: *const *const Descriptor, b: u32, o: *const *const Descriptor) { self.locked = f::<unsafe extern "system" fn(P, u32, *const *const Descriptor, u32, *const *const Descriptor) -> Hr>(self.config, 3)(self.config, a, i, b, o) >= 0 }
    unsafe fn unlock(&mut self) { if std::mem::take(&mut self.locked) { f::<unsafe extern "system" fn(P) -> Hr>(self.config, 4)(self.config); } }
}
impl Drop for Child { fn drop(&mut self) { unsafe { self.unlock(); for p in [self.config, self.rt, self.apo] { let_go(p) } } } }
fn u128_of(g: &GUID) -> u128 { (g.data1 as u128) << 96 | (g.data2 as u128) << 80 | (g.data3 as u128) << 64 | u64::from_be_bytes(g.data4) as u128 }

// ---------------------------------------------------------------- the object
#[repr(C)]
struct Obj { face: [*const P; 5], outer: P, refs: AtomicU32, slot: u8, ready: bool, dev: Option<String>, child: Option<Child>, live: Option<Live>, ch: usize, quiet: u32 }
static ALIVE: AtomicUsize = AtomicUsize::new(0);
macro_rules! table { ($($f:expr),* $(,)?) => { [$($f as *const () as P),*] } }
#[repr(transparent)] struct Table<const N: usize>([P; N]);
unsafe impl<const N: usize> Sync for Table<N> {}
static T0: Table<3> = Table(table![own_ask, own_add, own_release]);
static T1: Table<10> = Table(table![qi::<1>, add::<1>, release::<1>, reset, latency, props, init, in_form, out_form, channels]);
static T2: Table<6> = Table(table![qi::<2>, add::<2>, release::<2>, process, frames, frames]);
static T3: Table<5> = Table(table![qi::<3>, add::<3>, release::<3>, lock, unlock]);
static T4: Table<3> = Table(table![qi::<4>, add::<4>, release::<4>]);
unsafe fn obj<const N: usize>(p: P) -> *mut Obj { (p as *mut P).sub(N) as *mut Obj }
unsafe fn face(o: *mut Obj, n: usize) -> P { (o as *mut P).add(n) as P }

unsafe extern "system" fn own_ask(p: P, id: *const GUID, out: *mut P) -> Hr {
    if out.is_null() || id.is_null() { return POINTER; }
    let o = obj::<0>(p);
    let n = match &*id { i if same(i, &UNKNOWN) => 0, i if same(i, &APO) => 1, i if same(i, &RT) => 2, i if same(i, &CONFIG) => 3, i if same(i, &EFFECTS) => 4, _ => { *out = null_mut(); return NO_INTERFACE } };
    *out = face(o, n);
    f::<unsafe extern "system" fn(P) -> u32>(*out, 1)(*out);
    OK
}
unsafe extern "system" fn own_add(p: P) -> u32 { (*obj::<0>(p)).refs.fetch_add(1, AcqRel) + 1 }
unsafe extern "system" fn own_release(p: P) -> u32 {
    let o = obj::<0>(p);
    let n = (*o).refs.fetch_sub(1, AcqRel) - 1;
    if n == 0 { let _ = catch_unwind(AssertUnwindSafe(|| drop(Box::from_raw(o)))); ALIVE.fetch_sub(1, AcqRel); }
    n
}
unsafe extern "system" fn qi<const N: usize>(p: P, id: *const GUID, out: *mut P) -> Hr { let o = (*obj::<N>(p)).outer; f::<unsafe extern "system" fn(P, *const GUID, *mut P) -> Hr>(o, 0)(o, id, out) }
unsafe extern "system" fn add<const N: usize>(p: P) -> u32 { let o = (*obj::<N>(p)).outer; f::<unsafe extern "system" fn(P) -> u32>(o, 1)(o) }
unsafe extern "system" fn release<const N: usize>(p: P) -> u32 { let o = (*obj::<N>(p)).outer; f::<unsafe extern "system" fn(P) -> u32>(o, 2)(o) }
fn safe(f: impl FnOnce() -> Hr) -> Hr { catch_unwind(AssertUnwindSafe(f)).unwrap_or(FAIL) }

unsafe extern "system" fn reset(_: P) -> Hr { OK }
unsafe extern "system" fn latency(p: P, t: *mut i64) -> Hr {
    if t.is_null() { return POINTER; }
    *t = 0;
    let o = &*obj::<1>(p);
    if let Some(c) = &o.child { if c.locked { f::<unsafe extern "system" fn(P, *mut i64) -> Hr>(c.apo, 4)(c.apo, t); } }
    OK
}
unsafe extern "system" fn props(p: P, out: *mut *mut Props) -> Hr {
    if out.is_null() { return POINTER; }
    let m = CoTaskMemAlloc(size_of::<Props>()) as *mut Props;
    *out = m;
    if m.is_null() { return NO_MEMORY; }
    let text = |s: &str| { let mut b = [0u16; 256]; for (b, c) in b.iter_mut().zip(s.encode_utf16().take(255)) { *b = c } b };
    m.write(Props { clsid: ours((*obj::<1>(p)).slot), flags: 15, name: text("Duskayde Sound"), copy: text("Duskayde"), major: 1, minor: 0, min_in: 1, max_in: 1, min_out: 1, max_out: 1, most: u32::MAX, n: 1, iid: [APO] });
    OK
}
unsafe extern "system" fn init(p: P, n: u32, d: *const u8) -> Hr {
    let o = &mut *obj::<1>(p);
    if o.ready { return ALREADY; }
    if d.is_null() || n < 20 || n > 4096 || d.cast::<u32>().read_unaligned() > n { return ARG; }
    safe(|| {
        if n as usize >= size_of::<Init>() {
            o.dev = device(d.cast::<Init>().read_unaligned().endpoint);
            o.child = o.dev.as_ref().and_then(|v| guid(&note(v, &format!("before {}", o.slot))?)).and_then(|id| Child::new(&id, d, n));
        }
        o.ready = true;
        OK
    })
}
unsafe fn one_form(other: P, want: P, got: *mut P) -> Hr {
    if want.is_null() || got.is_null() { return POINTER; }
    *got = null_mut();
    let give = |t: P, r| { f::<unsafe extern "system" fn(P) -> u32>(t, 1)(t); *got = t; r };
    match (form(want), form(other)) {
        (Some(a), Some(b)) if (a.rate, a.ch) != (b.rate, b.ch) => give(other, FALSE), // what goes in comes out
        (Some(_), _) => give(want, OK),
        (None, Some(_)) => give(other, FALSE),
        _ => FORMAT,
    }
}
unsafe extern "system" fn in_form(_: P, other: P, want: P, got: *mut P) -> Hr { one_form(other, want, got) }
unsafe extern "system" fn out_form(_: P, other: P, want: P, got: *mut P) -> Hr { one_form(other, want, got) }
unsafe extern "system" fn channels(p: P, n: *mut u32) -> Hr { if n.is_null() { return POINTER; } let o = &*obj::<1>(p); if o.live.is_none() { return UNLOCKED; } *n = o.ch as u32; OK }

unsafe extern "system" fn lock(p: P, a: u32, i: *const *const Descriptor, b: u32, out: *const *const Descriptor) -> Hr {
    let o = &mut *obj::<3>(p);
    if !o.ready { return NOT_READY; }
    if o.live.is_some() { return LOCKED; }
    if a != 1 || b != 1 { return CONNECTIONS; }
    if i.is_null() || out.is_null() || (*i).is_null() || (*out).is_null() { return POINTER; }
    let (x, y) = (&**i, &**out);
    let (Some(fx), Some(fy)) = (form(x.form), form(y.form)) else { return FORMAT };
    if (fx.rate, fx.ch) != (fy.rate, fy.ch) { return FORMAT; }
    safe(|| {
        if let Some(c) = &mut o.child { c.lock(a, i, b, out) }
        let text = o.dev.as_ref().and_then(|d| Some(Text(PathBuf::from(note("", "Folder")?).join(format!("{d}.txt")))));
        o.ch = fx.ch;
        o.quiet = 0;
        o.live = Some(Live::new(text, fx, x.most.min(1 << 20) as usize));
        OK
    })
}
unsafe extern "system" fn unlock(p: P) -> Hr {
    let o = &mut *obj::<3>(p);
    if o.live.is_none() { return UNLOCKED; }
    safe(|| { o.live = None; if let Some(c) = &mut o.child { c.unlock() } OK })
}
unsafe extern "system" fn frames(_: P, n: u32) -> u32 { n }
unsafe extern "system" fn process(p: P, a: u32, i: *const *mut Property, b: u32, out: *const *mut Property) {
    if a == 0 || b == 0 || i.is_null() || out.is_null() || (*i).is_null() || (*out).is_null() { return; }
    let o = &mut *obj::<2>(p);
    let y = *out;
    let (from, n, mut flags) = ((**i).buffer, (**i).frames, (**i).flags);
    let len = n as usize * o.ch;
    let c = o.child.as_ref().filter(|c| c.locked);
    if let Some(c) = c {
        f::<unsafe extern "system" fn(P, u32, *const *mut Property, u32, *const *mut Property)>(c.rt, 3)(c.rt, a, i, b, out);
        flags = (*y).flags;
        if (*y).frames != n { return; }
    } else {
        (*y).frames = n;
        (*y).flags = flags;
        if flags == VALID && from != 0 && (*y).buffer != 0 && from != (*y).buffer { std::ptr::copy(from as *const f32, (*y).buffer as *mut f32, len) }
    }
    let Some(live) = &mut o.live else { return };
    if flags == INVALID || len == 0 || (*y).buffer == 0 { return; }
    let x = std::slice::from_raw_parts_mut((*y).buffer as *mut f32, len);
    if flags == SILENT {
        // the end of a sound still has to ring out; after that nothing is to do
        if o.quiet > 200 && live.new_is_none() { return; }
        x.fill(0.0);
    } else { o.quiet = 0 }
    live.run(x);
    if flags == SILENT { if x.iter().all(|x| x.abs() < 1e-6) { o.quiet += 1 } else { o.quiet = 0; (*y).flags = VALID } }
}

// ---------------------------------------------------------------- the door
#[repr(C)] struct Factory { face: *const P, slot: u8 }
unsafe impl Sync for Factory {}
static FT: Table<5> = Table(table![f_ask, one, one, f_make, f_lock]);
static F: [Factory; 3] = [Factory { face: FT.0.as_ptr(), slot: 5 }, Factory { face: FT.0.as_ptr(), slot: 6 }, Factory { face: FT.0.as_ptr(), slot: 7 }];
unsafe extern "system" fn one(_: P) -> u32 { 1 }
unsafe extern "system" fn f_ask(p: P, id: *const GUID, out: *mut P) -> Hr {
    if out.is_null() || id.is_null() { return POINTER; }
    let ok = same(&*id, &UNKNOWN) || same(&*id, &FACTORY);
    *out = if ok { p } else { null_mut() };
    if ok { OK } else { NO_INTERFACE }
}
unsafe extern "system" fn f_lock(_: P, on: i32) -> Hr { if on != 0 { ALIVE.fetch_add(1, AcqRel); } else { ALIVE.fetch_sub(1, AcqRel); } OK }
unsafe extern "system" fn f_make(p: P, outer: P, id: *const GUID, out: *mut P) -> Hr {
    if out.is_null() || id.is_null() { return POINTER; }
    *out = null_mut();
    if !outer.is_null() && !same(&*id, &UNKNOWN) { return NO_GROUP; }
    let o = Box::into_raw(Box::new(Obj { face: [T0.0.as_ptr(), T1.0.as_ptr(), T2.0.as_ptr(), T3.0.as_ptr(), T4.0.as_ptr()], outer, refs: AtomicU32::new(1), slot: (*(p as *const Factory)).slot, ready: false, dev: None, child: None, live: None, ch: 0, quiet: 0 }));
    if outer.is_null() { addr_of_mut!((*o).outer).write(o as P) }
    ALIVE.fetch_add(1, AcqRel);
    let r = own_ask(o as P, id, out);
    own_release(o as P);
    r
}
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(class: *const GUID, id: *const GUID, out: *mut P) -> Hr {
    if class.is_null() || out.is_null() { return POINTER; }
    *out = null_mut();
    static QUIET: std::sync::Once = std::sync::Once::new();
    if !cfg!(test) { QUIET.call_once(|| std::panic::set_hook(Box::new(|_| {}))) }
    match F.iter().find(|x| same(&*class, &ours(x.slot))) { Some(x) => f_ask(x as *const Factory as P, id, out), None => NO_CLASS }
}
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> Hr { if ALIVE.load(Acquire) == 0 { OK } else { FALSE } }

#[cfg(test)]
mod t;
