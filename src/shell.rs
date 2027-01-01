//! Windows itself: opening things, shortcuts, icons, file picker, start with Windows.
use crate::{gfx::{wide, Com, Ptr}, updates, vc};
use std::{ffi::c_void, fs, mem::{size_of, zeroed}, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::{core::GUID, Win32::{
    Foundation::*, Graphics::Gdi::*, System::{Com::CoCreateInstance, Registry::*, SystemInformation::GetLocalTime},
    UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::*},
}};

const CLSID_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
const IID_IMG: GUID = GUID::from_u128(0xbcc18b79_ba16_442f_80c4_8a59c30c463b);
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn w(p: &Path) -> Vec<u16> { wide(&p.to_string_lossy()) }
fn from(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(b.len())]) }

/// A program starts in its own folder, as from the file window: some look for their parts there
fn home(what: &str) -> Option<Vec<u16>> {
    let p = Path::new(what);
    (p.is_absolute() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_file()).then(|| w(p.parent().unwrap_or(p)))
}
/// A test instance never starts anything for real: a wrong click in one opened games on this PC once. It writes down what it would have started
pub fn paper(what: &str) -> bool {
    let Some(d) = crate::tune::test() else { return false };
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("started.txt")) { let _ = writeln!(f, "{what}"); }
    true
}
pub fn run(what: &str) {
    if paper(what) { return; }
    if let Some(l) = what.strip_prefix("run:") { // a program and its options: %windir%\system32\control.exe /name ...
        let mut b = [0u16; 1024];
        unsafe { windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW(wide(l).as_ptr(), b.as_mut_ptr(), 1024) };
        let l = from(&b);
        let (f, a) = l.split_once(' ').unwrap_or((&l, ""));
        unsafe { ShellExecuteW(null_mut(), null(), wide(f).as_ptr(), wide(a).as_ptr(), null(), SW_SHOWNORMAL) };
        return;
    }
    let (t, d) = (wide(what), home(what));
    unsafe { ShellExecuteW(null_mut(), null(), t.as_ptr(), null(), d.as_ref().map_or(null(), |d| d.as_ptr()), SW_SHOWNORMAL) };
}
/// Opens it another way: "runas" asks Windows for an administrator, "properties" shows its page
pub fn run_as(verb: &str, what: &str) {
    if paper(&format!("{verb} {what}")) { return; }
    let (v, t, d) = (wide(verb), wide(what), home(what));
    unsafe {
        let mut i: SHELLEXECUTEINFOW = zeroed();
        (i.cbSize, i.fMask, i.lpVerb, i.lpFile, i.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_INVOKEIDLIST, v.as_ptr(), t.as_ptr(), SW_SHOWNORMAL);
        if let Some(d) = &d { i.lpDirectory = d.as_ptr() }
        ShellExecuteExW(&mut i);
    }
}
/// The file behind something in the start menu: a shortcut's program, or that of an entry of Windows' list. None: a Store app, a web page
pub unsafe fn behind(id: &str) -> Option<PathBuf> {
    const ITEM2: GUID = GUID::from_u128(0x7e9fb0d3_919f_4307_ab2e_9b1860310c93);
    #[repr(C)] struct Key { g: GUID, n: u32 }
    const TARGET: Key = Key { g: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), n: 2 };
    let t = if id.starts_with("shell:") {
        let (mut i, mut p): (Ptr, *mut u16) = (null_mut(), null_mut());
        if SHCreateItemFromParsingName(wide(id).as_ptr(), null_mut(), &ITEM2, &mut i) < 0 { return None; }
        let i = Com(i);
        if vc!(i.0, 17, (*const Key, *mut *mut u16) -> i32; &TARGET, &mut p) < 0 || p.is_null() { return None; }
        let n = (0..).take_while(|j| *p.add(*j) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        windows_sys::Win32::System::Com::CoTaskMemFree(p as *const c_void);
        s
    } else if id.to_lowercase().ends_with(".lnk") { link_target(Path::new(id)) } else { id.to_string() };
    let p = PathBuf::from(t);
    (p.is_absolute() && p.exists()).then_some(p)
}
pub fn show_in_folder(p: &Path) {
    if paper(&format!("folder {}", p.display())) { return; }
    let a = wide(&format!("/select,\"{}\"", p.display()));
    unsafe { ShellExecuteW(null_mut(), null(), wide("explorer.exe").as_ptr(), a.as_ptr(), null(), SW_SHOWNORMAL) };
}
pub unsafe fn reg_text(k: &str, n: &str) -> String {
    let (mut b, mut l) = ([0u16; 300], 600u32);
    let r = RegGetValueW(HKEY_CURRENT_USER, wide(k).as_ptr(), wide(n).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut c_void, &mut l);
    if r == 0 { from(&b) } else { String::new() }
}
pub fn folder(id: i32) -> PathBuf {
    let mut b = [0u16; 260];
    unsafe { SHGetFolderPathW(null_mut(), id, null_mut(), 0, b.as_mut_ptr()) };
    PathBuf::from(from(&b))
}
/// A number of the registry (of this user)
/// The names of the keys below one
pub unsafe fn reg_keys(k: &str) -> Vec<String> {
    let (mut h, mut out) = (null_mut(), vec![]);
    if RegOpenKeyExW(HKEY_CURRENT_USER, wide(k).as_ptr(), 0, KEY_READ, &mut h) != 0 { return out; }
    loop {
        let (mut b, mut n) = ([0u16; 256], 256);
        if RegEnumKeyExW(h, out.len() as u32, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) != 0 { break; }
        out.push(String::from_utf16_lossy(&b[..n as usize]));
    }
    RegCloseKey(h);
    out
}
pub unsafe fn reg_num(k: &str, n: &str) -> Option<u32> {
    let (mut v, mut l) = (0u32, 4u32);
    (RegGetValueW(HKEY_CURRENT_USER, wide(k).as_ptr(), wide(n).as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as *mut c_void, &mut l) == 0).then_some(v)
}
/// Sets it, or takes it away again. False: Windows does not allow it.
pub unsafe fn reg_put(k: &str, n: &str, v: Option<u32>) -> bool {
    let (k, n) = (wide(k), wide(n));
    match v {
        Some(v) => RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_DWORD, &v as *const u32 as *const c_void, 4) == 0,
        None => matches!(RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr()), 0 | 2),
    }
}
/// The same for the whole PC: only reading
pub unsafe fn reg_pc(k: &str, n: &str) -> String {
    let b: Vec<u16> = reg_bytes(true, k, n).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    from(&b)
}
pub unsafe fn reg_pc_num(k: &str, n: &str) -> Option<u32> { reg_bytes(true, k, n).try_into().ok().map(u32::from_le_bytes) }
pub unsafe fn reg_bytes(pc: bool, k: &str, n: &str) -> Vec<u8> {
    let (root, k, n) = (if pc { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, wide(k), wide(n));
    let (mut b, mut l) = (vec![0u8; 2048], 2048u32);
    if RegGetValueW(root, k.as_ptr(), n.as_ptr(), RRF_RT_ANY | RRF_NOEXPAND, null_mut(), b.as_mut_ptr() as *mut c_void, &mut l) != 0 { return vec![]; }
    b.truncate(l as usize);
    b
}
/// Is there such a key for the whole PC
pub unsafe fn pc_key(k: &str) -> bool {
    let mut h = null_mut();
    let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide(k).as_ptr(), 0, KEY_READ, &mut h) == 0;
    if ok { RegCloseKey(h); }
    ok
}
/// kind: 1 = text, 3 = plain bytes
pub unsafe fn reg_put_raw(k: &str, n: &str, kind: u32, d: &[u8]) -> bool { RegSetKeyValueW(HKEY_CURRENT_USER, wide(k).as_ptr(), wide(n).as_ptr(), kind, d.as_ptr() as *const c_void, d.len() as u32) == 0 }
/// Every text in a key: its name, what it says
pub unsafe fn reg_list(pc: bool, k: &str) -> Vec<(String, String)> {
    let (mut h, mut v) = (null_mut(), vec![]);
    if RegOpenKeyExW(if pc { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, wide(k).as_ptr(), 0, KEY_READ, &mut h) != 0 { return v; }
    for i in 0.. {
        let (mut n, mut l) = ([0u16; 300], 300u32);
        match RegEnumValueW(h, i, n.as_mut_ptr(), &mut l, null_mut(), null_mut(), null_mut(), null_mut()) { 0 => {} 234 => continue, _ => break }
        let n = from(&n);
        let b: Vec<u16> = reg_bytes(pc, k, &n).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        v.push((n, from(&b)));
    }
    RegCloseKey(h);
    v
}
/// Text to paste elsewhere
pub unsafe fn copy(owner: HWND, t: &str) -> bool {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    let t = wide(t);
    if OpenClipboard(owner) == 0 { return false; }
    EmptyClipboard();
    let m = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
    let p = GlobalLock(m) as *mut u16;
    if p.is_null() { CloseClipboard(); return false; }
    std::ptr::copy_nonoverlapping(t.as_ptr(), p, t.len());
    GlobalUnlock(m);
    let ok = !SetClipboardData(13, m).is_null();
    CloseClipboard();
    ok
}
/// "Pick a folder" window
pub unsafe fn pick_folder(owner: HWND, title: &str) -> Option<PathBuf> {
    let t = wide(title);
    let mut b: BROWSEINFOW = zeroed();
    (b.hwndOwner, b.lpszTitle, b.ulFlags) = (owner, t.as_ptr(), 0x41); // new look, real folders only
    let id = SHBrowseForFolderW(&b);
    if id.is_null() { return None; }
    let mut p = [0u16; 260];
    let ok = SHGetPathFromIDListW(id, p.as_mut_ptr()) != 0;
    windows_sys::Win32::System::Com::CoTaskMemFree(id as *const c_void);
    ok.then(|| PathBuf::from(from(&p)))
}
/// Every program Windows knows, Store apps too: name, what opens it ("shell:AppsFolder\\...")
pub unsafe fn programs() -> Vec<(String, String)> {
    const ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
    const ENUM: GUID = GUID::from_u128(0x70629033_e363_4a28_a567_0db78006e6d7);
    const BHID: GUID = GUID::from_u128(0x94f60519_2850_4924_aa5a_d15e84868039);
    let (mut f, mut e, mut v) = (null_mut(), null_mut(), vec![]);
    if SHCreateItemFromParsingName(wide("shell:AppsFolder").as_ptr(), null_mut(), &ITEM, &mut f) < 0 { return v; }
    let f = Com(f);
    if vc!(f.0, 3, (Ptr, *const GUID, *const GUID, *mut Ptr) -> i32; null_mut(), &BHID, &ENUM, &mut e) < 0 { return v; }
    let e = Com(e);
    let name = |i: &Com, how: i32| {
        let mut p: *mut u16 = null_mut();
        if vc!(i.0, 5, (i32, *mut *mut u16) -> i32; how, &mut p) < 0 || p.is_null() { return String::new(); }
        let n = (0..).take_while(|j| *p.add(*j) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        windows_sys::Win32::System::Com::CoTaskMemFree(p as *const c_void);
        s
    };
    loop {
        let (mut i, mut n) = (null_mut(), 0u32);
        if vc!(e.0, 3, (u32, *mut Ptr, *mut u32) -> i32; 1, &mut i, &mut n) != 0 || n == 0 { break; }
        let i = Com(i);
        let (a, b) = (name(&i, 0), name(&i, 0x80018001u32 as i32));
        if !a.is_empty() && !b.is_empty() { v.push((a, format!("shell:AppsFolder\\{b}"))) }
    }
    v.sort_by_key(|x| x.0.to_lowercase());
    v
}
/// Local time as text that sorts by age.
pub fn now() -> String {
    unsafe {
        let mut t: SYSTEMTIME = zeroed();
        GetLocalTime(&mut t);
        format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }
}

/// Seconds since 1970
pub fn utc() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

/// Duskayde in Windows' lists; and as it was called there until 2.27
pub const RUN_NAME: &str = "Duskayde";
pub const RUN_OLD: &str = concat!(old!(), " Panel");
const TASK: &str = "Duskayde Start";
const TASK_OLD: &str = concat!(old!(), " Start");
/// One entry in Windows' own list, where Task Manager shows it and you can switch it off. Written only when you
/// turn the switch on, or when the program moved.
pub fn autostart(on: bool) {
    unsafe {
        let (k, n) = (wide(RUN), wide(RUN_NAME));
        RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), wide(RUN_OLD).as_ptr());
        if on {
            let v = wide(&format!("\"{}\" --logon", std::env::current_exe().unwrap_or_default().display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr() as *const c_void, v.len() as u32 * 2);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr());
        }
    }
}
fn listed(n: &str) -> bool {
    unsafe { windows_sys::Win32::System::Registry::RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(n).as_ptr(), 0x0000ffff, null_mut(), null_mut(), null_mut()) == 0 }
}
/// Switched off in Task Manager
fn refused(n: &str) -> bool { unsafe { reg_bytes(false, r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", n).first().is_some_and(|b| b % 2 == 1) } }
/// At the start, with the switch on: does it stay on? Whoever took the entry away (you, or a security program)
/// meant it, so it is never put back by itself: the switch shows off then. moved = the program is somewhere else now.
pub fn autostart_stays(moved: bool) -> bool {
    let old = listed(RUN_OLD);
    if old && refused(RUN_OLD) || !old && !listed(RUN_NAME) { autostart(false); return false; }
    if old || moved { autostart(true) }
    true
}
/// Until 2.27 there was a task beside the entry
pub fn no_task() {
    std::thread::spawn(|| for n in [TASK, TASK_OLD] {
        if updates::quiet("schtasks.exe", &["/query", "/tn", n]).is_some_and(|x| x.0) { updates::quiet("schtasks.exe", &["/delete", "/tn", n, "/f"]); }
    });
}
/// No longer with Windows, and only back when that is done: the program is being removed
pub fn autostart_gone() {
    autostart(false);
    for n in [TASK, TASK_OLD] { updates::quiet("schtasks.exe", &["/delete", "/tn", n, "/f"]); }
}
/// The links the setup made, and the line in Windows' list of apps, get the name of now. Only links that lead to this program.
pub fn new_name() {
    let Ok(me) = std::env::current_exe() else { return };
    for d in [folder(0x10), folder(0x02)] { unsafe {
        let (old, new) = (d.join(concat!(old!(), ".lnk")), d.join("Duskayde.lnk"));
        if !old.is_file() || !link_target(&old).eq_ignore_ascii_case(&me.to_string_lossy()) { continue; }
        if new.exists() || make_link(&me, &new) { let _ = fs::remove_file(&old); }
    } }
    unsafe {
        let k = wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{B1F0C2D4-5A77-4C0E-9E1B-2D7A6F3C8E52}_is1");
        let mut b = [0u16; 200];
        let mut n = 400u32;
        if RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), wide("DisplayName").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut c_void, &mut n) != 0 { return; }
        let t = from(&b);
        if t.contains(old!()) { let v = wide(&t.replace(old!(), "Duskayde")); RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), wide("DisplayName").as_ptr(), REG_SZ, v.as_ptr() as *const c_void, v.len() as u32 * 2); }
    }
}
pub fn steam() -> Option<PathBuf> {
    unsafe {
        let mut b = [0u16; 300];
        let mut n = 600u32;
        let r = RegGetValueW(HKEY_CURRENT_USER, wide(r"Software\Valve\Steam").as_ptr(), wide("SteamPath").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut c_void, &mut n);
        (r == 0).then(|| PathBuf::from(from(&b)))
    }
}

/// "Open file" window for one picture
pub unsafe fn pick_picture(owner: HWND) -> Option<PathBuf> { pick_image(owner, "Background for Duskayde") }
pub unsafe fn pick_image(owner: HWND, title: &str) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("DUSKAYDE_PICK") { return Some(p.into()); } // a test answers by itself
    let mut b = vec![0u16; 4096];
    let (f, t) = (wide("Pictures and GIFs\0*.gif;*.png;*.jpg;*.jpeg;*.jfif;*.bmp;*.webp\0All files\0*.*\0"), wide(title));
    let mut o: OPENFILENAMEW = zeroed();
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    (o.hwndOwner, o.lpstrFilter, o.lpstrTitle, o.lpstrFile, o.nMaxFile) = (owner, f.as_ptr(), t.as_ptr(), b.as_mut_ptr(), b.len() as u32);
    o.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
    (GetOpenFileNameW(&mut o) != 0).then(|| PathBuf::from(from(&b)))
}
/// "Open file" window; more than one file can be picked.
pub unsafe fn pick(owner: HWND) -> Vec<PathBuf> { pick_of(owner, "Programs and shortcuts\0*.exe;*.lnk;*.url;*.bat;*.cmd\0All files\0*.*\0", "Add to Duskayde") }
pub unsafe fn pick_of(owner: HWND, what: &str, title: &str) -> Vec<PathBuf> { pick_from(owner, what, title, None) }
/// The same, and it opens in this folder
pub unsafe fn pick_from(owner: HWND, what: &str, title: &str, at: Option<&Path>) -> Vec<PathBuf> {
    if let Ok(p) = std::env::var("DUSKAYDE_PICK") { return p.split('|').map(PathBuf::from).collect(); } // a test answers by itself
    let mut b = vec![0u16; 32768];
    let (f, t) = (wide(what), wide(title));
    let mut o: OPENFILENAMEW = zeroed();
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFilter = f.as_ptr();
    o.lpstrTitle = t.as_ptr();
    o.lpstrFile = b.as_mut_ptr();
    o.nMaxFile = b.len() as u32;
    let at = at.map(|d| wide(&d.to_string_lossy()));
    if let Some(d) = &at { o.lpstrInitialDir = d.as_ptr() }
    // the shortcut itself, not what it points to
    o.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT | OFN_NODEREFERENCELINKS | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
    if GetOpenFileNameW(&mut o) == 0 { return vec![]; }
    let l: Vec<String> = b.split(|x| *x == 0).take_while(|x| !x.is_empty()).map(String::from_utf16_lossy).collect();
    if l.len() == 1 { vec![l[0].clone().into()] } else { l[1..].iter().map(|f| Path::new(&l[0]).join(f)).collect() }
}
pub unsafe fn dropped(d: HDROP) -> Vec<PathBuf> {
    let v = (0..DragQueryFileW(d, u32::MAX, null_mut(), 0)).map(|i| {
        let mut b = vec![0u16; DragQueryFileW(d, i, null_mut(), 0) as usize + 1];
        DragQueryFileW(d, i, b.as_mut_ptr(), b.len() as u32);
        from(&b).into()
    }).collect();
    DragFinish(d);
    v
}

pub unsafe fn make_link(target: &Path, to: &Path) -> bool { make_link_with(target, "", to) }
/// args = what the program is started with
pub unsafe fn make_link_with(target: &Path, args: &str, to: &Path) -> bool {
    let (mut l, mut f) = (null_mut(), null_mut());
    if CoCreateInstance(&CLSID_LINK, null_mut(), 1, &IID_LINK, &mut l) < 0 { return false; }
    let l = Com(l);
    vc!(l.0, 20, (*const u16) -> i32; w(target).as_ptr());
    if !args.is_empty() { vc!(l.0, 11, (*const u16) -> i32; w(Path::new(args)).as_ptr()); }
    if let (false, Some(d)) = (target.is_dir(), target.parent()) { vc!(l.0, 9, (*const u16) -> i32; w(d).as_ptr()); }
    if vc!(l.0, 0, (*const GUID, *mut Ptr) -> i32; &IID_FILE, &mut f) < 0 { return false; }
    let f = Com(f);
    vc!(f.0, 6, (*const u16, i32) -> i32; w(to).as_ptr(), 1) >= 0
}

/// The program a shortcut opens.
pub unsafe fn link_target(p: &Path) -> String {
    let (mut l, mut f, mut b) = (null_mut(), null_mut(), [0u16; 600]);
    if CoCreateInstance(&CLSID_LINK, null_mut(), 1, &IID_LINK, &mut l) < 0 { return String::new(); }
    let l = Com(l);
    if vc!(l.0, 0, (*const GUID, *mut Ptr) -> i32; &IID_FILE, &mut f) < 0 { return String::new(); }
    let f = Com(f);
    if vc!(f.0, 5, (*const u16, u32) -> i32; w(p).as_ptr(), 0) < 0 { return String::new(); }
    vc!(l.0, 3, (*mut u16, i32, Ptr, u32) -> i32; b.as_mut_ptr(), 600, null_mut(), 0);
    from(&b)
}

/// Windows' own big icon of a file, saved as a 256 px png.
pub unsafe fn save_icon(src: &Path, to: &Path) -> bool { save_picture(src, to, 256, 4) }
/// What Explorer shows for a file, small: its own picture if it has one, else its icon. A wide picture loses its sides.
pub unsafe fn save_thumb(src: &Path, to: &Path) -> bool { save_picture(src, to, 96, 0) }
/// Any picture as an icon with round corners: its middle, 256 px at most
pub unsafe fn save_round(src: &Path, to: &Path) -> bool {
    let Some(p) = crate::gfx::pixels(src, 256, 256) else { return false };
    let q = p.w.min(p.h).min(256) as usize;
    let (x, y) = ((p.w as usize - q) / 2, (p.h as usize - q) / 2);
    let (r, half) = (q as f32 * 0.22, q as f32 / 2.0);
    let mut o = Vec::with_capacity(q * q * 4);
    for j in 0..q { for i in 0..q {
        let c = &p.d[((y + j) * p.w as usize + x + i) * 4..][..4]; // BGRA, multiplied
        let far = |v: usize| ((v as f32 + 0.5 - half).abs() - half + r).max(0.0);
        let edge = (r - far(i).hypot(far(j)) + 0.5).clamp(0.0, 1.0);
        let f = |v: u8| if c[3] == 0 { 0 } else { (v as u32 * 255 / c[3] as u32).min(255) as u8 };
        o.extend([f(c[2]), f(c[1]), f(c[0]), (c[3] as f32 * edge).round() as u8]);
    } }
    fs::write(to, png(&o, q as u32, q as u32)).is_ok()
}
pub unsafe fn save_small(src: &Path, to: &Path) -> bool { save_picture(src, to, 96, 4) }
unsafe fn save_picture(src: &Path, to: &Path, size: i32, how: i32) -> bool {
    let (mut it, mut bm) = (null_mut(), null_mut::<c_void>());
    if SHCreateItemFromParsingName(w(src).as_ptr(), null_mut(), &IID_IMG, &mut it) < 0 { return false; }
    let it = Com(it);
    if vc!(it.0, 3, (SIZE, i32, *mut *mut c_void) -> i32; SIZE { cx: size, cy: size }, how, &mut bm) < 0 { return false; }
    let mut i: BITMAP = zeroed();
    GetObjectW(bm, size_of::<BITMAP>() as i32, &mut i as *mut _ as *mut c_void);
    let (wd, h) = (i.bmWidth, i.bmHeight.abs());
    let mut px = vec![0u8; (wd * h * 4) as usize];
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: wd, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
    let dc = GetDC(null_mut());
    let got = GetDIBits(dc, bm, 0, h as u32, px.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
    ReleaseDC(null_mut(), dc);
    DeleteObject(bm);
    if got == 0 { return false; }
    let solid = px.chunks(4).all(|p| p[3] == 0); // old icons have no see-through part
    for p in px.chunks_mut(4) { // BGRA with colour already multiplied -> plain RGBA
        let a = if solid { 255 } else { p[3] as u32 };
        let f = |c: u8| if a == 0 { 0 } else { (c as u32 * 255 / a).min(255) as u8 };
        (p[0], p[1], p[2], p[3]) = (f(p[2]), f(p[1]), f(p[0]), a as u8);
    }
    if let Some(p) = fill(&px, wd as usize, h as usize) { return fs::write(to, png(&p, wd.max(h) as u32, wd.max(h) as u32)).is_ok(); }
    let q = wd.min(h) as usize;
    if how == 4 || wd == h { return fs::write(to, png(&px, wd as u32, h as u32)).is_ok(); }
    let (x, y) = ((wd as usize - q) / 2, (h as usize - q) / 4); // faces are nearer to the top
    let sq: Vec<u8> = (0..q).flat_map(|r| { let a = ((y + r) * wd as usize + x) * 4; px[a..a + q * 4].iter().copied() }).collect();
    fs::write(to, png(&sq, q as u32, q as u32)).is_ok()
}

/// A program with only a small icon: Windows puts it as it is into the middle of the big picture, often with a
/// thin pale frame around. The frame goes, and here it is as big as all others,
/// its dots blended smoothly. None: it fills its picture already
fn fill(px: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    // the frame: pale dots all along the edge, and nothing right behind them
    let ring = |k: usize| (k..w - k).flat_map(move |x| [(x, k), (x, h - 1 - k)]).chain((k..h - k).flat_map(move |y| [(k, y), (w - 1 - k, y)])).map(|(x, y)| px[(y * w + x) * 4 + 3]);
    let frame = if w == h && w >= 32 && ring(0).all(|a| a > 0) { (0..=(w / 32).max(4)).take_while(|k| *k == 0 || ring(k - 1).all(|a| a < 100)).find(|k| ring(*k).all(|a| a < 9)).unwrap_or(0) } else { 0 };
    let there = |x: usize, y: usize| x >= frame && y >= frame && x < w - frame && y < h - frame && px[(y * w + x) * 4 + 3] > 20;
    let (x0, x1) = ((0..w).find(|x| (0..h).any(|y| there(*x, y)))?, (0..w).rfind(|x| (0..h).any(|y| there(*x, y)))? + 1);
    let (y0, y1) = ((0..h).find(|y| (0..w).any(|x| there(x, *y)))?, (0..h).rfind(|y| (0..w).any(|x| there(x, *y)))? + 1);
    let (side, to) = ((x1 - x0).max(y1 - y0), w.max(h));
    if side < 8 || frame == 0 && side * 100 >= to * 72 { return None; }
    let q = side as f32 * 1.04; // a hair of air around it
    let (l, t) = ((x0 + x1) as f32 / 2.0 - q / 2.0, (y0 + y1) as f32 / 2.0 - q / 2.0);
    let dot = |x: i32, y: i32| -> [f32; 4] {
        let k = frame as i32;
        if x < k || y < k || x >= w as i32 - k || y >= h as i32 - k { return [0.0; 4]; }
        let p = &px[(y as usize * w + x as usize) * 4..][..4];
        let a = p[3] as f32 / 255.0;
        [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32]
    };
    let cubic = |f: f32| [((-0.5 * f + 1.0) * f - 0.5) * f, (1.5 * f - 2.5) * f * f + 1.0, ((-1.5 * f + 2.0) * f + 0.5) * f, (0.5 * f - 0.5) * f * f];
    let mut o = Vec::with_capacity(to * to * 4);
    for j in 0..to { for i in 0..to {
        let (x, y) = (l + (i as f32 + 0.5) * q / to as f32 - 0.5, t + (j as f32 + 0.5) * q / to as f32 - 0.5);
        let (cx, cy) = (cubic(x - x.floor()), cubic(y - y.floor()));
        let mut s = [0f32; 4];
        for (b, ky) in cy.iter().enumerate() { for (a, kx) in cx.iter().enumerate() {
            let d = dot(x.floor() as i32 + a as i32 - 1, y.floor() as i32 + b as i32 - 1);
            for (s, d) in s.iter_mut().zip(d) { *s += d * kx * ky }
        } }
        let a = s[3].clamp(0.0, 255.0);
        let f = |v: f32| if a < 0.5 { 0 } else { (v * 255.0 / s[3]).clamp(0.0, 255.0).round() as u8 };
        o.extend([f(s[0]), f(s[1]), f(s[2]), a.round() as u8]);
    } }
    Some(o)
}
/// The start menu loads its pictures again
pub static ANEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Icons made before that are looked at once
pub unsafe fn fill_old(dir: &Path, views: &[&str], mark: &str) {
    let done = dir.join(mark);
    if done.exists() || !dir.exists() { return; }
    let co = crate::gfx::co_start();
    for v in views {
        for f in fs::read_dir(dir.join(v)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")) {
            let Some(p) = crate::gfx::pixels(&f, 256, 256).filter(|p| p.w == p.h && p.w <= 256) else { continue };
            let px: Vec<u8> = p.d.chunks(4).flat_map(|c| { let g = |v: u8| if c[3] == 0 { 0 } else { (v as u32 * 255 / c[3] as u32).min(255) as u8 }; [g(c[2]), g(c[1]), g(c[0]), c[3]] }).collect();
            if let Some(o) = fill(&px, p.w as usize, p.h as usize) { let _ = fs::write(&f, png(&o, p.w, p.h)); }
        }
    }
    let _ = fs::write(done, "1");
    ANEW.store(true, std::sync::atomic::Ordering::Relaxed);
    if co { crate::gfx::co_stop() }
}

fn png(px: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut raw = vec![];
    for r in px.chunks(w as usize * 4) { raw.push(0); raw.extend_from_slice(r) }
    let mut z = vec![0x78, 1]; // zlib, stored as it is
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw { a = (a + *x as u32) % 65521; b = (b + a) % 65521 }
    z.extend_from_slice(&(b << 16 | a).to_be_bytes());
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut part = |t: &[u8], d: &[u8]| {
        o.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let s = o.len();
        o.extend_from_slice(t);
        o.extend_from_slice(d);
        let mut c = !0u32;
        for x in &o[s..] { c ^= *x as u32; for _ in 0..8 { c = if c & 1 != 0 { c >> 1 ^ 0xEDB88320 } else { c >> 1 } } }
        o.extend_from_slice(&(!c).to_be_bytes());
    };
    let mut hd = w.to_be_bytes().to_vec();
    hd.extend_from_slice(&h.to_be_bytes());
    hd.extend_from_slice(&[8, 6, 0, 0, 0]);
    part(b"IHDR", &hd);
    part(b"IDAT", &z);
    part(b"IEND", &[]);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs_start_at_home() {
        let e = std::env::current_exe().unwrap();
        assert_eq!(home(&e.to_string_lossy()).unwrap(), w(e.parent().unwrap()));
        for x in ["ms-settings:", "taskmgr.exe", r"C:\Windows", r"C:\Windows\win.ini", r"C:\not there\a.exe"] { assert!(home(x).is_none(), "{x}") }
    }
    /// Only on a hidden desktop and without rights: qt157.py
    #[test] #[ignore]
    fn opens_the_selector() { run(&std::env::var("DK_OPEN").unwrap()); std::thread::sleep(std::time::Duration::from_secs(5)) }
    /// A small icon in the middle of a big empty picture fills it afterwards, a normal one stays as it is
    #[test]
    fn small_icons_fill() {
        let make = |n: usize, side: usize| { let mut v = vec![0u8; n * n * 4]; let a = (n - side) / 2; for y in a..a + side { for x in a..a + side { v[(y * n + x) * 4..][..4].copy_from_slice(&[200, 40, 10, 255]) } } v };
        assert!(fill(&make(256, 256), 256, 256).is_none() && fill(&make(256, 190), 256, 256).is_none() && fill(&vec![0; 256 * 256 * 4], 256, 256).is_none());
        let mut f = make(128, 46); // as Windows does it
        for (k, c) in [[0, 0, 0, 38], [255, 255, 255, 64], [254, 254, 254, 13]].iter().enumerate() { for a in k..128 - k { for (x, y) in [(a, k), (a, 127 - k), (k, a), (127 - k, a)] { f[(y * 128 + x) * 4..][..4].copy_from_slice(c) } } }
        let o = fill(&f, 128, 128).unwrap();
        assert!(o[3] < 9 && o[(64 * 128 + 5) * 4..][..4] == [200, 40, 10, 255], "{:?} {:?}", &o[..4], &o[(64 * 128 + 5) * 4..][..4]);
        for s in [32, 48, 64, 128] {
            let o = fill(&make(256, s), 256, 256).unwrap();
            let l: Vec<usize> = (0..256).filter(|x| o[(128 * 256 + x) * 4 + 3] > 128).collect();
            assert!(l.len() > 238 && l[0] < 9, "{s}: {}", l.len());
            assert_eq!(&o[(128 * 256 + 128) * 4..][..4], [200, 40, 10, 255]);
        }
    }
}
