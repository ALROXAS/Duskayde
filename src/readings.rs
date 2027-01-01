//! Processor, graphics card, memory, internet, drives. Read once a second on their own thread, only while someone looks.
use crate::gfx::wide;
use std::{ffi::c_void, fs, mem::{transmute_copy, zeroed}, ptr::null_mut, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Mutex}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::{
    Foundation::*, NetworkManagement::IpHelper::*, Storage::FileSystem::*,
    System::{LibraryLoader::*, Memory::*, Performance::*, ProcessStatus::*, SystemInformation::*, Threading::{GetProcessTimes, GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}},
};

#[derive(Clone)]
pub struct Disk { pub name: char, pub used: f32, pub free: u64 }
#[derive(Clone, Default)]
pub struct Now { pub cpu: Option<f32>, pub cpu_temp: Option<f32>, pub ram: Option<f32>, pub gpu: Option<f32>, pub gpu_temp: Option<f32>, pub net: Option<(f64, f64)>,
    pub ram_gb: Option<(f32, f32)>, pub vram: Option<(f32, f32)>, pub gpu_mhz: Option<f32>, pub gpu_watt: Option<f32>, pub cpu_watt: Option<f32>, pub disks: Vec<Disk>,
    pub gpu_limit: Option<f32>, pub gpu_fan: Option<f32>, pub gpu_memclk: Option<f32>, pub gpu_memload: Option<f32>, pub cpu_ghz: Option<f32>, pub cpu_core: Option<f32>,
    pub cache: Option<f32>, pub commit: Option<(f32, f32)>, pub game_ram: Option<f32>, pub disk: Option<(f32, f32)>, pub session: Option<u64> }

static NOW: Mutex<Now> = Mutex::new(Now { cpu: None, cpu_temp: None, ram: None, gpu: None, gpu_temp: None, net: None,
    ram_gb: None, vram: None, gpu_mhz: None, gpu_watt: None, cpu_watt: None, disks: vec![],
    gpu_limit: None, gpu_fan: None, gpu_memclk: None, gpu_memload: None, cpu_ghz: None, cpu_core: None, cache: None, commit: None, game_ram: None, disk: None, session: None });
/// Someone looks at the readings. Off = the thread reads nothing.
pub static WANT: AtomicBool = AtomicBool::new(false);
/// The box with the readings, beside the clock or in its place
pub static BOX: AtomicBool = AtomicBool::new(false);
/// The strip in the taskbar shows them
pub static STRIP: AtomicBool = AtomicBool::new(false);
/// The notch shows them
pub static NOTCH: AtomicBool = AtomicBool::new(false);
/// The overlay shows them over a game.
pub static OVER: AtomicBool = AtomicBool::new(false);
/// You play, and the summary afterwards wants the heat
pub static PLAY: AtomicBool = AtomicBool::new(false);
/// What else the overlay shows; the rest is not read at all.
pub static NEED: AtomicU32 = AtomicU32::new(0);
pub const CLOCK: u32 = 1;
pub const CORES: u32 = 2;
pub const DISK: u32 = 4;
pub const MEMORY: u32 = 8;
pub const GAME: u32 = 16;
/// The game under the overlay.
pub static PID: AtomicU32 = AtomicU32::new(0);
static RUNS: AtomicBool = AtomicBool::new(false);

pub fn now() -> Now { NOW.lock().unwrap().clone() }

pub fn start() {
    let d = disks(); // known at once: the widget needs the number of drives for its height
    NOW.lock().unwrap().disks = d;
    if RUNS.swap(true, Relaxed) { return; }
    std::thread::spawn(|| unsafe {
        let (mut nv, mut win) = (None, Counters { q: 0, l: vec![] });
        let (mut cpu, mut net, mut drives): (Option<(u64, u64)>, Option<(Instant, u64, u64)>, Instant) = (None, None, Instant::now());
        loop {
            if !WANT.load(Relaxed) && !BOX.load(Relaxed) && !NOTCH.load(Relaxed) && !STRIP.load(Relaxed) && !OVER.load(Relaxed) && !PLAY.load(Relaxed) { (cpu, net) = (None, None); std::thread::sleep(Duration::from_millis(500)); continue; }
            let nv = nv.get_or_insert_with(|| Nvidia::open());
            let mut n = now();
            let c = cpu_times();
            if let Some((idle, all)) = cpu { if c.1 > all { n.cpu = Some((100.0 - (c.0 - idle) as f32 * 100.0 / (c.1 - all) as f32).clamp(0.0, 100.0)) } }
            cpu = Some(c);
            let own = own_sensor();
            n.cpu_temp = own.0.or_else(|| afterburner()).or_else(|| hwinfo());
            n.cpu_watt = own.1;
            let mut m: MEMORYSTATUSEX = zeroed();
            m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            GlobalMemoryStatusEx(&mut m);
            n.ram = Some((m.ullTotalPhys - m.ullAvailPhys) as f32 * 100.0 / m.ullTotalPhys.max(1) as f32);
            let gb = |v: u64| v as f32 / (1u64 << 30) as f32;
            n.ram_gb = Some((gb(m.ullTotalPhys - m.ullAvailPhys), gb(m.ullTotalPhys)));
            let over = if OVER.load(Relaxed) { NEED.load(Relaxed) } else { 0 };
            if let Some(x) = nv { x.read(&mut n) }
            win.read(&mut n, over, nv.is_none());
            if over & MEMORY != 0 {
                let mut p: PERFORMANCE_INFORMATION = zeroed();
                p.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
                if GetPerformanceInfo(&mut p, p.cb) != 0 {
                    let g = |v: usize| gb((v * p.PageSize) as u64);
                    (n.cache, n.commit) = (Some(g(p.SystemCache)), Some((g(p.CommitTotal), g(p.CommitLimit))));
                }
            }
            (n.game_ram, n.session) = if over & GAME != 0 { of_game(PID.load(Relaxed)) } else { (None, None) };
            let (t, (i, o)) = (Instant::now(), net_bytes());
            if let Some((t0, i0, o0)) = net {
                let s = (t - t0).as_secs_f64();
                n.net = Some((i.saturating_sub(i0) as f64 / s, o.saturating_sub(o0) as f64 / s));
            }
            net = Some((t, i, o));
            if drives.elapsed().as_secs() >= 30 { drives = Instant::now(); n.disks = disks() }
            *NOW.lock().unwrap() = n;
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

unsafe fn cpu_times() -> (u64, u64) {
    let mut f: [FILETIME; 3] = zeroed();
    GetSystemTimes(&mut f[0], &mut f[1], &mut f[2]);
    let v = |x: &FILETIME| (x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64;
    (v(&f[0]), v(&f[1]) + v(&f[2])) // the kernel time already holds the idle time
}

/// Real network cards only: no virtual ones, so nothing is counted twice.
unsafe fn net_bytes() -> (u64, u64) {
    let mut t: *mut MIB_IF_TABLE2 = null_mut();
    if GetIfTable2(&mut t) != 0 { return (0, 0); }
    let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
    let s = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus == 1).fold((0, 0), |a, r| (a.0 + r.InOctets, a.1 + r.OutOctets));
    FreeMibTable(t as *const c_void);
    s
}

fn disks() -> Vec<Disk> {
    let on = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| on >> i & 1 == 1).filter_map(|i| {
        let (name, mut free, mut all) = ((b'A' + i) as char, 0u64, 0u64);
        let p = wide(&format!("{name}:\\"));
        unsafe {
            if GetDriveTypeW(p.as_ptr()) != 3 || GetDiskFreeSpaceExW(p.as_ptr(), null_mut(), &mut all, &mut free) == 0 || all == 0 { return None; }
        }
        Some(Disk { name, used: (all - free) as f32 * 100.0 / all as f32, free })
    }).collect()
}

/// Duskayde's own sensor task writes the processor's temperature here.
fn own_sensor() -> (Option<f32>, Option<f32>) {
    let p = std::env::var("ProgramData").unwrap_or_default() + concat!(r"\", sensor!(), r"\sensors.txt");
    let t = fs::read_to_string(p).unwrap_or_default();
    let get = |k: &str| t.trim_start_matches('\u{feff}').lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')?.trim().parse::<f64>().ok());
    let age = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |t| t.as_secs_f64()) - get("time").unwrap_or(0.0);
    let v = |k: &str| get(k).filter(|t| age <= 5.0 && *t >= 0.0).map(|t| t as f32);
    (v("cpu_temp"), v("cpu_power"))
}
/// MSI Afterburner's shared readings, when it runs.
unsafe fn afterburner() -> Option<f32> {
    let h = OpenFileMappingW(4, 0, wide("MAHMSharedMemory").as_ptr());
    if h.is_null() { return None; }
    let v = MapViewOfFile(h, 4, 0, 0, 0);
    let mut out = None;
    if !v.Value.is_null() {
        let p = v.Value as *const u8;
        let u = |o: usize| (p.add(o) as *const u32).read_unaligned();
        if u(0) == 0x4D41484D {
            for i in 0..(u(12) as usize).min(512) {
                let e = p.add(u(8) as usize + i * u(16) as usize);
                if std::slice::from_raw_parts(e, 16) == b"CPU temperature\0" { out = Some((e.add(1300) as *const f32).read_unaligned()); break; }
            }
        }
        UnmapViewOfFile(v);
    }
    CloseHandle(h);
    out.filter(|t| *t > 0.0 && *t < 130.0)
}

/// HWiNFO's shared readings, when it runs.
unsafe fn hwinfo() -> Option<f32> {
    let h = OpenFileMappingW(4, 0, wide("Global\\HWiNFO_SENS_SM2").as_ptr());
    if h.is_null() { return None; }
    let v = MapViewOfFile(h, 4, 0, 0, 0);
    let mut out = None;
    if !v.Value.is_null() {
        let p = v.Value as *const u8;
        let u = |o: usize| (p.add(o) as *const u32).read_unaligned() as usize;
        let (at, size, n) = (u(32), u(36), u(40)); // the header is packed
        if size >= 292 {
            for i in 0..n.min(4096) {
                let e = p.add(at + i * size);
                if (e as *const u32).read_unaligned() != 1 { continue; } // 1 = a temperature
                let l = std::slice::from_raw_parts(e.add(12), 128);
                let l = String::from_utf8_lossy(&l[..l.iter().position(|b| *b == 0).unwrap_or(128)]);
                if !l.contains("CPU (Tctl/Tdie)") && !matches!(&*l, "CPU Package" | "Core Max" | "CPU Die (average)") { continue; }
                let t = (e.add(284) as *const f64).read_unaligned() as f32;
                if t > 0.0 && t < 130.0 { out = Some(t); break; }
            }
        }
        UnmapViewOfFile(v);
    }
    CloseHandle(h);
    out
}

/// Windows' own counters: opened when someone asks, closed when nobody does.
struct Counters { q: isize, l: Vec<(u32, isize)> }
const CARD: u32 = 1 << 30;
impl Counters {
    unsafe fn read(&mut self, n: &mut Now, need: u32, no_card: bool) {
        let need = need & (CLOCK | CORES | DISK) | if no_card { CARD } else { 0 };
        const ALL: [(u32, &str); 6] = [(CLOCK, r"\Processor Information(_Total)\% Processor Performance"), (CLOCK, r"\Processor Information(_Total)\Processor Frequency"), (CORES, r"\Processor(*)\% Processor Time"),
            (DISK, r"\PhysicalDisk(_Total)\Disk Read Bytes/sec"), (DISK, r"\PhysicalDisk(_Total)\Disk Write Bytes/sec"), (CARD, r"\GPU Engine(*engtype_3D)\Utilization Percentage")];
        if self.l.iter().fold(0, |a, x| a | x.0) != need {
            if self.q != 0 { PdhCloseQuery(self.q); }
            (self.q, self.l) = (0, vec![]);
            if need != 0 && PdhOpenQueryW(null_mut(), 0, &mut self.q) == 0 {
                for (k, p) in ALL.iter().filter(|x| x.0 & need != 0) {
                    let mut c = 0;
                    PdhAddEnglishCounterW(self.q, wide(p).as_ptr(), 0, &mut c); // 0 = not on this PC, gives nothing
                    self.l.push((*k, c));
                }
                PdhCollectQueryData(self.q);
            }
            (n.cpu_ghz, n.cpu_core, n.disk) = (None, None, None);
            return; // these need two looks
        }
        if self.q == 0 || PdhCollectQueryData(self.q) != 0 { return; }
        let of = |k: u32, i: usize| self.l.iter().filter(|x| x.0 == k).nth(i).map(|x| x.1).filter(|c| *c != 0);
        let one = |k, i| of(k, i).and_then(|c| { let mut v: PDH_FMT_COUNTERVALUE = zeroed(); (PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE | 0x8000, null_mut(), &mut v) == 0 && v.CStatus < 2).then(|| v.Anonymous.doubleValue as f32) });
        if let (Some(p), Some(f)) = (one(CLOCK, 0), one(CLOCK, 1)) { n.cpu_ghz = Some(f * p / 100_000.0) }
        if let (Some(a), Some(b)) = (one(DISK, 0), one(DISK, 1)) { n.disk = Some((a / 1_048_576.0, b / 1_048_576.0)) }
        if let Some(c) = of(CORES, 0) { n.cpu_core = many(c).into_iter().filter(|x| x.0 != "_Total").map(|x| x.1).reduce(f32::max) }
        if let Some(c) = of(CARD, 0) { // AMD / Intel: every program's share added up per engine, the busiest one is the load
            let mut t: std::collections::HashMap<String, f32> = Default::default();
            for (name, v) in many(c) { *t.entry(name.splitn(3, '_').nth(2).unwrap_or("").into()).or_default() += v }
            n.gpu = t.into_values().reduce(f32::max).map(|v| v.min(100.0));
        }
    }
}
unsafe fn many(c: isize) -> Vec<(String, f32)> {
    let (mut size, mut n) = (0, 0);
    PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, null_mut());
    if size == 0 { return vec![]; }
    let mut b = vec![0u64; size as usize / 8 + 1];
    let p = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, p) != 0 { return vec![]; }
    std::slice::from_raw_parts(p, n as usize).iter().filter(|x| x.FmtValue.CStatus < 2).map(|x| {
        let len = (0..).take_while(|i| *x.szName.add(*i) != 0).count();
        (String::from_utf16_lossy(std::slice::from_raw_parts(x.szName, len)), x.FmtValue.Anonymous.doubleValue as f32)
    }).collect()
}

/// Memory a program uses (GB) and how many seconds it has been running.
unsafe fn of_game(pid: u32) -> (Option<f32>, Option<u64>) {
    if pid == 0 { return (None, None); }
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() { return (None, None); }
    let (mut m, mut t, mut now): (PROCESS_MEMORY_COUNTERS, [FILETIME; 4], FILETIME) = (zeroed(), zeroed(), zeroed());
    let ram = (GetProcessMemoryInfo(h, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) != 0).then(|| m.WorkingSetSize as f32 / (1u64 << 30) as f32);
    let [a, b, c, d] = &mut t;
    let ok = GetProcessTimes(h, a, b, c, d) != 0;
    CloseHandle(h);
    GetSystemTimeAsFileTime(&mut now);
    let v = |x: &FILETIME| (x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64;
    (ram, ok.then(|| v(&now).saturating_sub(v(&t[0])) / 10_000_000))
}

/// "621.47", None without an NVIDIA card
pub fn nvidia_driver() -> Option<String> {
    unsafe {
        let _card = Nvidia::open()?;
        let l = LoadLibraryExW(wide("nvml.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        let ask: unsafe extern "C" fn(*mut u8, u32) -> i32 = transmute_copy(&GetProcAddress(l, b"nvmlSystemGetDriverVersion\0".as_ptr())?);
        let mut b = [0u8; 80];
        (ask(b.as_mut_ptr(), 80) == 0).then(|| b.iter().take_while(|c| **c != 0).map(|c| *c as char).collect())
    }
}

/// The NVIDIA driver's own library.
type Ask<T> = unsafe extern "C" fn(*mut c_void, *mut T) -> i32;
type AskOf = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
struct Nvidia { card: *mut c_void, load: Ask<[u32; 2]>, temp: AskOf, clock: AskOf, power: Ask<u32>, fan: Option<Ask<u32>>, limit: Option<Ask<u32>>, mem: Ask<[u64; 3]> }
impl Nvidia {
    unsafe fn open() -> Option<Nvidia> {
        let l = LoadLibraryExW(wide("nvml.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if l.is_null() { return None; }
        let f = |n: &[u8]| GetProcAddress(l, n.as_ptr());
        let init: unsafe extern "C" fn() -> i32 = transmute_copy(&f(b"nvmlInit_v2\0")?);
        let card: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32 = transmute_copy(&f(b"nvmlDeviceGetHandleByIndex_v2\0")?);
        let mut h = null_mut();
        if init() != 0 || card(0, &mut h) != 0 { return None; }
        Some(Nvidia {
            card: h, load: transmute_copy(&f(b"nvmlDeviceGetUtilizationRates\0")?), temp: transmute_copy(&f(b"nvmlDeviceGetTemperature\0")?),
            clock: transmute_copy(&f(b"nvmlDeviceGetClockInfo\0")?), power: transmute_copy(&f(b"nvmlDeviceGetPowerUsage\0")?),
            mem: transmute_copy(&f(b"nvmlDeviceGetMemoryInfo\0")?),
            fan: f(b"nvmlDeviceGetFanSpeed\0").map(|x| transmute_copy(&x)), limit: f(b"nvmlDeviceGetEnforcedPowerLimit\0").map(|x| transmute_copy(&x)),
        })
    }
    unsafe fn read(&self, n: &mut Now) {
        let (mut u, mut t, mut c, mut p, mut m) = ([0u32; 2], 0, 0, 0, [0u64; 3]);
        let gb = |v: u64| v as f32 / (1u64 << 30) as f32;
        n.gpu = ((self.load)(self.card, &mut u) == 0).then_some(u[0] as f32);
        n.gpu_temp = ((self.temp)(self.card, 0, &mut t) == 0).then_some(t as f32);
        if OVER.load(Relaxed) { // only the overlay shows these
            n.gpu_mhz = ((self.clock)(self.card, 0, &mut c) == 0).then_some(c as f32);
            n.gpu_watt = ((self.power)(self.card, &mut p) == 0).then_some(p as f32 / 1000.0);
            let ask = |f: &Option<Ask<u32>>| { let mut v = 0; f.as_ref().filter(|f| f(self.card, &mut v) == 0).map(|_| v as f32) };
            n.gpu_fan = ask(&self.fan);
            n.gpu_limit = ask(&self.limit).filter(|l| *l > 0.0).and_then(|l| n.gpu_watt.map(|w| w * 100_000.0 / l));
            n.gpu_memclk = ((self.clock)(self.card, 2, &mut c) == 0).then_some(c as f32);
            n.gpu_memload = n.gpu.map(|_| u[1] as f32);
            n.vram = ((self.mem)(self.card, &mut m) == 0).then(|| (gb(m[2]), gb(m[0])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Everything the overlay can show gives a sensible number on this PC.
    #[test]
    fn extra_readings() {
        OVER.store(true, Relaxed);
        NEED.store(CLOCK | CORES | DISK | MEMORY | GAME, Relaxed);
        PID.store(std::process::id(), Relaxed);
        start();
        std::thread::sleep(Duration::from_millis(3600));
        let n = now();
        println!("ghz {:?} core {:?} disk {:?} cache {:?} commit {:?} game {:?} s {:?}", n.cpu_ghz, n.cpu_core, n.disk, n.cache, n.commit, n.game_ram, n.session);
        println!("limit {:?} fan {:?} memclk {:?} memload {:?}", n.gpu_limit, n.gpu_fan, n.gpu_memclk, n.gpu_memload);
        assert!(n.cpu_ghz.is_some_and(|v| (0.3..7.0).contains(&v)) && n.cpu_core.is_some_and(|v| (0.0..=100.5).contains(&v)) && n.disk.is_some());
        assert!(n.commit.is_some_and(|v| v.0 > 1.0 && v.0 < v.1) && n.cache.is_some() && n.game_ram.is_some() && n.session.is_some_and(|s| (2..60).contains(&s)));
        unsafe { // the way for AMD / Intel cards works on this PC too
            let (mut c, mut m) = (Counters { q: 0, l: vec![] }, Now::default());
            for _ in 0..2 { c.read(&mut m, 0, true); std::thread::sleep(Duration::from_millis(500)) }
            println!("card through Windows {:?}, NVIDIA {:?}", m.gpu, n.gpu);
            assert!(m.gpu.is_some_and(|v| (0.0..=100.0).contains(&v)));
        }
    }
}
