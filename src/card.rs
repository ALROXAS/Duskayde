//! Rest the mouse on an icon: a card with its picture behind, your hours, this week, prizes, size, version.
//! Everything is read from files on this PC (our own lists and Steam's), on a thread of its own.
use crate::{extra, game, gfx::*, json::json, panel::{Glide, Panel, WHITE}, place, Hit, shell, store::*, tune, updates};
use std::{fs, path::{Path, PathBuf}, sync::Mutex};
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

const W: f32 = 344.0;
const H: f32 = 214.0;
const SPARE: f32 = 12.0; // the picture is a little bigger than the card, so it can move

#[derive(Default)]
pub struct Facts {
    key: String, name: String, tag: String, running: String, art: Option<Pix>, logo: Option<Pix>, icon: Option<Pix>,
    facts: Vec<(String, &'static str)>, week: [f64; 7], day: usize, prizes: Option<(u32, u32, String)>, line: String,
}
static NEWS: Mutex<Option<Facts>> = Mutex::new(None);

pub struct Card {
    pub root: Visual, shade: Visual, body: Visual, art: Visual, front: Visual,
    want: String, shown: String, tile: Rect, // what the mouse rests on, and where that is
    show: Glide, time: f32, side: f32, at: (f32, f32), z: f32, h: f32, px: Glide, py: Glide,
}
impl Card {
    pub unsafe fn new(g: &Gfx) -> Card {
        let mut root = g.visual();
        g.fade(&mut root);
        let (shade, body, art, front) = (g.visual(), g.visual(), g.visual(), g.visual());
        root.add(&shade);
        root.add(&body);
        body.add(&art);
        body.add(&front);
        root.at(-9000.0, 0.0);
        let z = Glide::new(0.0);
        Card { root, shade, body, art, front, want: String::new(), shown: String::new(), tile: rect(0.0, 0.0, 0.0, 0.0), show: z, time: 1.0, side: 1.0, at: (0.0, 0.0), z: 1.0, h: H, px: z, py: z }
    }
    pub fn still(&self) -> bool { self.show.still() && ((self.time >= 1.0 && self.px.still() && self.py.still()) || self.show.v == 0.0) }
    pub fn step(&mut self, dt: f32, m: f32) {
        self.show.step(dt, if self.show.to > 0.0 { 13.0 } else { 22.0 } * m);
        self.time = (self.time + dt * m / 1.5).min(1.0);
        self.px.step(dt, 9.0 * m);
        self.py.step(dt, 9.0 * m);
    }
    /// Covered or asleep: nothing may stay halfway
    pub fn finish(&mut self) { (self.show.v, self.time, self.px.v, self.py.v) = (self.show.to, 1.0, self.px.to, self.py.to) }
    pub unsafe fn place(&self, k: f32) {
        let e = self.show.v;
        if e <= 0.001 && self.show.to == 0.0 { self.root.at(-9000.0, 0.0); return; }
        let (w, h) = (W * self.z * k, self.h * self.z * k);
        self.root.opacity(e);
        self.root.at((self.at.0 - self.side * (1.0 - e) * 16.0) * k, self.at.1 * k);
        self.root.turn(0.94 + 0.06 * e, 0.0, if self.side > 0.0 { 0.0 } else { w }, h / 2.0); // out of its icon
        let far = (1.0 - self.time).powi(3);
        let q = k * self.z;
        self.art.at((self.px.v - 1.0) * SPARE * q, (self.py.v - 1.0) * SPARE * q);
        self.art.turn(1.0 + far * 0.14, 0.0, w / 2.0, h / 2.0);
        self.front.at(0.0, far * 10.0 * q);
    }
    unsafe fn draw(&mut self, g: &Gfx, s: &Store, t: Theme, k: f32, f: &Facts) {
        let hh = self.h;
        let k = k * self.z;
        let pic = |p: &Option<Pix>| p.as_ref().and_then(|p| Some((g.bitmap(p)?, p.w as f32 / p.h as f32)));
        let (art, logo, icon) = (pic(&f.art), pic(&f.logo), pic(&f.icon));
        let dark = s.num("card_dark", 70.0) / 100.0;
        g.round_clip(&self.body, W * k, hh * k, 14.0 * k);
        self.shade.at(-20.0 * k, -14.0 * k);
        g.paint(&self.shade, W + 40.0, hh + 40.0, k, |p| for i in 0..10 { let x = i as f32 * 2.0; p.fill(rect(x, x, W + 40.0 - x * 2.0, hh + 40.0 - x * 2.0), 34.0 - x, Color(0.0, 0.0, 0.0, 0.055)) });
        let (aw, ah) = (W + SPARE * 2.0, hh + SPARE * 2.0);
        g.paint(&self.art, aw, ah, k, |p| {
            p.fill(rect(0.0, 0.0, aw, ah), 0.0, t.bg.a(1.0));
            match &art {
                Some((b, q)) => { let iw = aw.max(ah * q); p.image(b, rect((aw - iw) / 2.0, (ah - iw / q) / 2.0, iw, iw / q), if logo.is_none() && icon.is_some() { 0.75 } else { 1.0 }) }
                None => p.gradient(rect(0.0, 0.0, aw, ah), 0.0, (0.0, 0.0), (aw, ah), &[(0.0, t.steel.a(0.30)), (1.0, t.red.a(0.40))]),
            }
        });
        g.paint(&self.front, W, hh, k, |p| {
            let all = rect(0.0, -12.0, W, hh + 24.0);
            p.gradient(all, 0.0, (0.0, 0.0), (0.0, hh), &[(0.0, t.bg.a(dark * 0.55)), (0.40, t.bg.a(dark * 0.62)), (0.68, t.bg.a((dark * 1.25).min(0.97))), (1.0, t.bg.a((dark * 1.36).min(0.98)))]);
            p.gradient(all, 0.0, (0.0, 0.0), (W * 0.8, 0.0), &[(0.0, t.bg.a(dark * 0.5)), (1.0, t.bg.a(0.0))]);
            // ---- name or logo, what it is
            let mut x = 16.0;
            if let (Some((b, _)), true) = (&icon, logo.is_none()) { p.image(b, rect(16.0, 16.0, 52.0, 52.0), 1.0); x = 80.0 }
            let chip = |s: &str, r: f32, y: f32, on: bool| {
                let w = g.width(s, 10.5, true) + 18.0;
                let b = rect(r - w, y, w, 21.0);
                p.fill(b, 10.5, if on { t.red.a(0.95) } else { t.bg.a(0.72) });
                if !on { p.stroke(b, 10.5, WHITE.a(0.16), 1.0) }
                p.text(s, b, 10.5, true, if on { WHITE } else { t.text }, Al::C);
            };
            let mut y = 14.0;
            if !f.running.is_empty() { chip(&f.running, W - 14.0, y, true); y += 26.0 }
            if !f.tag.is_empty() { chip(&f.tag, W - 14.0, y, false) }
            match &logo {
                Some((b, q)) => { let (mut lw, mut lh) = (72.0 * q, 72.0); if lw > 176.0 { (lw, lh) = (176.0, 176.0 / q) } p.image(b, rect(16.0, 14.0 + (72.0 - lh) / 2.0, lw, lh), 1.0) }
                None => {
                    let room = W - x - 14.0 - if f.running.is_empty() && f.tag.is_empty() { 0.0 } else { 108.0 };
                    let big = (room / g.width(&f.name, 10.0, true).max(1.0) * 10.0).clamp(14.0, 21.0);
                    p.text(&f.name, rect(x, 20.0, room, 26.0), big, true, WHITE, Al::L);
                    p.text(&f.line, rect(x, 46.0, W - x - 14.0, 18.0), 11.5, false, t.dim, Al::L);
                }
            }
            // ---- the numbers
            let mut x = 16.0;
            for (i, (v, n)) in f.facts.iter().take(3).enumerate() {
                let w = g.width(v, 18.0, true).max(g.width(n, 10.0, true)).min(150.0) + 4.0;
                if x + w > W - 8.0 { break; }
                if i > 0 { p.fill(rect(x - 11.0, 102.0, 1.0, 30.0), 0.0, WHITE.a(0.18)) }
                p.edged("Bahnschrift", v, rect(x, 98.0, w, 22.0), 18.0, true, if i == 0 { t.red } else { t.text }, Al::L, 1.3, t.bg.a(0.45));
                p.edged("Bahnschrift", n, rect(x, 120.0, w, 14.0), 10.0, true, t.text.a(0.8), Al::L, 1.0, t.bg.a(0.4));
                x += w + 20.0;
            }
            // ---- the last seven days, today is red
            let days = f.week.iter().any(|m| *m >= 1.0);
            let right = if days { W - 148.0 } else { W - 16.0 };
            if days {
                let most = f.week.iter().cloned().fold(30.0, f64::max);
                for (i, m) in f.week.iter().enumerate() {
                    let (l, h, me) = (W - 128.0 + i as f32 * 16.4, (34.0 * *m / most) as f32, i == 6);
                    p.fill(rect(l, 150.0, 10.0, 34.0), 3.0, WHITE.a(0.07));
                    if *m >= 1.0 { let h = h.max(4.0); p.fill(rect(l, 184.0 - h, 10.0, h), 3.0, if me { t.red } else { t.steel }) }
                    p.text(["M", "T", "W", "T", "F", "S", "S"][(f.day + 1 + i) % 7], rect(l - 3.0, 186.0, 16.0, 14.0), 9.5, me, if me { t.text } else { t.dim }, Al::C);
                }
            }
            match &f.prizes {
                Some((a, b, last)) => {
                    let part = *a as f32 / (*b).max(1) as f32;
                    p.icon('\u{E734}', rect(14.0, 146.0, 18.0, 18.0), 13.0, t.red);
                    p.text(&format!("{a} / {b}"), rect(36.0, 146.0, 90.0, 18.0), 13.5, true, t.text, Al::L);
                    p.text(&format!("{:.0} %", part * 100.0), rect(right - 60.0, 146.0, 60.0, 18.0), 12.0, true, t.dim, Al::R);
                    p.fill(rect(16.0, 168.0, right - 16.0, 6.0), 3.0, WHITE.a(0.12));
                    if *a > 0 { let w = ((right - 16.0) * part).max(6.0); p.gradient(rect(16.0, 168.0, w, 6.0), 3.0, (16.0, 0.0), (16.0 + w, 0.0), &[(0.0, t.steel), (1.0, t.red)]) }
                    let l = if last.is_empty() { "No achievements yet".into() } else { format!("Last: {last}") };
                    p.text(&l, rect(16.0, 180.0, right - 16.0, 18.0), 11.0, false, t.dim, Al::L);
                }
                None => if logo.is_some() && !f.line.is_empty() { p.text(&f.line, rect(16.0, 180.0, right - 16.0, 18.0), 11.5, false, t.dim, Al::L) }
            }
            p.edge(rect(0.5, 0.5, W - 1.0, hh - 1.0), 13.5, (0.0, 0.0), (W, hh), &[(0.0, t.steel.a(0.75)), (1.0, t.red.a(0.95))], 1.2);
        });
    }
}

impl Panel {
    /// The mouse went to something else, you clicked, scrolled, opened a page
    pub unsafe fn card_away(&mut self) {
        KillTimer(self.h, 3);
        self.card.want.clear();
        self.card.show.to = 0.0;
    }
    pub unsafe fn card_hover(&mut self, h: Hit) {
        self.card_away();
        let Hit::Tile(i) = h else { return };
        if !self.s.on("card") || self.dragging() { return; }
        let Some((a, tile)) = self.tile_at(i) else { return };
        (self.card.want, self.card.tile) = (format!("{}/{}", a.view, a.file), tile);
        SetTimer(self.h, 3, (self.s.num("card_wait", 300.0) as u32).max(10), None);
    }
    /// You rest there: look everything up
    pub unsafe fn card_due(&mut self) {
        KillTimer(self.h, 3);
        let Some(a) = self.card_app() else { return };
        let (s, q) = (self.s.clone(), self.k * self.s.num("card_size", 100.0) / 100.0);
        std::thread::spawn(move || {
            let f = gather(&s, &a, q);
            *NEWS.lock().unwrap() = Some(f);
            updates::tell(11);
            // a game with a launcher: its size, measured once a day while you already see the card
            if matches!(a.view, "Games" | "Vault") && s.steam_id(&a).is_empty() {
                let com = unsafe { co_start() };
                let new = unsafe { place::measure(&s, &a) };
                if com { unsafe { co_stop() } }
                if new { *NEWS.lock().unwrap() = Some(gather(&s, &a, q)); updates::tell(11) }
            }
        });
    }
    pub unsafe fn card_news(&mut self) {
        let Some(f) = NEWS.lock().unwrap().take() else { return };
        if f.key != self.card.want || f.key.is_empty() { return; } // you are somewhere else by now
        let (w, h, k) = (self.w, self.ht, self.k);
        let t = self.card.tile;
        let c = &mut self.card;
        let same = c.show.to > 0.0 && c.shown == f.key; // only a number is new: it stays as it is
        c.shown.clone_from(&f.key);
        c.z = (self.s.num("card_size", 100.0) / 100.0).min((w - 16.0) / W).min((h - 16.0) / H);
        c.h = if f.prizes.is_none() && f.week.iter().all(|m| *m < 1.0) && (f.logo.is_none() || f.line.is_empty()) { if f.facts.is_empty() { 88.0 } else { 146.0 } } else { H }; // nothing for the lower part
        let (cw, ch) = (W * c.z, c.h * c.z);
        let mut y = (t.t + t.b - ch) / 2.0;
        let x = if t.r + 6.0 + cw <= w - 8.0 { c.side = 1.0; t.r + 6.0 } else if t.l - 6.0 - cw >= 8.0 { c.side = -1.0; t.l - 6.0 - cw }
            else { c.side = 1.0; y = if t.b + 4.0 + ch <= h - 8.0 { t.b + 4.0 } else { t.t - ch - 4.0 }; ((t.l + t.r - cw) / 2.0).clamp(8.0, w - cw - 8.0) }; // no room beside it
        c.at = (x, y.clamp(8.0, (h - ch - 8.0).max(8.0)));
        if !same { (c.time, c.show, c.px, c.py) = (0.0, Glide { v: 0.0, to: 1.0 }, Glide::new(0.0), Glide::new(0.0)) }
        c.draw(&self.g, &self.s, self.t, k, &f);
        c.place(k);
        self.g.commit();
    }
    /// The picture follows the mouse a little
    pub fn card_mouse(&mut self, x: f32, y: f32) {
        let c = &mut self.card;
        if c.show.to == 0.0 { return; }
        let t = c.tile;
        c.px.to = (1.0 - 2.0 * (x - t.l) / (t.r - t.l)).clamp(-1.0, 1.0) * 0.8;
        c.py.to = (1.0 - 2.0 * (y - t.t) / (t.b - t.t)).clamp(-1.0, 1.0) * 0.8;
    }
    fn card_app(&self) -> Option<App> {
        let (v, f) = self.card.want.split_once('/')?;
        self.s.apps(VIEWS.iter().find(|x| **x == v)?).into_iter().find(|a| a.file == f)
    }
}

/// Days since 1970, of 2026-12-20
pub fn day(d: &str) -> Option<i64> {
    let mut p = d.get(..10)?.split('-').filter_map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (p.next()?, p.next()?, p.next()?);
    let y = if m <= 2 { y - 1 } else { y };
    let (era, doy) = (y.div_euclid(400), (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1);
    let yoe = y - era * 400;
    Some(era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468)
}
pub fn secs(t: &str) -> Option<i64> {
    let mut p = t.get(11..19)?.split(':').filter_map(|x| x.parse::<i64>().ok());
    Some(day(t)? * 86400 + p.next()? * 3600 + p.next()? * 60 + p.next()?)
}
fn long(min: f64) -> String {
    if min < 60.0 { format!("{min:.0} min") } else if min < 6000.0 { format!("{:.1} h", min / 60.0).replace(".0 h", " h") } else { format!("{:.0} h", min / 60.0) }
}
/// What Steam wrote down about a game of yours: minutes, minutes in two weeks, last played (seconds, UTC)
fn steam_played(t: &str, id: &str) -> Option<(f64, f64, i64)> {
    let l: Vec<&str> = t.lines().collect();
    let me = format!("\"{id}\"");
    for i in 0..l.len().saturating_sub(1) {
        if l[i].trim() != me || l[i + 1].trim() != "{" { continue; }
        let end = format!("{}}}", &l[i + 1][..l[i + 1].find('{')?]);
        let b = l[i + 2..].iter().take_while(|x| x.trim_end() != end).cloned().collect::<Vec<_>>().join("\n");
        let n = |k: &str| game::vdf(&b, k).next().and_then(|x| x.parse::<f64>().ok());
        if n("Playtime").is_none() && n("LastPlayed").is_none() { continue; }
        return Some((n("Playtime").unwrap_or(0.0), n("Playtime2wks").unwrap_or(0.0), n("LastPlayed").unwrap_or(0.0) as i64));
    }
    None
}
/// The folder of whoever used Steam last on this PC
pub fn steam_user() -> Option<PathBuf> {
    fs::read_dir(shell::steam()?.join("userdata")).ok()?.flatten().map(|e| e.path().join("config"))
        .filter_map(|p| Some((fs::metadata(p.join("localconfig.vdf")).ok()?.modified().ok()?, p))).max_by_key(|x| x.0).map(|x| x.1)
}
fn prizes(t: &str) -> Option<(u32, u32, String)> {
    let j = json(t);
    let d = j.arr().iter().find(|x| x.arr().first().is_some_and(|n| n.str() == "achievements"))?.arr().get(1)?.get("data");
    let n = d.get("nTotal").num() as u32;
    let last = d.get("vecHighlight").arr().iter().filter(|a| a.get("rtUnlocked").num() > 0.0).max_by_key(|a| a.get("rtUnlocked").num() as i64);
    (n > 0).then(|| (d.get("nAchieved").num() as u32, n, last.map_or(String::new(), |a| a.get("strName").str().trim().into())))
}

fn gather(s: &Store, a: &App, q: f32) -> Facts {
    let key = format!("{}/{}", a.view, a.file);
    let (now, id) = (shell::now(), s.steam_id(a));
    let game = matches!(a.view, "Games" | "Vault");
    let today = day(&now).unwrap_or(0);
    let mut f = Facts { key: key.clone(), name: a.name.clone(), day: (today + 3).rem_euclid(7) as usize, ..Facts::default() };
    let com = unsafe { co_start() };
    // ---- our own lists
    let (mut min, mut two, mut age) = (0.0, 0.0, i64::MAX);
    let ago = |t: &str| Some((secs(&now)? - secs(t)?).max(0));
    for l in s.read("play.txt").lines() {
        let mut p = l.splitn(3, '|');
        if let (Some(m), Some(t), Some(k)) = (p.next(), p.next(), p.next()) { if k == key { min = m.parse().unwrap_or(0.0); age = age.min(ago(t).unwrap_or(i64::MAX)) } }
    }
    let opened = s.read("opened.txt").lines().find_map(|l| l.split_once('=').filter(|x| x.1 == key).and_then(|x| ago(x.0)));
    for l in s.read("play-days.txt").lines() {
        let mut p = l.splitn(3, '|');
        let (Some(d), Some(m), Some(k)) = (p.next(), p.next(), p.next()) else { continue };
        let Some(n) = day(d).map(|d| today - d).filter(|n| (0..7).contains(n) && k == key) else { continue };
        f.week[6 - n as usize] += m.parse().unwrap_or(0.0);
    }
    // ---- Steam's: it counted from the day you bought it
    if !id.is_empty() {
        if let Some((text, lib)) = game::manifest(&id) {
            let b: u64 = game::vdf(&text, "SizeOnDisk").next().and_then(|x| x.parse().ok()).unwrap_or(0);
            if b > 0 { f.tag = format!("{} \u{b7} {}:", updates::big(b), lib.to_string_lossy().chars().next().unwrap_or('C').to_ascii_uppercase()) }
        }
        if let (true, Some(u)) = (s.on("card_steam"), steam_user()) {
            if let Some((m, w, last)) = steam_played(&String::from_utf8_lossy(&fs::read(u.join("localconfig.vdf")).unwrap_or_default()), &id) {
                (min, two) = (crate::hours::of(s, &key, &id, &u, m, last), w);
                if last > 0 { age = age.min((shell::utc() - last).max(0)) }
            }
            f.prizes = prizes(&fs::read_to_string(u.join("librarycache").join(format!("{id}.json"))).unwrap_or_default());
        }
    }
    // ---- the program itself: version, who made it, running now
    let target = if id.is_empty() { unsafe { shell::link_target(&s.path(a)) } } else { String::new() };
    let exe = Path::new(&target);
    let told = |w: &str| if target.to_lowercase().ends_with(".exe") { unsafe { tune::told(exe, w) } } else { String::new() };
    let (mut pids, mut real) = (vec![], game && !id.is_empty()); // real = a game, not a launcher or tool next to them
    unsafe {
        let all = game::running();
        if game {
            let g = game::catalog(s);
            if let Some(g) = g.iter().find(|g| g.key == key) {
                real |= !g.procs.is_empty();
                pids = all.iter().filter(|p| g.procs.contains(&p.1)).map(|p| p.0).collect();
                if pids.is_empty() && !id.is_empty() { pids = all.iter().filter(|p| game::find(std::slice::from_ref(g), &game::path_of(p.0)).is_some()).map(|p| p.0).collect() }
            }
        } else if let Some(n) = exe.file_stem().map(|n| n.to_string_lossy().to_lowercase()).filter(|n| !n.is_empty() && !["update", "cmd", "powershell", "explorer"].contains(&n.as_str())) {
            pids = all.iter().filter(|p| p.1 == n).map(|p| p.0).collect();
        }
        if !pids.is_empty() { f.running = "RUNNING".into() }
        let ram: u64 = pids.iter().map(|p| game::memory(*p)).sum();
        if !real && ram > 0 { f.facts.push((updates::big(ram), "MEMORY NOW")) }
    }
    if real || min >= 1.0 {
        f.facts.push(if min >= 1.0 { (long(min), "PLAYED") } else { ("Not yet".into(), "PLAYED") });
        let w: f64 = f.week.iter().sum();
        if w >= 1.0 { f.facts.push((long(w), "THIS WEEK")) } else if two >= 1.0 { f.facts.push((long(two), "LAST 2 WEEKS")) }
    }
    let when = |s: i64| { let t = updates::ago(s as u64); if t == "now" { "Just now".into() } else if t == "yesterday" { "Yesterday".into() } else if s > 86400 * 730 { format!("{} years ago", s / 31_557_600) } else if s > 86400 * 60 { format!("{} months ago", s / 2_629_800) } else { t } };
    if age != i64::MAX && pids.is_empty() { f.facts.push((when(age), "LAST PLAYED")) } else if let (Some(o), false) = (opened, real) { f.facts.push((when(o), "LAST OPENED")) }
    if !real {
        let v = told("ProductVersion");
        let v = v.split([' ', '+', '-']).next().unwrap_or("").replace(',', ".");
        if !v.is_empty() && v.len() < 18 { f.facts.push((v, "VERSION")) }
    }
    f.line = match if a.view == "Vault" { extra::line_of(s, a, &key) } else { None } {
        Some(l) => l,
        None => { let (c, d) = (told("CompanyName"), told("FileDescription")); if c.is_empty() { d } else if d.is_empty() || d.eq_ignore_ascii_case(&a.name) { c } else { format!("{d} \u{b7} {c}") } }
    };
    if let (true, Some((p, b))) = (f.tag.is_empty() && game, place::known(s, &key)) { f.tag = format!("{} \u{b7} {}:", updates::big(b), p.to_string_lossy().chars().next().unwrap_or('C').to_ascii_uppercase()) }
    if f.tag.is_empty() && target.get(1..2) == Some(":") { f.tag = format!("Drive {}:", target[..1].to_uppercase()) }
    // ---- pictures, already in the size they are shown in
    if s.on("card_art") {
        let (art, logo) = s.pictures(a);
        f.art = art.and_then(|p| unsafe { pixels(&p, ((W + SPARE * 2.0) * q) as u32, ((H + SPARE * 2.0) * q) as u32) });
        f.logo = logo.and_then(|p| unsafe { pixels(&p, (176.0 * q) as u32, 1) });
        if f.logo.as_ref().is_some_and(|l| l.w > l.h * 9 || l.h > l.w * 2) { f.logo = None }
    }
    if f.logo.is_none() { f.icon = unsafe { pixels(&s.icon(a), (52.0 * q) as u32, 1) } }
    if f.art.is_none() && s.on("card_art") { f.art = unsafe { pixels(&s.icon(a), 36, 1) }.map(soft) } // its own colours instead
    if com { unsafe { co_stop() } }
    f
}
/// A small picture with everything washed out, to be shown big
fn soft(mut p: Pix) -> Pix {
    let (w, h) = (p.w as i32, p.h as i32);
    for _ in 0..3 {
        let old = p.d.clone();
        for y in 0..h { for x in 0..w { for c in 0..4 {
            let (mut sum, mut n) = (0u32, 0u32);
            for dy in -3..=3 { for dx in -3..=3 { sum += old[((y + dy).clamp(0, h - 1) * w + (x + dx).clamp(0, w - 1)) as usize * 4 + c] as u32; n += 1 } }
            p.d[(y * w + x) as usize * 4 + c] = (sum / n) as u8;
        } } }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates_and_steam() {
        assert_eq!(day("1970-01-01"), Some(0));
        assert_eq!(day("2026-12-20"), Some(20807));
        assert_eq!(day("x"), None);
        assert_eq!(secs("1970-01-02T01:01:01"), Some(90061));
        assert_eq!((day("2026-12-20").unwrap() + 3) % 7, 6); // a Sunday
        assert_eq!((long(53.0), long(90.0), long(120.0), long(6000.0)), ("53 min".into(), "1.5 h".into(), "2 h".into(), "100 h".into()));
        let t = "\"a\"\n{\n\t\"7\"\n\t{\n\t\t\"x\"\t\t\"1\"\n\t}\n\t\"apps\"\n\t{\n\t\t\"7\"\n\t\t{\n\t\t\t\"LastPlayed\"\t\t\"5\"\n\t\t\t\"cloud\"\n\t\t\t{\n\t\t\t}\n\t\t\t\"Playtime\"\t\t\"12\"\n\t\t}\n\t}\n}";
        assert_eq!(steam_played(t, "7"), Some((12.0, 0.0, 5)));
        assert_eq!(steam_played(t, "8"), None);
        let p = prizes(r#"[["x",{}],["achievements",{"data":{"nTotal":4,"nAchieved":2,"vecHighlight":[{"strName":"A","rtUnlocked":1},{"strName":"B ","rtUnlocked":9}]}}]]"#);
        assert_eq!(p, Some((2, 4, "B".into())));
        assert_eq!(prizes("no"), None);
    }
}
