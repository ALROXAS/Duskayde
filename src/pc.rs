//! What is in this PC: read from Windows and the BIOS tables, no admin rights and no serial numbers.
use crate::{gfx::{wide, Com, Ptr}, readings, shell, updates::{self, big}, vc};
use std::{ffi::c_void, mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}};
use windows_sys::{core::GUID, Win32::{
    Devices::Display::*, Foundation::*, Graphics::Gdi::*, NetworkManagement::IpHelper::*, Storage::FileSystem::*,
    System::{Com::{CoCreateInstance, CoInitializeEx}, SystemInformation::*, IO::DeviceIoControl},
}};

/// One thing of the PC. part = how full it is. tip = something worth changing
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Part { pub glyph: char, pub kind: &'static str, pub name: String, pub more: String, pub part: Option<f32>, pub tip: String }
static PARTS: Mutex<Vec<Part>> = Mutex::new(vec![]);
pub fn all() -> Vec<Part> { PARTS.lock().unwrap().clone() }
/// Reads everything again, on a thread
pub fn look() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Relaxed) { return; }
    std::thread::spawn(|| {
        let l = unsafe { CoInitializeEx(null(), 0); read() };
        *PARTS.lock().unwrap() = l;
        BUSY.store(false, Relaxed);
        updates::tell(4);
    });
}
const DOT: &str = "  \u{b7}  ";
/// All of it as text, to paste in a chat
pub fn text(l: &[Part]) -> String { l.iter().map(|p| format!("{}: {}{}", p.kind, p.name, if p.more.is_empty() { String::new() } else { format!(" ({})", p.more.replace(DOT, ", ")) })).collect::<Vec<_>>().join("\r\n") }

fn part(glyph: char, kind: &'static str, name: String, more: &[String]) -> Part {
    Part { glyph, kind, name, more: more.iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(DOT), ..Default::default() }
}

unsafe fn read() -> Vec<Part> {
    let b = bios();
    let mut v = vec![];
    // the processor
    let k = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let mut name = shell::reg_pc(k, "ProcessorNameString").trim().to_string();
    if let Some(i) = name.find("-Core") { name.truncate(name[..i].rfind(' ').unwrap_or(i)) }
    for x in ["(R)", "(TM)", " CPU", " Processor"] { name = name.replace(x, "") }
    v.push(part('\u{E950}', "PROCESSOR", name, &[if b.cores > 0 { format!("{} cores, {} threads", b.cores, b.threads) } else { String::new() }, shell::reg_pc_num(k, "~MHz").map_or(String::new(), |m| format!("{:.1} GHz base", m as f32 / 1000.0))]));
    // graphics cards: real ones sit on the PCI bus
    for i in 0..12 {
        let k = format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}");
        let name = shell::reg_pc(&k, "DriverDesc").replace("(TM)", "");
        if name.is_empty() || !shell::reg_pc(&k, "MatchingDeviceId").to_lowercase().starts_with("pci") || v.iter().any(|p: &Part| p.name == name) { continue; }
        let ram = shell::reg_bytes(true, &k, "HardwareInformation.qwMemorySize").try_into().map_or(0, u64::from_le_bytes);
        let ver = if name.contains("NVIDIA") { readings::nvidia_driver() } else { None }.unwrap_or_else(|| shell::reg_pc(&k, "DriverVersion"));
        v.push(part('\u{E7FC}', "GRAPHICS", name, &[if ram >= 1 << 30 { format!("{:.0} GB memory", ram as f64 / (1u64 << 30) as f64) } else { String::new() }, format!("driver {ver}")]));
    }
    v[1..].sort_by_key(|p| !p.name.contains("NVIDIA")); // the big one before the one inside the processor
    v.push(memory(&b));
    if !b.board.is_empty() { v.push(part('\u{E964}', "MOTHERBOARD", b.board.clone(), &[if b.version.is_empty() { String::new() } else { format!("BIOS {}", b.version) }, b.date.clone()])) }
    v.extend(drives());
    v.extend(screens());
    let s = speaker();
    if !s.is_empty() { v.push(part('\u{E767}', "SOUND", s, &["the one you hear now".into()])) }
    v.extend(network());
    for d in crate::power::once() { // what runs on a battery
        let Some(x) = d.part else { continue };
        v.push(part(d.kind.glyph(), "BATTERY", d.name.clone(), &[format!("{x}%"), if d.plug { "charging".into() } else if d.rests { "asleep now".into() } else { String::new() }]))
    }
    // Windows itself
    let k = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = shell::reg_pc(k, "CurrentBuild");
    let name = shell::reg_pc(k, "ProductName");
    let name = if build.parse::<u32>().unwrap_or(0) >= 22000 { name.replace("Windows 10", "Windows 11") } else { name };
    let m = GetTickCount64() / 60000;
    let on = if m >= 2880 { format!("on for {} days", m / 1440) } else if m >= 60 { format!("on for {} h", m / 60) } else { format!("on for {m} min") };
    v.push(part('\u{E782}', "WINDOWS", name, &[shell::reg_pc(k, "DisplayVersion"), format!("build {build}.{}", shell::reg_pc_num(k, "UBR").unwrap_or(0)), on]));
    v
}

// ---------------------------------------------------------------- what the BIOS says
#[derive(Default, Debug)]
struct Stick { mb: u64, kind: u8, rated: u16, runs: u16, maker: String, name: String }
#[derive(Default, Debug)]
struct Bios { version: String, date: String, board: String, cores: u16, threads: u16, sticks: Vec<Stick>, slots: usize }
unsafe fn bios() -> Bios {
    let n = GetSystemFirmwareTable(0x5253_4D42, 0, null_mut(), 0);
    let mut d = vec![0u8; n as usize];
    GetSystemFirmwareTable(0x5253_4D42, 0, d.as_mut_ptr(), n);
    tables(d.get(8..).unwrap_or(&[]))
}
fn tables(d: &[u8]) -> Bios {
    let (mut b, mut at) = (Bios::default(), 0);
    while at + 4 <= d.len() {
        let len = d[at + 1] as usize;
        if len < 4 || at + len > d.len() { break; }
        let s = &d[at..at + len];
        // after it its texts, each ends with a zero, an empty one ends them
        let mut end = at + len;
        while end + 1 < d.len() && (d[end], d[end + 1]) != (0, 0) { end += 1 }
        let texts: Vec<String> = d[at + len..end].split(|x| *x == 0).map(|x| String::from_utf8_lossy(x).trim().to_string()).collect();
        let byte = |i: usize| s.get(i).copied().unwrap_or(0);
        let word = |i: usize| byte(i) as u16 | (byte(i + 1) as u16) << 8;
        let text = |i: usize| (byte(i) as usize).checked_sub(1).and_then(|n| texts.get(n)).filter(|x| !["", "unknown", "default string", "to be filled by o.e.m."].contains(&x.to_lowercase().as_str())).cloned().unwrap_or_default();
        match s[0] {
            0 => (b.version, b.date) = (text(5), text(8)),
            2 if b.board.is_empty() => b.board = format!("{} {}", maker(&text(4)), text(5)).trim().to_string(),
            4 if b.cores == 0 => {
                let wide = |i: usize, j: usize| if byte(i) == 255 { word(j) } else { byte(i) as u16 };
                (b.cores, b.threads) = (wide(0x23, 0x2A), wide(0x25, 0x2E));
            }
            17 => {
                b.slots += 1;
                let mb = match word(0x0C) { 0 | 0xFFFF => 0, 0x7FFF => (word(0x1C) as u64 | (word(0x1E) as u64) << 16) & 0x7FFF_FFFF, x if x & 0x8000 != 0 => (x & 0x7FFF) as u64 / 1024, x => x as u64 };
                if mb > 0 { b.sticks.push(Stick { mb, kind: byte(0x12), rated: word(0x15), runs: word(0x20), maker: text(0x17), name: text(0x1A) }) }
            }
            127 => break,
            _ => {}
        }
        at = end + 2;
    }
    b
}
fn maker(s: &str) -> String {
    let l = s.to_lowercase();
    [("asus", "ASUS"), ("micro-star", "MSI"), ("gigabyte", "Gigabyte"), ("asrock", "ASRock")].iter().find(|x| l.contains(x.0)).map_or(s.to_string(), |x| x.1.into())
}
unsafe fn memory(b: &Bios) -> Part {
    let gb: u64 = b.sticks.iter().map(|s| s.mb).sum::<u64>() / 1024;
    let Some(s) = b.sticks.first() else {
        let mut kb = 0;
        GetPhysicallyInstalledSystemMemory(&mut kb);
        return part('\u{E9F5}', "MEMORY", format!("{} GB", kb / (1 << 20)), &[]);
    };
    let kind = match s.kind { 0x18 => "DDR3", 0x1A => "DDR4", 0x1B | 0x1E | 0x23 => "LPDDR", 0x22 => "DDR5", _ => "" };
    let runs = if s.runs > 0 { s.runs } else { s.rated };
    let same = b.sticks.iter().all(|x| x.mb == s.mb);
    let sizes = if same { format!("{} x {} GB", b.sticks.len(), s.mb / 1024) } else { b.sticks.iter().map(|x| (x.mb / 1024).to_string()).collect::<Vec<_>>().join(" + ") + " GB" };
    let mut p = part('\u{E9F5}', "MEMORY", format!("{gb} GB {kind} {runs} MT/s").replace("  ", " "), &[sizes, if b.slots > b.sticks.len() { format!("{} slots free", b.slots - b.sticks.len()) } else { String::new() }, format!("{} {}", s.maker, s.name).trim().to_string()]);
    if s.runs > 0 && s.runs + 100 < s.rated { p.tip = format!("Your memory runs at {} but can do {}: switch on EXPO / XMP in the BIOS", s.runs, s.rated) }
    else if b.sticks.len() == 1 && b.slots > 1 && s.kind != 0x23 { p.tip = "Only one memory stick: two of them are faster in games".into() }
    p
}

// ---------------------------------------------------------------- drives
unsafe fn ask(h: HANDLE, code: u32, q: &[u8], out: &mut [u8]) -> bool {
    let mut n = 0;
    DeviceIoControl(h, code, if q.is_empty() { null() } else { q.as_ptr() as *const c_void }, q.len() as u32, out.as_mut_ptr() as *mut c_void, out.len() as u32, &mut n, null_mut()) != 0
}
/// Opened only to ask what it is: nothing can be read or written this way
unsafe fn device(name: &str) -> Option<HANDLE> {
    let h = CreateFileW(wide(name).as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
    (h != INVALID_HANDLE_VALUE).then_some(h)
}
unsafe fn drives() -> Vec<Part> {
    let num = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    // which letter is on which drive
    let mut on: Vec<(u32, char, u64, u64)> = vec![];
    for c in 'A'..='Z' {
        if GetLogicalDrives() >> (c as u32 - 65) & 1 == 0 || !matches!(GetDriveTypeW(wide(&format!("{c}:\\")).as_ptr()), 2 | 3) { continue; }
        let Some(h) = device(&format!(r"\\.\{c}:")) else { continue };
        let mut o = [0u8; 12];
        let ok = ask(h, 0x002D_1080, &[], &mut o);
        CloseHandle(h);
        let (mut free, mut all) = (0, 0);
        if ok && num(&o, 0) == 7 && GetDiskFreeSpaceExW(wide(&format!("{c}:\\")).as_ptr(), null_mut(), &mut all, &mut free) != 0 { on.push((num(&o, 4), c, free, all)) }
    }
    let mut v = vec![];
    for i in 0..24 {
        let Some(h) = device(&format!(r"\\.\PhysicalDrive{i}")) else { continue };
        let (mut d, mut g, mut s) = ([0u8; 1024], [0u8; 256], [0u8; 12]);
        let ok = ask(h, 0x002D_1400, &[0; 12], &mut d);
        ask(h, 0x0007_00A0, &[], &mut g);
        let turns = ask(h, 0x002D_1400, &[7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &mut s) && s[8] != 0;
        CloseHandle(h);
        if !ok { continue; }
        let text = |at: usize| { let a = num(&d, at) as usize; if a == 0 || a >= d.len() { String::new() } else { String::from_utf8_lossy(&d[a..a + d[a..].iter().position(|x| *x == 0).unwrap_or(0)]).trim().to_string() } };
        let kind = match (num(&d, 28), turns) { (17, _) => "NVMe SSD", (7, true) => "USB hard drive", (7, false) => "USB drive", (_, true) => "hard drive", _ => "SSD" };
        let mut l: Vec<_> = on.iter().filter(|x| x.0 == i).collect();
        l.sort_by_key(|x| x.1);
        let (free, all) = (l.iter().map(|x| x.2).sum::<u64>(), l.iter().map(|x| x.3).sum::<u64>());
        let size = u64::from_le_bytes(g[24..32].try_into().unwrap());
        let name = if text(12).is_empty() || text(16).starts_with(&text(12)) { text(16) } else { format!("{} {}", text(12), text(16)) };
        let mut p = part('\u{EDA2}', "DRIVE", name, &[l.iter().map(|x| format!("{}:", x.1)).collect::<Vec<_>>().join(" "), kind.into(), if all > 0 { format!("{} free of {}", big(free), big(all)) } else { big(size) }]);
        if all > 0 {
            p.part = Some(1.0 - free as f32 / all as f32);
            if let Some(x) = l.iter().find(|x| x.3 > 20 << 30 && x.2 * 10 < x.3) { p.tip = format!("Drive {}: is nearly full, only {} free", x.1, big(x.2)) }
        }
        v.push((l.first().map_or('~', |x| x.1), p));
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

// ---------------------------------------------------------------- screens, sound, internet
unsafe fn screens() -> Vec<Part> {
    let txt = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(b.len())]);
    let (mut n, mut m, mut v) = (0, 0, vec![]);
    if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) != 0 { return vec![]; }
    let (mut ps, mut ms): (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>) = (vec![zeroed(); n as usize], vec![zeroed(); m as usize]);
    if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, ps.as_mut_ptr(), &mut m, ms.as_mut_ptr(), null_mut()) != 0 { return vec![]; }
    for p in &ps[..n as usize] {
        let (mut s, mut t): (DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME) = (zeroed(), zeroed());
        s.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
        t.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
        if DisplayConfigGetDeviceInfo(&mut s.header) != 0 { continue; }
        DisplayConfigGetDeviceInfo(&mut t.header);
        let name = txt(&t.monitorFriendlyDeviceName);
        let mut d: DEVMODEW = zeroed();
        d.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(s.viewGdiDeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut d) == 0 { continue; }
        let (w, h, hz, at) = (d.dmPelsWidth, d.dmPelsHeight, d.dmDisplayFrequency, d.Anonymous1.Anonymous2.dmPosition);
        let main = (at.x, at.y) == (0, 0);
        let (mut i, mut best) = (0, hz);
        while EnumDisplaySettingsW(s.viewGdiDeviceName.as_ptr(), i, &mut d) != 0 { if (d.dmPelsWidth, d.dmPelsHeight) == (w, h) { best = best.max(d.dmDisplayFrequency) } i += 1 }
        let name = if name.is_empty() { "Built-in screen".into() } else { name };
        let mut q = part('\u{E7F4}', "SCREEN", name.clone(), &[format!("{w} x {h}"), format!("{hz} Hz"), if main { "main screen".into() } else { String::new() }]);
        if best > hz + 5 { q.tip = format!("The screen {name} runs at {hz} Hz but can do {best} Hz") }
        v.push((!main, q));
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}
/// The name of the device you hear
unsafe fn speaker() -> String {
    const LIST: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
    const I_LIST: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
    #[repr(C)] struct Key { id: GUID, n: u32 }
    #[repr(C)] struct Var { kind: u64, v: *mut u16, more: u64 }
    let (mut l, mut d, mut s) = (null_mut(), null_mut(), null_mut());
    if CoCreateInstance(&LIST, null_mut(), 23, &I_LIST, &mut l) < 0 { return String::new(); }
    let l = Com(l);
    if vc!(l.0, 4, (i32, i32, *mut Ptr) -> i32; 0, 1, &mut d) < 0 { return String::new(); }
    let d = Com(d);
    if vc!(d.0, 4, (u32, *mut Ptr) -> i32; 0, &mut s) < 0 { return String::new(); }
    let s = Com(s);
    let key = Key { id: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), n: 14 };
    let mut v = Var { kind: 0, v: null_mut(), more: 0 };
    if vc!(s.0, 5, (*const Key, *mut Var) -> i32; &key, &mut v) < 0 || v.kind & 0xffff != 31 || v.v.is_null() { return String::new(); }
    let n = (0..).take_while(|i| *v.v.add(*i) != 0).count();
    let t = String::from_utf16_lossy(std::slice::from_raw_parts(v.v, n));
    windows_sys::Win32::System::Com::CoTaskMemFree(v.v as *const c_void);
    t
}
unsafe fn network() -> Vec<Part> {
    let (mut t, mut v) = (null_mut::<MIB_IF_TABLE2>(), vec![]);
    if GetIfTable2(&mut t) != 0 { return v; }
    for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
        // real ones that are connected: bit 0 = hardware, bit 1 = only a filter on one
        if r.InterfaceAndOperStatusFlags._bitfield & 3 != 1 || r.OperStatus != 1 || !matches!(r.Type, 6 | 71) { continue; }
        let name = String::from_utf16_lossy(&r.Description[..r.Description.iter().position(|x| *x == 0).unwrap_or(0)]);
        let (air, m) = (r.Type == 71, r.ReceiveLinkSpeed / 1_000_000);
        v.push(part(if air { '\u{E701}' } else { '\u{E839}' }, "INTERNET", name, &[if air { "Wi-Fi" } else { "cable" }.into(), if m >= 1000 { format!("{} Gbit/s", (m as f32 / 100.0).round() / 10.0) } else { format!("{m} Mbit/s") }]));
    }
    FreeMibTable(t as *const c_void);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn this_pc_is_read() {
        let t = std::time::Instant::now();
        let l = unsafe { CoInitializeEx(null(), 0); read() };
        println!("{:?}\n{}", t.elapsed(), text(&l));
        for p in l.iter().filter(|p| !p.tip.is_empty()) { println!("TIP {}", p.tip) }
        for k in ["PROCESSOR", "MEMORY", "DRIVE", "WINDOWS"] { assert!(l.iter().any(|p| p.kind == k && !p.name.is_empty()), "{k}") }
    }
    #[test]
    fn bios_tables_are_read() {
        let mut s = vec![17u8, 0x28, 0, 0];
        s.resize(0x28, 0);
        (s[0x0C], s[0x0D], s[0x12], s[0x17], s[0x1A]) = (0, 0x40, 0x22, 1, 2);
        s[0x15..0x17].copy_from_slice(&6000u16.to_le_bytes());
        s[0x20..0x22].copy_from_slice(&4800u16.to_le_bytes());
        s.extend(b"Fast\0KF-1\0\0");
        let one = s.clone();
        s.extend(&one);
        s.extend([127, 4, 0, 0, 0, 0]);
        let b = tables(&s);
        assert_eq!((b.sticks.len(), b.sticks[0].mb, b.sticks[1].name.as_str()), (2, 16384, "KF-1"));
        assert!(unsafe { memory(&b) }.tip.contains("EXPO"));
        for i in 0..s.len() { tables(&s[..i]); } // a broken table does no harm
    }
}
