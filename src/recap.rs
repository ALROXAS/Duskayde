//! After you close a game: a small card with how long you played, your FPS and the highest heat. The last ones are kept.
use crate::{fps::Frames, gfx::*, panel::{key_name, WHITE}, store::{Store, Theme}};
use std::{mem::{size_of, zeroed}, path::Path, ptr::{null, null_mut}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::Instant};
use windows_sys::Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};

const FILE: &str = "sessions.txt";
const KEPT: usize = 50;
const W: f32 = 440.0;
const H: f32 = 268.0;

/// One time you played: when it ended, the game, seconds, FPS on average and the lowest, heat, FPS from start to end
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Recap { pub when: String, pub key: String, pub name: String, pub secs: u64, pub avg: u32, pub low: u32, pub gpu: u32, pub cpu: u32, pub line: Vec<u32> }
impl Recap {
    fn text(&self) -> String {
        format!("{}|{}|{}|{}|{}|{}|{}|{}|{}", self.when, self.key, self.name, self.secs, self.avg, self.low, self.gpu, self.cpu, self.line.iter().map(u32::to_string).collect::<Vec<_>>().join(","))
    }
    fn of(l: &str) -> Option<Recap> {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() != 9 { return None; }
        let n = |i: usize| p[i].parse::<u32>().ok();
        Some(Recap { when: p[0].into(), key: p[1].into(), name: p[2].into(), secs: p[3].parse().ok()?, avg: n(4)?, low: n(5)?, gpu: n(6)?, cpu: n(7)?, line: p[8].split(',').filter_map(|x| x.parse().ok()).collect() })
    }
    pub fn keep(&self, s: &Store) {
        let old = s.read(FILE);
        let mut l: Vec<String> = old.lines().filter(|l| !l.is_empty()).map(Into::into).collect();
        l.push(self.text());
        s.write(FILE, &l[l.len().saturating_sub(KEPT)..].join("\n"));
    }
    pub fn last(s: &Store) -> Option<Recap> { s.read(FILE).lines().rev().find_map(Recap::of) }
}
/// Average, lowest, and a line of at most 90 points, from one number every second. The lowest: one second in a hundred is slower;
/// loading screens and the moment a game stands still do not count for it.
fn sum(l: &[u16]) -> (u32, u32, Vec<u32>) {
    if l.is_empty() { return (0, 0, vec![]); }
    let mean = |l: &[u16]| (l.iter().map(|x| *x as f64).sum::<f64>() / l.len() as f64).round() as u32;
    let mut o = l.to_vec();
    o.sort_unstable();
    let least = o[o.len() / 2] / 4;
    let o = &o[o.partition_point(|x| *x < least)..];
    let step = l.len().div_ceil(90).max(1);
    (mean(l), o[o.len() / 100] as u32, l.chunks(step).map(mean).collect())
}
fn long(s: u64) -> String { let m = s / 60; if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else if m > 0 { format!("{m} min") } else { format!("{s} s") } }

/// Counts while you play. The overlay measures the FPS already; when it does not (hidden, off), this does.
#[derive(Default)]
pub struct Play { fps: Vec<u16>, own: Option<Frames> }
impl Play {
    pub fn start(&mut self) { self.fps.clear() }
    /// Once a second while the game is in front (0 = it is not)
    pub unsafe fn second(&mut self, pid: u32, over: Option<&Frames>, test: Option<&Path>) {
        if let Some(d) = test { if pid != 0 { if let Some(v) = std::fs::read_to_string(d.join("fps.txt")).ok().and_then(|t| t.trim().parse().ok()) { self.fps.push(v) } } return; }
        let theirs = over.filter(|o| pid != 0 && o.of() == pid);
        if pid == 0 || theirs.is_some() { if let Some(f) = &mut self.own { f.target(0) } }
        let st = if pid == 0 { None } else if let Some(o) = theirs { o.stats() } else {
            let f = self.own.get_or_insert_with(|| Frames::new("DuskaydePlay"));
            f.target(pid);
            f.stats()
        };
        if let Some(x) = st { if x.fps >= 1.0 && x.fps < 2000.0 { self.fps.push(x.fps.round() as u16) } }
    }
    pub unsafe fn end(&mut self, key: String, name: String, secs: u64, gpu: f32, cpu: f32) -> Recap {
        if let Some(f) = &mut self.own { f.target(0) }
        let (avg, low, line) = sum(&std::mem::take(&mut self.fps));
        Recap { when: crate::shell::now(), key, name, secs, avg, low, gpu: gpu.round() as u32, cpu: cpu.round() as u32, line }
    }
}

// ---------------------------------------------------------------- the card
static CLICKED: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT, // the game keeps the keyboard
        WM_LBUTTONUP | WM_RBUTTONUP => { CLICKED.store(true, Relaxed); ShowWindow(h, SW_HIDE); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
pub struct Win { h: HWND, _target: Com, _root: Visual, body: Visual, until: Option<Instant>, pub shown: bool }
impl Win {
    pub unsafe fn new(g: &Gfx, test: bool) -> Win {
        let cls = wide(if test { "DuskaydeRecapTest" } else { "DuskaydeRecap" });
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(proc);
        (wc.hInstance, wc.lpszClassName, wc.hCursor) = (inst, cls.as_ptr(), LoadCursorW(null_mut(), IDC_ARROW));
        RegisterClassW(&wc);
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, cls.as_ptr(), wide("Duskayde Summary").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
        let (root, body) = (g.visual(), g.visual());
        root.add(&body);
        let _target = g.attach(h, &root);
        Win { h, _target, _root: root, body, until: None, shown: false }
    }
    /// Twice a second: its time is over, or you clicked it
    pub unsafe fn step(&mut self) {
        if !self.shown { return; }
        if CLICKED.swap(false, Relaxed) || self.until.is_some_and(|t| Instant::now() > t) { self.hide() }
    }
    pub unsafe fn hide(&mut self) { ShowWindow(self.h, SW_HIDE); self.shown = false }
    pub unsafe fn close(&self) { DestroyWindow(self.h); }
    /// At the bottom right of this screen, or of the first one
    pub unsafe fn show(&mut self, g: &Gfx, s: &Store, t: Theme, r: &Recap, screen: Option<RECT>, secs: u64) {
        let area = screen.unwrap_or_else(|| { let mut a: RECT = zeroed(); SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut a as *mut RECT as *mut _, 0); a });
        let mut m: windows_sys::Win32::Graphics::Gdi::MONITORINFO = zeroed();
        m.cbSize = size_of::<windows_sys::Win32::Graphics::Gdi::MONITORINFO>() as u32;
        windows_sys::Win32::Graphics::Gdi::GetMonitorInfoW(windows_sys::Win32::Graphics::Gdi::MonitorFromRect(&area, 2), &mut m);
        let q = m.rcMonitor;
        let k = ((q.right - q.left) as f32 / 2560.0).min((q.bottom - q.top) as f32 / 1440.0).clamp(0.6, 4.0);
        self.draw(g, s, t, r, k);
        g.commit();
        let (w, h, gap) = ((W * k).ceil() as i32, (H * k).ceil() as i32, (18.0 * k) as i32);
        CLICKED.store(false, Relaxed);
        SetWindowPos(self.h, HWND_TOPMOST, area.right - w - gap, area.bottom - h - gap, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        (self.shown, self.until) = (true, Some(Instant::now() + std::time::Duration::from_secs(secs)));
    }
    unsafe fn draw(&self, g: &Gfx, s: &Store, t: Theme, r: &Recap, k: f32) {
        let app = r.key.split_once('/').and_then(|(v, f)| s.apps(crate::store::VIEWS.iter().find(|x| **x == v)?).into_iter().find(|a| a.file == f));
        let art = app.and_then(|a| s.pictures(&a).0).and_then(|p| pixels(&p, (W * k) as u32, (H * k) as u32)).and_then(|p| Some((g.bitmap(&p)?, p.w as f32 / p.h as f32)));
        let n = |v: u32, end: &str| if v == 0 { "--".to_string() } else { format!("{v}{end}") };
        g.round_clip(&self.body, W * k, H * k, 16.0 * k);
        g.paint(&self.body, W, H, k, |p| {
            let all = rect(0.0, 0.0, W, H);
            p.fill(all, 0.0, t.bg.a(1.0));
            match &art {
                Some((b, q)) => { let iw = W.max(H * q); p.image(b, rect((W - iw) / 2.0, (H - iw / q) / 2.0, iw, iw / q), 1.0) }
                None => p.gradient(all, 0.0, (0.0, 0.0), (W, H), &[(0.0, t.steel.a(0.30)), (1.0, t.red.a(0.40))]),
            }
            p.gradient(all, 0.0, (0.0, 0.0), (0.0, H), &[(0.0, t.bg.a(0.55)), (0.36, t.bg.a(0.80)), (0.6, t.bg.a(0.93)), (1.0, t.bg.a(0.96))]);
            // ---- the game and the time
            p.text("YOU PLAYED", rect(22.0, 16.0, 200.0, 16.0), 11.0, true, t.red, Al::L);
            let time = long(r.secs);
            let tw = g.width(&time, 28.0, true) + 6.0;
            let room = W - 44.0 - tw - 12.0;
            let size = (room / g.width(&r.name, 10.0, true).max(1.0) * 10.0).clamp(13.0, 22.0);
            p.text(&crate::ar::raw(&r.name), rect(22.0, 32.0, room, 34.0), size, true, WHITE, Al::L);
            p.text(&time, rect(W - 22.0 - tw, 28.0, tw, 38.0), 28.0, true, WHITE, Al::R);
            // ---- four numbers
            let q = (W - 44.0) / 4.0;
            for (i, (v, name, c)) in [(n(r.avg, ""), "AVERAGE FPS", t.red), (n(r.low, ""), "LOWEST FPS", t.text), (n(r.gpu, "\u{b0}"), "GRAPHICS CARD", t.text), (n(r.cpu, "\u{b0}"), "PROCESSOR", t.text)].into_iter().enumerate() {
                let x = 22.0 + i as f32 * q;
                if i > 0 { p.fill(rect(x - 9.0, 88.0, 1.0, 40.0), 0.0, WHITE.a(0.14)) }
                p.text(&v, rect(x, 80.0, q - 10.0, 32.0), 26.0, true, c, Al::L);
                p.text(name, rect(x, 112.0, q, 16.0), 10.5, true, t.text.a(0.75), Al::L);
            }
            // ---- FPS from start to end
            let b = rect(22.0, 156.0, W - 44.0, 70.0);
            if r.line.len() > 1 {
                p.text("FPS FROM START TO END", rect(22.0, 138.0, 220.0, 15.0), 10.0, true, t.dim, Al::L);
                let most = *r.line.iter().max().unwrap_or(&1);
                p.text(&format!("most {most}"), rect(W - 142.0, 138.0, 120.0, 15.0), 10.0, true, t.dim, Al::R);
                let top = (most as f32 * 1.08).max(1.0);
                let l: Vec<[f32; 2]> = r.line.iter().enumerate().map(|(i, v)| [b.l + i as f32 * (b.r - b.l) / (r.line.len() - 1) as f32, b.b - *v as f32 / top * (b.b - b.t)]).collect();
                p.fill(rect(b.l, b.b, b.r - b.l, 1.0), 0.0, WHITE.a(0.16));
                let mut under = l.clone();
                under.extend([[b.r, b.b], [b.l, b.b]]);
                p.polys(&[under], (0.0, b.t), (0.0, b.b), &[(0.0, t.red.a(0.42)), (1.0, t.red.a(0.02))]);
                p.line(&l, 2.0, t.red);
            } else { p.text(if r.avg > 0 { "Too short for a line" } else { "The FPS could not be read this time" }, b, 12.5, false, t.dim, Al::C) }
            let when = r.when.replace('T', "  ");
            p.text(when.get(..17).unwrap_or(&when), rect(22.0, H - 30.0, 200.0, 18.0), 11.0, false, t.dim, Al::L);
            if s.on("k_recap") { let (m, k) = s.hotkey(9); if let Some(x) = key_name(m, k) { p.text(&format!("{x}  SHOWS IT AGAIN"), rect(W - 262.0, H - 30.0, 240.0, 18.0), 10.0, true, t.dim, Al::R) } }
            p.edge(rect(0.5, 0.5, W - 1.0, H - 1.0), 15.5, (0.0, 0.0), (W, H), &[(0.0, t.steel.a(0.75)), (1.0, t.red.a(0.95))], 1.4);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sums_up() {
        assert_eq!(sum(&[]), (0, 0, vec![]));
        let mut l = vec![100u16; 990];
        l.extend([60; 20]); // now and then slower
        l.extend([5; 10]); // a loading screen: not the lowest
        let (avg, low, line) = sum(&l);
        assert_eq!((avg, low), (98, 60));
        assert!(line.len() <= 90 && line[0] == 100);
        assert_eq!(sum(&[60]), (60, 60, vec![60]));
        assert_eq!(sum(&[0, 0, 0]).1, 0);
        assert_eq!((long(42), long(300), long(3900)), ("42 s".into(), "5 min".into(), "1 h 5 min".into()));
    }
    #[test]
    fn kept_and_read_again() {
        let r = Recap { when: "2026-12-23T21:30:00".into(), key: "Vault/A.url".into(), name: "A".into(), secs: 61, avg: 90, low: 40, gpu: 70, cpu: 80, line: vec![1, 2] };
        assert_eq!(Recap::of(&r.text()), Some(r.clone()));
        assert_eq!(Recap::of("nothing"), None);
        assert!(Recap::of(&Recap { line: vec![], ..r }.text()).unwrap().line.is_empty());
    }
}
