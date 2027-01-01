//! The sound of this PC: how loud, is the microphone off, where the sound comes out. Windows tells us when one of them changes, nobody asks
//! again and again. A thread of its own does the work; the notch gets a message. A test reads and writes a list on paper instead.
use crate::{gfx::{wide, Com, Ptr}, media, vc};
use std::{collections::HashSet, ptr::null_mut, sync::{atomic::{AtomicIsize, Ordering::Relaxed}, mpsc::{channel, Sender}, Mutex}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{Foundation::HWND, System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree}, UI::WindowsAndMessaging::PostMessageW}};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Out { pub id: String, pub name: String, pub kind: String, pub worn: bool } // worn: headphones or a headset
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ears { pub vol: Option<(i32, bool)>, pub mic: Option<bool>, pub out: String, pub outs: Vec<Out> } // vol in %, muted; mic: true = silent, None = no microphone
static NOW: Mutex<Option<Ears>> = Mutex::new(None);
pub fn now() -> Option<Ears> { if let Some(d) = crate::tune::test() { on_paper(&d, None) } NOW.lock().unwrap().clone() }
#[derive(Clone, PartialEq, Debug)]
pub enum Do { Mic, Out(String), Loud, Things } // the last two come from Windows: louder or quieter, another device
static LINE: Mutex<Option<Sender<Do>>> = Mutex::new(None);
static WHO: AtomicIsize = AtomicIsize::new(0);
static MSG: AtomicIsize = AtomicIsize::new(0);

pub const MMENUM: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
pub const IENUM: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const IVOL: GUID = GUID::from_u128(0x5cdf2c82_841e_4546_9722_0cf74078229a);
const METER: GUID = GUID::from_u128(0xc02216f6_8c67_4b5b_9d00_d008e73e0064);
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IPOLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

// ---------------------------------------------------------------- what Windows calls
#[repr(C)] struct Seen { vt: &'static [usize; 8] }
struct Table(std::sync::OnceLock<([usize; 8], [usize; 8])>);
static TABLES: Table = Table(std::sync::OnceLock::new());
unsafe extern "system" fn qi(t: Ptr, i: *const GUID, o: *mut Ptr) -> i32 {
    if matches!((*i).data1, 0 | 0x657804fa | 0x7991eec9) { *o = t; 0 } else { *o = null_mut(); 0x80004002u32 as i32 }
}
unsafe extern "system" fn one(_: Ptr) -> u32 { 1 }
fn tell(d: Do) { if let Some(t) = &*LINE.lock().unwrap() { let _ = t.send(d); } }
unsafe extern "system" fn loud(_: Ptr, _: Ptr) -> i32 { tell(Do::Loud); 0 }
unsafe extern "system" fn state(_: Ptr, _: Ptr, _: u32) -> i32 { tell(Do::Things); 0 }
unsafe extern "system" fn thing(_: Ptr, _: Ptr) -> i32 { tell(Do::Things); 0 }
unsafe extern "system" fn default(_: Ptr, _: i32, _: i32, _: Ptr) -> i32 { tell(Do::Things); 0 }
unsafe extern "system" fn value(_: Ptr, _: Ptr, _: Key) -> i32 { 0 }
fn tables() -> &'static ([usize; 8], [usize; 8]) {
    TABLES.0.get_or_init(|| ([qi as *const () as usize, one as *const () as usize, one as *const () as usize, loud as *const () as usize, 0, 0, 0, 0], [qi as *const () as usize, one as *const () as usize, one as *const () as usize, state as *const () as usize, thing as *const () as usize, thing as *const () as usize, default as *const () as usize, value as *const () as usize]))
}

// ---------------------------------------------------------------- devices
#[derive(Clone, Copy)] #[repr(C)] struct Key { id: GUID, n: u32 }
const NAME: Key = Key { id: GUID::from_u128(0x026e516e_b814_414b_83cd_856d6fef4822), n: 2 }; // of the device
const KIND: Key = Key { id: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), n: 2 }; // "Headphones"
const FORM: Key = Key { id: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), n: 0 };
#[repr(C)] struct Value { kind: u16, _r: [u16; 3], v: usize, _b: usize }
pub unsafe fn made(class: &GUID, iid: &GUID) -> Option<Com> { let mut p = null_mut(); (CoCreateInstance(class, null_mut(), 23, iid, &mut p) >= 0 && !p.is_null()).then(|| Com(p)) }
pub unsafe fn first(e: &Com, flow: i32) -> Option<Com> { let mut d = null_mut(); (vc!(e.0, 4, (i32, i32, *mut Ptr) -> i32; flow, 0, &mut d) >= 0 && !d.is_null()).then(|| Com(d)) }
unsafe fn all(e: &Com, flow: i32) -> Vec<Com> {
    let (mut l, mut n) = (null_mut(), 0u32);
    if vc!(e.0, 3, (i32, u32, *mut Ptr) -> i32; flow, 1, &mut l) < 0 || l.is_null() { return vec![]; }
    let l = Com(l);
    vc!(l.0, 3, (*mut u32) -> i32; &mut n);
    (0..n).filter_map(|i| { let mut d = null_mut(); (vc!(l.0, 4, (u32, *mut Ptr) -> i32; i, &mut d) >= 0 && !d.is_null()).then(|| Com(d)) }).collect()
}
unsafe fn string(p: *const u16) -> String { let n = (0..2000).take_while(|i| *p.add(*i) != 0).count(); String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) }
pub unsafe fn id(d: &Com) -> String {
    let mut p: *mut u16 = null_mut();
    if vc!(d.0, 5, (*mut *mut u16) -> i32; &mut p) < 0 || p.is_null() { return String::new(); }
    let s = string(p);
    CoTaskMemFree(p as _);
    s
}
unsafe fn about(d: &Com) -> Out {
    let mut st = null_mut();
    let id = id(d);
    if vc!(d.0, 4, (u32, *mut Ptr) -> i32; 0, &mut st) < 0 || st.is_null() { return Out { id, name: "Sound".into(), ..Out::default() }; }
    let st = Com(st);
    let get = |k: &Key| { let mut v = Value { kind: 0, _r: [0; 3], v: 0, _b: 0 }; vc!(st.0, 5, (*const Key, *mut Value) -> i32; k, &mut v); v };
    let text = |k: &Key| { let v = get(k); if v.kind == 31 && v.v != 0 { let s = string(v.v as *const u16); CoTaskMemFree(v.v as _); s } else { String::new() } };
    let form = get(&FORM);
    Out { id, name: text(&NAME), kind: text(&KIND), worn: form.kind == 19 && matches!(form.v as u32, 3 | 5) }
}
pub unsafe fn part(d: &Com, iid: &GUID) -> Option<Com> { let mut p = null_mut(); (vc!(d.0, 3, (*const GUID, u32, Ptr, *mut Ptr) -> i32; iid, 23, null_mut(), &mut p) >= 0 && !p.is_null()).then(|| Com(p)) }
unsafe fn silent(v: &Com) -> bool { let mut m = 0i32; vc!(v.0, 15, (*mut i32) -> i32; &mut m); m != 0 }

/// As Windows shows it: "SteelSeries Sonar - Microphone (SteelSeries Sonar Virtual Audio Device)". The part in brackets is the same for all of a mixer
pub fn full(kind: &str, name: &str) -> String { if kind.is_empty() || name.contains(kind) { name.into() } else { format!("{kind} ({name})") } }
/// Every place sound comes out of: its id, its name, and who plays there
pub unsafe fn outs() -> Vec<(String, String, Option<Com>)> {
    let Some(e) = made(&MMENUM, &IENUM) else { return vec![] };
    all(&e, 0).iter().map(|d| { let o = about(d); (o.id, full(&o.kind, &o.name), part(d, &media::MANAGER)) }).collect()
}
/// Every microphone at once: a program may use another one than Windows does. Those that were silent before stay so
unsafe fn mics(e: &Com, off: bool, before: &mut HashSet<String>) {
    let main = first(e, 1).map_or(String::new(), |d| id(&d));
    if off { before.clear() }
    for d in all(e, 1) {
        let (Some(v), i) = (part(&d, &IVOL), id(&d)) else { continue };
        if off && silent(&v) { before.insert(i); continue; }
        if !off && i != main && before.contains(&i) { continue; }
        vc!(v.0, 14, (i32, *const GUID) -> i32; off as i32, std::ptr::null());
    }
}
/// The same as picking it in Windows' own sound settings
unsafe fn choose(i: &str) { if let Some(p) = made(&POLICY, &IPOLICY) { let t = wide(i); for role in 0..3 { vc!(p.0, 13, (*const u16, i32) -> i32; t.as_ptr(), role); } } }

fn on_paper(d: &std::path::Path, x: Option<Do>) {
    let f = d.join("ears.txt");
    let t = std::fs::read_to_string(&f).unwrap_or_default();
    let mut l = t.lines();
    let Some((mic, out)) = l.next().and_then(|x| x.split_once('|')) else { return };
    let (mut mic, mut out, rest) = (mic == "1", out.to_string(), l.collect::<Vec<_>>());
    match x { Some(Do::Mic) => mic = !mic, Some(Do::Out(i)) => out = i, _ => {} }
    let outs = rest.iter().filter_map(|l| { let p: Vec<&str> = l.split('|').collect(); Some(Out { id: p.first()?.to_string(), name: p.get(1)?.to_string(), kind: p.get(2)?.to_string(), worn: *p.get(3)? == "1" }) }).collect();
    let _ = std::fs::write(&f, format!("{}|{out}\n{}", mic as u8, rest.join("\n")));
    *NOW.lock().unwrap() = Some(Ears { vol: unsafe { media::volume() }.map(|v| ((v.0 * 100.0).round() as i32, v.1)), mic: Some(mic), out, outs });
}

/// From now on window h hears message m when something changed
pub fn start(h: HWND, m: u32) {
    WHO.store(h as isize, Relaxed);
    MSG.store(m as isize, Relaxed);
    if crate::tune::test().is_some() { return ask(Do::Things); }
    let mut l = LINE.lock().unwrap();
    if l.is_some() { drop(l); return ask(Do::Things); }
    let (tx, rx) = channel::<Do>();
    let _ = tx.send(Do::Things);
    *l = Some(tx);
    std::thread::spawn(move || unsafe {
        CoInitializeEx(std::ptr::null(), 0);
        let t = tables();
        let (hears, sees): (&'static Seen, &'static Seen) = (Box::leak(Box::new(Seen { vt: &t.0 })), Box::leak(Box::new(Seen { vt: &t.1 })));
        let Some(e) = made(&MMENUM, &IENUM) else { return };
        vc!(e.0, 6, (*const Seen) -> i32; sees);
        let (mut out, mut mic): (Option<Com>, Option<Com>) = (None, None);
        let (mut names, mut outs, mut before) = (String::new(), vec![], HashSet::new());
        while let Ok(x) = rx.recv() {
            let mut l = vec![x];
            if matches!(l[0], Do::Things) { std::thread::sleep(Duration::from_millis(250)) } // they come in a row
            while let Ok(y) = rx.try_recv() { if !l.contains(&y) || y == Do::Mic { l.push(y) } }
            let mut new = l.contains(&Do::Things);
            for x in &l { match x {
                Do::Mic => if let Some(v) = &mic { mics(&e, !silent(v), &mut before) },
                Do::Out(i) => { choose(i); new = true }
                _ => {}
            } }
            if new {
                for v in [&out, &mic].into_iter().flatten() { vc!(v.0, 4, (*const Seen) -> i32; hears); }
                let d = first(&e, 0);
                names = d.as_ref().map_or(String::new(), |d| id(d));
                (out, mic) = (d.and_then(|d| part(&d, &IVOL)), first(&e, 1).and_then(|d| part(&d, &IVOL)));
                for v in [&out, &mic].into_iter().flatten() { vc!(v.0, 3, (*const Seen) -> i32; hears); }
                outs = all(&e, 0).iter().map(|d| about(d)).collect();
            }
            let vol = out.as_ref().map(|v| { let mut x = 0f32; vc!(v.0, 9, (*mut f32) -> i32; &mut x); ((x * 100.0).round() as i32, silent(v)) });
            *NOW.lock().unwrap() = Some(Ears { vol, mic: mic.as_ref().map(|m| silent(m)), out: names.clone(), outs: outs.clone() });
            knock();
        }
    });
}
fn knock() { let h = WHO.load(Relaxed); if h != 0 { unsafe { PostMessageW(h as HWND, MSG.load(Relaxed) as u32, 0, 0); } } }
pub fn stop() { WHO.store(0, Relaxed) }
/// The strip in the taskbar listens only when nobody else does
pub fn free() -> bool { WHO.load(Relaxed) == 0 }
pub fn leave(h: HWND) { let _ = WHO.compare_exchange(h as isize, 0, Relaxed, Relaxed); }
pub fn ask(d: Do) { if let Some(t) = crate::tune::test() { on_paper(&t, Some(d)); knock() } else { tell(d) } }

/// How loud it is at this moment, 0 to 1. Only for the thread of the windows
pub unsafe fn peak(from: Instant) -> f32 {
    if crate::tune::test().is_some() { return 0.55 + 0.35 * (from.elapsed().as_secs_f32() * 3.0).sin(); }
    thread_local! { static M: std::cell::RefCell<(String, Option<Com>)> = const { std::cell::RefCell::new((String::new(), None)) }; }
    let out = NOW.lock().unwrap().as_ref().map_or(String::new(), |e| e.out.clone());
    M.with(|m| {
        let mut m = m.borrow_mut();
        if m.0 != out { *m = (out, made(&MMENUM, &IENUM).and_then(|e| first(&e, 0)).and_then(|d| part(&d, &METER))) }
        let mut x = 0f32;
        if let Some(v) = &m.1 { if vc!(v.0, 3, (*mut f32) -> i32; &mut x) < 0 { m.0 = "gone".into() } }
        x.clamp(0.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// By hand: does Windows answer? Only looks, changes nothing
    #[test]
    #[ignore]
    fn real() {
        unsafe {
            start(null_mut(), 0);
            std::thread::sleep(Duration::from_millis(1200));
            let e = now().unwrap();
            println!("EARS vol {:?} mic {:?} outs {} default known {} worn {:?}", e.vol, e.mic, e.outs.len(), e.outs.iter().any(|o| o.id == e.out), e.outs.iter().map(|o| (o.name.len(), o.kind.len(), o.worn)).collect::<Vec<_>>());
            CoInitializeEx(std::ptr::null(), 0);
            println!("EARS switch there {} peak {:.3}", made(&POLICY, &IPOLICY).is_some(), peak(Instant::now()));
        }
    }
}
