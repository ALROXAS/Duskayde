//! Frames of one game, from Windows' own event stream: every "show this picture" call of DirectX, and of the
//! graphics kernel for everything else (Vulkan, OpenGL). Nothing goes into the game, no other program is needed.
use crate::{game::family, gfx::wide};
use std::{collections::HashMap, ffi::c_void, mem::{size_of, zeroed}, ptr::null_mut, sync::Mutex, time::Instant};
use windows_sys::{core::GUID, Win32::{Foundation::*, System::Diagnostics::Etw::*}};

pub const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
pub const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
pub const KERNEL: GUID = GUID::from_u128(0x802ec45a_1e99_4b83_9920_87c98277ba9d);
/// Who tells us, its keyword, the numbers of its "show" events
const ASK: [(GUID, u64, &[u16]); 3] = [(DXGI, 2, &[42, 55]), (D3D9, 2, &[1]), (KERNEL, 0x800_0000, &[184])];

/// One stream of pictures: which process, through DirectX or only seen by the kernel, which swap chain
type Key = (u32, bool, u64);
struct Seen { any: Instant, own: Vec<u32>, l: HashMap<Key, Vec<i64>> } // any = when Windows last told us anything; times in 0.1 microseconds
pub struct Stats { pub fps: f32, pub ms: f32, pub low: f32, pub low01: f32, pub avg: f32, pub min: f32, pub graph: Vec<f32>, pub direct: bool }
pub struct Frames { session: Vec<u16>, on: bool, pid: u32, looked: Instant, tried: Option<Instant>, seen: &'static Mutex<Seen>, pub denied: bool, plain: bool }

#[repr(C, align(8))]
pub struct Props { pub p: EVENT_TRACE_PROPERTIES, name: [u16; 128] }
pub fn props() -> Props {
    let mut b: Props = unsafe { zeroed() };
    b.p.Wnode.BufferSize = size_of::<Props>() as u32;
    b.p.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    b
}

unsafe extern "system" fn event(e: *mut EVENT_RECORD) {
    let (e, h) = (&*e, &(*e).EventHeader);
    let seen = &*(e.UserContext as *const Mutex<Seen>);
    let is = |g: &GUID| h.ProviderId.data1 == g.data1;
    if !ASK.iter().any(|a| is(&a.0) && a.2.contains(&h.EventDescriptor.Id)) { return; }
    let at = |o: usize| if e.UserDataLength as usize >= o + 8 { (e.UserData as *const u8).add(o).cast::<u64>().read_unaligned() } else { 0 };
    let kernel = is(&KERNEL);
    if is(&DXGI) && at(8) & 1 != 0 { return; } // only a test, shows nothing
    let mut s = seen.lock().unwrap();
    s.any = Instant::now();
    if !s.own.contains(&h.ProcessId) { return; }
    let l = s.l.entry((h.ProcessId, !kernel, at(0))).or_default();
    if l.len() >= 8000 { l.drain(..2000); }
    l.push(h.TimeStamp);
}

impl Frames {
    pub unsafe fn new(session: &str) -> Frames {
        let seen = Box::leak(Box::new(Mutex::new(Seen { any: Instant::now(), own: vec![], l: HashMap::new() }))); // the reading thread may outlive us
        let f = Frames { session: wide(session), on: false, pid: 0, looked: Instant::now(), tried: None, seen, denied: false, plain: false };
        f.control(EVENT_TRACE_CONTROL_STOP); // left over from a hard stop
        f
    }
    unsafe fn control(&self, what: u32) { let mut b = props(); ControlTraceW(zeroed(), self.session.as_ptr(), &mut b.p, what); }

    unsafe fn start(&mut self) {
        self.tried = Some(Instant::now());
        self.seen.lock().unwrap().any = Instant::now();
        let mut b = props();
        b.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        b.p.Wnode.ClientContext = 1; // the precise clock
        (b.p.BufferSize, b.p.MinimumBuffers, b.p.MaximumBuffers, b.p.FlushTimer) = (16, 16, 64, 1);
        b.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        let mut h = zeroed();
        let r = StartTraceW(&mut h, self.session.as_ptr(), &mut b.p);
        self.denied = r == ERROR_ACCESS_DENIED;
        if r != 0 { return; }
        for (g, key, ids) in ASK { // Windows hands over only these few events
            #[repr(C)] struct Ids { on: u8, pad: u8, n: u16, l: [u16; 4] }
            let mut f = Ids { on: 1, pad: 0, n: ids.len() as u16, l: [0; 4] };
            f.l[..ids.len()].copy_from_slice(ids);
            let mut d = EVENT_FILTER_DESCRIPTOR { Ptr: &f as *const _ as u64, Size: 4 + 2 * ids.len() as u32, Type: EVENT_FILTER_TYPE_EVENT_ID };
            let mut p: ENABLE_TRACE_PARAMETERS = zeroed();
            (p.Version, p.EnableFilterDesc, p.FilterDescCount) = (ENABLE_TRACE_PARAMETERS_VERSION_2, &mut d, !self.plain as u32);
            if self.plain { p.EnableFilterDesc = null_mut() }
            EnableTraceEx2(h, &g, EVENT_CONTROL_CODE_ENABLE_PROVIDER, 5, key, 0, 0, &p);
        }
        let mut log: EVENT_TRACE_LOGFILEW = zeroed();
        log.LoggerName = self.session.as_mut_ptr();
        log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(event);
        log.Context = self.seen as *const _ as *mut c_void;
        let t = OpenTraceW(&mut log);
        if t.Value == u64::MAX { self.control(EVENT_TRACE_CONTROL_STOP); return; }
        std::thread::spawn(move || { ProcessTrace(&t, 1, null_mut(), null_mut()); CloseTrace(t); }); // ends by itself when the session stops
        self.on = true;
    }

    /// Measures this program; 0 = nothing (and nothing runs).
    pub unsafe fn target(&mut self, pid: u32) {
        if pid == 0 { if self.on { self.stop() } return; }
        if pid != self.pid || self.looked.elapsed().as_secs() >= 5 { // what it starts later counts too
            let own = family(pid);
            let mut s = self.seen.lock().unwrap();
            if pid != self.pid { s.l.clear() }
            s.own = own;
            (self.pid, self.looked) = (pid, Instant::now());
        }
        // The desktop itself always draws. Not a word from anyone = Windows' filter hangs (seen with other FPS counters running): once more without it.
        if self.on && self.seen.lock().unwrap().any.elapsed().as_secs() >= if self.plain { 15 } else { 4 } {
            self.control(EVENT_TRACE_CONTROL_STOP);
            (self.on, self.plain) = (false, true);
            self.start();
        }
        if self.on { self.control(EVENT_TRACE_CONTROL_FLUSH) } // now, not once a second
        else if self.tried.is_none_or(|t| t.elapsed().as_secs() >= if self.denied { 60 } else { 10 }) { self.start() }
    }
    /// The program it measures right now, 0 = none
    pub fn of(&self) -> u32 { if self.on { self.pid } else { 0 } }
    pub unsafe fn stop(&mut self) {
        if self.on { self.control(EVENT_TRACE_CONTROL_STOP) }
        (self.on, self.pid, self.tried) = (false, 0, None);
        let mut s = self.seen.lock().unwrap();
        s.own.clear();
        s.l.clear();
    }

    /// Pictures this very program (not a helper of it) showed in the last second
    pub fn own_rate(&self) -> usize {
        let now = unsafe { let mut t = 0i64; windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime(&mut t as *mut i64 as *mut FILETIME); t };
        let s = self.seen.lock().unwrap();
        s.l.iter().filter(|(k, _)| k.0 == self.pid).map(|(_, l)| l.len() - l.partition_point(|t| now - t > 10_000_000)).max().unwrap_or(0)
    }
    /// The frames of the last second of the game, so bursts of events never make the number jump.
    pub fn stats(&self) -> Option<Stats> {
        let mut s = self.seen.lock().unwrap();
        let now = s.l.values().filter_map(|l| l.last()).max().copied()?;
        s.l.retain(|_, l| now - l[l.len() - 1] < 100_000_000); // closed pictures: forgotten after 10 s
        // A game can show more than one picture. First its own process, through DirectX, then the rest; the busiest of those.
        let busy = |l: &[i64]| l.len() - l.partition_point(|t| now - t > 20_000_000);
        let (key, l) = s.l.iter().filter(|(_, l)| busy(l) >= 3).max_by_key(|(k, l)| (k.0 == self.pid && busy(l) >= 10, k.1 && busy(l) >= 10, k.0 == self.pid, busy(l)))?;
                let age = unsafe { let mut t = 0i64; windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime(&mut t as *mut i64 as *mut FILETIME); t - l[l.len() - 1] };
        if age > 30_000_000 { return None; } // nothing for 3 s
        let back = || l.windows(2).rev().map(|w| (w[1] - w[0]) as f32 / 10_000.0);
        let take = |most: f32| { let mut sum = 0.0; back().take_while(|ms| { let go = sum < most; sum += ms; go }).collect::<Vec<f32>>() };
        let sec = take(1000.0);
        let ms = sec.iter().sum::<f32>() / sec.len() as f32;
        let mut half = take(30000.0); // half a minute, slowest first
        half.sort_by(|a, b| b.total_cmp(a));
        let low = |part: usize| { let k = (half.len() / part).max(1); 1000.0 * k as f32 / half[..k].iter().sum::<f32>().max(0.001) };
        let (low, low01) = (low(100), low(1000));
        let avg = 1000.0 * half.len() as f32 / half.iter().sum::<f32>().max(0.001);
        let min = 1000.0 / half.first().copied().unwrap_or(ms).max(0.001);
        let mut graph: Vec<f32> = back().take(120).collect();
        graph.reverse();
        Some(Stats { fps: 1000.0 / ms.max(0.001), ms, low, low01, avg, min, graph, direct: key.1 })
    }
}
impl Drop for Frames { fn drop(&mut self) { unsafe { self.stop() } } }

#[cfg(test)]
mod tests {
    use super::*;
    /// FPS_TEST = a script that draws exactly 100 pictures a second, itself or ("child") in a helper process
    #[test]
    fn counts_frames() {
        let Ok(s) = std::env::var("FPS_TEST") else { return };
        unsafe {
            for (kind, wait) in [("self", 4), ("child", 4)] {
                let mut c = crate::extras::hidden("python").arg(&s).args((kind == "child").then_some(kind)).spawn().unwrap();
                std::thread::sleep(std::time::Duration::from_secs(1));
                let mut f = Frames::new("DuskaydeUnitFPS");
                for i in 0..wait * 2 {
                    f.target(c.id());
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    if i % 2 == 1 { println!("{kind} denied={} {:?}", f.denied, f.stats().map(|s| (s.fps, s.ms, s.low, s.graph.len()))) }
                }
                let fps = f.stats().map(|s| s.fps);
                f.stop();
                for p in family(c.id()).into_iter().rev() { let _ = crate::extras::hidden("taskkill").args(["/f", "/pid", &p.to_string()]).output(); }
                let _ = c.wait();
                assert!(fps.is_some_and(|x| (95.0..105.0).contains(&x)), "{kind}: {fps:?}");
            }
        }
    }
    /// FPS_PID = a running program: goes on counting after Windows fell silent
    #[test]
    fn wakes_up() {
        let Ok(p) = std::env::var("FPS_PID") else { return };
        unsafe {
            let mut f = Frames::new("DuskaydeUnitWake");
            let mut l = vec![];
            for i in 0..22 {
                f.target(p.parse().unwrap());
                if i == 5 { // silence: the session lives, but nobody talks to it
                    let mut b = props();
                    ControlTraceW(zeroed(), f.session.as_ptr(), &mut b.p, EVENT_TRACE_CONTROL_QUERY);
                    let h = CONTROLTRACE_HANDLE { Value: b.p.Wnode.Anonymous1.HistoricalContext };
                    for a in ASK { assert_eq!(EnableTraceEx2(h, &a.0, EVENT_CONTROL_CODE_DISABLE_PROVIDER, 0, 0, 0, 0, std::ptr::null()), 0) }
                }
                std::thread::sleep(std::time::Duration::from_millis(600));
                l.push(f.stats().map(|s| s.fps as u32));
            }
            println!("wake {l:?}");
            assert!(l[..6].iter().any(Option::is_some) && l[6..18].iter().any(Option::is_none) && l[21].is_some() && f.plain);
        }
    }
    /// FPS_PID = a running program: prints what it draws
    #[test]
    fn reads_program() {
        let Ok(p) = std::env::var("FPS_PID") else { return };
        unsafe {
            let mut f = Frames::new("DuskaydeUnitPid");
            for _ in 0..4 {
                f.target(p.parse().unwrap());
                std::thread::sleep(std::time::Duration::from_secs(1));
                println!("pid {p} {:?}", f.stats().map(|s| (s.fps, s.ms, s.low)));
            }
        }
    }
}
