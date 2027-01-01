//! What a game draws with: DirectX 9 - 12, Vulkan, OpenGL. We ask Windows which programs use the files of each of them. That works
//! for a game that runs as administrator too, and the game itself is never opened, read or touched.
//! Many games load more than one of them: a Vulkan game with frame generation hands its pictures over through DirectX 12, a DirectX
//! game loads Vulkan for nothing. Then the files don't tell, and we measure for a second whose work the graphics card gets.
use crate::{fps::{props, D3D9, DXGI, KERNEL}, game::family, gfx::wide};
use std::{collections::HashMap, ffi::c_void, mem::zeroed, path::{Path, PathBuf}, ptr::{null, null_mut}, sync::Mutex, time::Instant};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::{Diagnostics::Etw::*, Threading::*}};

#[link(name = "ntdll")]
extern "system" { fn NtQueryInformationFile(h: HANDLE, io: *mut [usize; 2], to: *mut c_void, len: u32, what: i32) -> i32; }

/// The programs that use this file right now
fn users(p: &Path) -> Vec<u32> {
    unsafe {
        let h = CreateFileW(wide(&p.to_string_lossy()).as_ptr(), FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, 0, null_mut());
        if h == INVALID_HANDLE_VALUE { return vec![]; }
        let (mut b, mut io) = (vec![0usize; 4096], [0usize; 2]);
        let r = NtQueryInformationFile(h, &mut io, b.as_mut_ptr() as *mut c_void, (b.len() * 8) as u32, 47); // FileProcessIdsUsingFileInformation
        CloseHandle(h);
        if r != 0 { return vec![]; }
        let n = (b[0] as u32 as usize).min(b.len() - 1);
        b[1..=n].iter().map(|x| *x as u32).collect()
    }
}
/// Where a program lies; Windows tells it for every program
fn folder(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return None; }
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0;
        CloseHandle(h);
        Path::new(&String::from_utf16_lossy(&b[..if ok { n as usize } else { 0 }])).parent().map(Path::to_path_buf)
    }
}

/// What one program gave the graphics card in the time we watched
#[derive(Default, Debug)]
struct Work { shows: u32, by: HashMap<u64, Queue>, show: Vec<u64>, hands: HashMap<u32, u32>, showers: Vec<u32>, inside: HashMap<u32, bool>, callers: Vec<u32> }
/// One queue of work: how much, whether DirectX filled it, from which threads
#[derive(Default, Debug)]
struct Queue { n: u32, dx: bool, from: Vec<u32> }
impl Work {
    /// A bundle of work reaches the card. `by`: its queue (context); the one that shows pictures is DirectX' own
    fn packet(&mut self, thread: u32, by: u64, kind: u32, present: bool) {
        if present {
            self.shows += 1;
            if !self.show.contains(&by) { self.show.push(by) }
            if !self.showers.contains(&thread) { self.showers.push(thread) }
        } else if kind == 0 {
            let dx = self.inside.get(&thread) == Some(&true);
            let w = self.by.entry(by).or_default();
            w.n += 1;
            w.dx |= dx;
            if !w.from.contains(&thread) { w.from.push(thread) }
        }
    }
    fn dx12(&mut self, thread: u32, begins: bool) {
        self.inside.insert(thread, begins);
        if begins { *self.hands.entry(thread).or_default() += 1 }
    }
    /// DirectX' own "show this picture" begins or ends: what it still had to draw goes to the card in between
    fn show(&mut self, thread: u32, begins: bool) {
        self.inside.insert(thread, begins);
        if !self.callers.contains(&thread) { self.callers.push(thread) }
    }
    /// Some(true) = DirectX only carries the pictures to the screen, something else draws them. None = too little to say
    fn carried(&self) -> Option<bool> {
        if self.shows < 10 { return None; }
        // some drivers of DirectX 9 - 11 work on a thread of their own: then that one shows the pictures, not the one that asked for it
        let driver = |w: &Queue| w.from.iter().any(|t| self.showers.contains(t) && !self.callers.contains(t));
        let other: u32 = self.by.iter().filter(|(c, w)| !w.dx && !self.show.contains(c) && !driver(w)).map(|(_, w)| w.n).sum();
        // a DirectX 12 game gives its work from its own drawing threads; a carrier only from the one that shows the picture
        let all: u32 = self.hands.values().sum();
        let there: u32 = self.hands.iter().filter(|(t, _)| self.showers.contains(t)).map(|(_, n)| n).sum();
        Some(other >= 10 && other * 5 >= self.shows && there * 20 >= all * 19)
    }
}
static WORK: Mutex<Option<HashMap<u32, Work>>> = Mutex::new(None);
const DX12: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x5d8087dd_3a9b_4f56_90df_49196cdc4f11);
unsafe extern "system" fn heard(e: *mut EVENT_RECORD) {
    let (e, h) = (&*e, &(*e).EventHeader);
    let id = h.EventDescriptor.Id;
    let mut w = WORK.lock().unwrap();
    let Some(w) = w.as_mut().and_then(|w| w.get_mut(&h.ProcessId)) else { return };
    if h.ProviderId.data1 == DX12.data1 {
        if matches!(id, 139 | 140) { w.dx12(h.ThreadId, id == 139) }
    } else if h.ProviderId.data1 == DXGI.data1 {
        if matches!(id, 42 | 43 | 55 | 56) { w.show(h.ThreadId, matches!(id, 42 | 55)) }
    } else if h.ProviderId.data1 == D3D9.data1 {
        if matches!(id, 1 | 2) { w.show(h.ThreadId, id == 1) }
    } else if h.ProviderId.data1 == KERNEL.data1 && id == 178 && e.UserDataLength >= 36 {
        let at = |o: usize| (e.UserData as *const u8).add(o);
        w.packet(h.ThreadId, at(0).cast::<u64>().read_unaligned(), at(8).cast::<u32>().read_unaligned(), at(32).cast::<u32>().read_unaligned() != 0);
    }
}
/// Watches these programs for a moment. `plain`: without Windows' filter, which hangs beside some other FPS counters
unsafe fn watch(pids: &[u32], plain: bool) -> HashMap<u32, Work> {
    let mut name = wide(if cfg!(test) { "DuskaydeUnitWho" } else { "DuskaydeWho" });
    let stop = |name: &[u16]| { let mut b = props(); ControlTraceW(zeroed(), name.as_ptr(), &mut b.p, EVENT_TRACE_CONTROL_STOP); };
    stop(&name); // left over from a hard stop
    let mut b = props();
    b.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    b.p.Wnode.ClientContext = 1;
    (b.p.BufferSize, b.p.MinimumBuffers, b.p.MaximumBuffers, b.p.FlushTimer) = (64, 32, 128, 1);
    b.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    let mut s = zeroed();
    if StartTraceW(&mut s, name.as_ptr(), &mut b.p) != 0 { return HashMap::new(); }
    *WORK.lock().unwrap() = Some(pids.iter().map(|p| (*p, Work::default())).collect());
    for (g, key, ids) in [(KERNEL, 1u64, &[178u16][..]), (DX12, 2, &[139, 140]), (DXGI, 2, &[42, 43, 55, 56]), (D3D9, 2, &[1, 2])] {
        #[repr(C)] struct Ids { on: u8, pad: u8, n: u16, l: [u16; 4] }
        let mut f = Ids { on: 1, pad: 0, n: ids.len() as u16, l: [0; 4] };
        f.l[..ids.len()].copy_from_slice(ids);
        let mut d = EVENT_FILTER_DESCRIPTOR { Ptr: &f as *const _ as u64, Size: 4 + 2 * ids.len() as u32, Type: EVENT_FILTER_TYPE_EVENT_ID };
        let mut p: ENABLE_TRACE_PARAMETERS = zeroed();
        (p.Version, p.EnableFilterDesc, p.FilterDescCount) = (ENABLE_TRACE_PARAMETERS_VERSION_2, if plain { null_mut() } else { &mut d }, !plain as u32);
        EnableTraceEx2(s, &g, EVENT_CONTROL_CODE_ENABLE_PROVIDER, 5, key, 0, 0, &p);
    }
    let mut log: EVENT_TRACE_LOGFILEW = zeroed();
    log.LoggerName = name.as_mut_ptr();
    log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
    log.Anonymous2.EventRecordCallback = Some(heard);
    let t = OpenTraceW(&mut log);
    if t.Value == u64::MAX { stop(&name); return HashMap::new(); }
    let reads = std::thread::spawn(move || { ProcessTrace(&t, 1, null(), null()); CloseTrace(t); });
    std::thread::sleep(std::time::Duration::from_millis(1000));
    stop(&name);
    let _ = reads.join(); // it ends with the session, after the last event
    WORK.lock().unwrap().take().unwrap_or_default()
}
/// Is DirectX only the carrier here?
fn carried(pid: u32) -> Option<bool> {
    unsafe {
        let mut w = watch(&[pid], false);
        if w.get(&pid).is_none_or(|w| w.shows + w.by.len() as u32 == 0) { w = watch(&[pid], true) }
        w.get(&pid)?.carried()
    }
}

/// `direct`: its pictures come through DirectX (Some(false) = only the graphics kernel sees them: Vulkan, OpenGL). `carried`: asked only
/// when the files say both. None = not sure yet, and then nothing is said: better than a wrong one
fn choose(has: impl Fn(&str) -> bool, direct: Option<bool>, carried: impl FnOnce() -> Option<bool>) -> Option<&'static str> {
    let dx = if has("D3D12Core.dll") { Some("DX12") } else if has("d3d11.dll") { Some("DX11") } else if has("d3d10.dll") { Some("DX10") } else if has("d3d9.dll") { Some("DX9") } else { None };
    let other = if has("vulkan-1.dll") { Some("VULKAN") } else if has("opengl32.dll") { Some("OPENGL") } else { None };
    if dx.is_none() || other.is_none() { return dx.or(other); }
    match direct { Some(false) => other, None => None, Some(true) => if carried()? { other } else { dx } }
}
fn find(pid: u32, direct: Option<bool>) -> Option<&'static str> {
    let win = PathBuf::from(std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()));
    let mut l: Vec<(&str, Vec<u32>)> = vec![];
    for f in ["D3D12Core.dll", "d3d11.dll", "d3d10.dll", "d3d9.dll", "vulkan-1.dll", "opengl32.dll"] {
        let mut u = users(&win.join("System32").join(f));
        u.extend(users(&win.join("SysWOW64").join(f))); // 32-bit games
        l.push((f, u));
    }
    let mut look = |p: u32| {
        if let Some(d) = folder(p) { // new games bring their own DirectX 12
            for f in ["D3D12Core.dll", "D3D12\\D3D12Core.dll", "D3D12\\x64\\D3D12Core.dll"] { let f = d.join(f); if f.exists() { l[0].1.extend(users(&f)) } }
        }
        let has = |f: &str| l.iter().any(|x| x.0 == f && x.1.contains(&p));
        l.iter().any(|x| x.1.contains(&p)).then(|| choose(has, direct, || carried(p))) // a helper is asked only if this one draws nothing at all
    };
    look(pid).or_else(|| unsafe { family(pid) }.into_iter().filter(|p| *p != pid).find_map(look)).flatten()
}

/// `same`: how often in a row the answer was the same, for pictures that came this way (`direct`)
struct Known { pid: u32, direct: Option<bool>, since: Option<Instant>, looked: Option<Instant>, busy: bool, is: Option<&'static str>, last: Option<&'static str>, same: u32 }
static KNOWN: Mutex<Known> = Mutex::new(Known { pid: 0, direct: None, since: None, looked: None, busy: false, is: None, last: None, same: 0 });
impl Known {
    fn told(&mut self, is: Option<&'static str>) {
        let Some(is) = is else { return };
        self.same = if self.last == Some(is) { self.same + 1 } else { 1 };
        self.last = Some(is);
        if self.is.is_none() || self.same >= 2 { self.is = Some(is) } // one odd second (a film, a loading screen) changes nothing
    }
}
/// What this game draws with, as far as we know by now. Looked up on a thread of its own: often at first, then now and then,
/// and no more once it is sure.
pub fn of(pid: u32, direct: Option<bool>) -> Option<&'static str> {
    if pid == 0 { return None; }
    let mut k = KNOWN.lock().unwrap();
    if k.pid != pid { *k = Known { pid, direct, since: Some(Instant::now()), looked: None, busy: k.busy, is: None, last: None, same: 0 } }
    if direct.is_some() && k.direct != direct { (k.direct, k.same, k.since) = (direct, 0, Some(Instant::now())) } // its pictures come another way now
    let direct = k.direct;
    let young = k.since.is_some_and(|t| t.elapsed().as_secs() < 60);
    if !k.busy && k.same < 6 && k.looked.is_none_or(|t| t.elapsed().as_secs() >= if young { 4 } else { 30 }) {
        (k.busy, k.looked) = (true, Some(Instant::now()));
        std::thread::spawn(move || {
            let is = find(pid, direct);
            let mut k = KNOWN.lock().unwrap();
            k.busy = false;
            if k.pid == pid && k.direct == direct { k.told(is) }
        });
    }
    k.is
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn right_one() {
        let c = |l: &[&str], d, w: Option<bool>| choose(|f| l.contains(&f), d, || w);
        let both = ["d3d11.dll", "D3D12Core.dll", "vulkan-1.dll"];
        assert_eq!(c(&both, Some(true), Some(false)), Some("DX12"));
        assert_eq!(c(&both, Some(true), Some(true)), Some("VULKAN"));
        assert_eq!(c(&both, Some(true), None), None);
        assert_eq!(c(&both, None, Some(true)), None);
        assert_eq!(c(&both, Some(false), None), Some("VULKAN"));
        assert_eq!(c(&["d3d11.dll", "opengl32.dll"], Some(false), None), Some("OPENGL"));
        assert_eq!(c(&["d3d9.dll"], None, None), Some("DX9"));
        assert_eq!(c(&["vulkan-1.dll"], None, None), Some("VULKAN"));
        assert_eq!(c(&[], None, None), None);
    }
    #[test]
    fn who_draws() {
        // one game, measured 2026-12-23: Vulkan draws on queues 2 - 4, DirectX 12 carries on thread 1
        let mut w = Work::default();
        for _ in 0..108 {
            w.packet(9, 2, 0, false); w.packet(9, 2, 0, false); w.packet(9, 2, 0, false);
            w.packet(8, 3, 0, false); w.packet(8, 4, 0, false);
            for _ in 0..2 { w.dx12(1, true); w.packet(1, 5, 0, false); w.dx12(1, false); w.packet(1, 5, 0, false); w.packet(1, 6, 7, true) }
        }
        assert_eq!(w.carried(), Some(true));
        // a DirectX 12 game: own drawing threads, and a queue beside it (sound, video)
        let mut w = Work::default();
        for _ in 0..60 { for t in 1..4 { w.dx12(t, true); w.packet(t, 5, 0, false); w.dx12(t, false) } w.packet(7, 9, 0, false); w.packet(1, 6, 7, true) }
        assert_eq!(w.carried(), Some(false));
        // DirectX 11: what draws also shows
        let mut w = Work::default();
        for _ in 0..60 { w.packet(2, 5, 0, false); w.show(2, true); w.packet(2, 5, 0, false); w.packet(2, 6, 7, true); w.show(2, false) }
        assert_eq!(w.carried(), Some(false));
        // the same with a driver that works on thread 3
        let mut w = Work::default();
        for _ in 0..60 { w.show(2, true); w.show(2, false); w.packet(3, 5, 0, false); w.packet(3, 6, 7, true) }
        assert_eq!(w.carried(), Some(false));
        // Vulkan that hands over through DirectX 11
        let mut w = Work::default();
        for _ in 0..60 { w.packet(2, 7, 0, false); w.show(2, true); w.packet(2, 5, 0, false); w.packet(2, 6, 7, true); w.show(2, false) }
        assert_eq!(w.carried(), Some(true));
        assert_eq!(Work::default().carried(), None);
    }
    #[test]
    fn one_odd_second() {
        let mut k = Known { pid: 1, direct: None, since: None, looked: None, busy: false, is: None, last: None, same: 0 };
        for x in ["VULKAN", "DX12", "VULKAN"] { k.told(Some(x)); assert_eq!(k.is, Some("VULKAN")) }
        k.told(None);
        k.told(Some("DX12")); k.told(Some("DX12"));
        assert_eq!(k.is, Some("DX12"));
    }
    /// API_ASK = "pid=VULKAN": asked twice a second, as the overlay does; it may be silent at first but never wrong
    #[test]
    fn as_the_overlay_asks() {
        let Ok(x) = std::env::var("API_ASK") else { return };
        let (p, want) = x.split_once('=').unwrap();
        let mut l = vec![];
        for i in 0..24 { l.push(of(p.parse().unwrap(), (i > 1).then_some(true))); std::thread::sleep(std::time::Duration::from_millis(500)) }
        println!("ASK {l:?} same {}", KNOWN.lock().unwrap().same);
        assert!(l.iter().flatten().all(|x| *x == want) && l[23].is_some());
    }
    /// API_OF = "pid=DX12 pid=VULKAN": running programs and what they must turn out to be
    #[test]
    fn real_ones() {
        let Ok(l) = std::env::var("API_OF") else { return };
        let mut bad = 0;
        for x in l.split_whitespace() {
            let (p, want) = x.split_once('=').unwrap();
            let t = Instant::now();
            let p: u32 = p.parse().unwrap();
            let is = find(p, Some(true));
            println!("WORK {:?}", unsafe { watch(&[p], false) }.get(&p).map(|w| (w.shows, w.show.len(), &w.by, &w.hands, w.carried())));
            println!("API {p} {is:?} want {want} {} ms", t.elapsed().as_millis());
            if is != Some(want) { bad += 1 }
        }
        assert_eq!(bad, 0);
    }
}
