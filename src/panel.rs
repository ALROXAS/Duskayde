//! The panel: tabs on the right, tiles, settings page, search, drag to arrange.
use crate::{bar::Bar, card::Card, lists::{ink, Act, List}, scene::Scene, start::Start, updates, extra, extras, game::{self, Event, Game, Tracker}, gfx::*, overlay::Overlay, shell, sound::{self, Ev}, settings::*, store::*, tray::Tray, widget::Widget};
use std::{collections::HashMap, fs, mem::{size_of, zeroed}, path::PathBuf, ptr::{null, null_mut}, time::Instant};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::*, Shell::DragAcceptFiles, WindowsAndMessaging::*}};

pub const HEAD: f32 = 46.0;
const RAIL: f32 = 92.0;
const PAD: f32 = 18.0;
const HERO: f32 = 128.0;
const STRIP: f32 = 78.0;
const PARTS_H: f32 = 44.0;
/// The pages of OPTIMIZE: name, sign, what you find there
pub const PARTS: [(&str, char, &str); 5] = [
    ("OVERVIEW", '\u{E80F}', ""), ("CLEAN UP", '\u{E74D}', "Junk files and the cache of programs"), ("SPEED", '\u{E945}', "Switches for games, a faster Windows, no ads"),
    ("APPS", '\u{E71D}', "What starts by itself, what you can remove"), ("REPAIR", '\u{E90F}', "Deep clean, repair Windows, its own tools"),
];
const TAB: f32 = 66.0;
pub const MIN: (f32, f32) = (430.0, 450.0);
pub const SIZE: (f32, f32) = (76.0, 190.0);
pub const CARD: f32 = 58.0;
pub const WHITE: Color = Color(1.0, 1.0, 1.0, 1.0);

/// A number that glides to its goal.
#[derive(Clone, Copy)]
pub struct Glide { pub v: f32, pub to: f32 }
impl Glide {
    pub fn new(v: f32) -> Self { Glide { v, to: v } }
    pub fn step(&mut self, dt: f32, speed: f32) {
        self.v += (self.to - self.v) * (1.0 - (-dt * speed).exp());
        if (self.to - self.v).abs() < 0.004 * (1.0 + self.to.abs() * 0.05) { self.v = self.to }
    }
    pub fn still(&self) -> bool { self.v == self.to }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { None, Regain(usize), RegainNote, Clearer, Colours(usize), PaintPart(usize), Paint(usize), PaintBack, Pin, News(usize), NewsHead(usize), NewsLine, ThanksTop, Thanks(usize), Update, Tab(usize), Sect(usize), Close, Gear, Support, Ask, HelloSign, HelloNext, HelloBack, HelloAgain, HelloTip(usize), Guide(usize), GuideGo(usize), Add, Search, Back, Hero, Tile(usize), Row(usize), Part(usize), Opt(usize), Smaller, Bigger, OvTest, Tab2(usize), Go(usize), Note(usize), Choice(usize, usize), Less(usize), More(usize), Slide(usize), Colour(usize), Auto(usize), ColourReset, Ring(usize), RingMid(usize), RingUnder(usize), RingUp(usize), RingDown(usize), RingReset, Key(usize), BdLess, BdMore, Extra, Block(usize), Pick, WinBack, TrSee, TrPut, TrTongue, TrReset, Style(usize), Mix(usize, usize), MixBack, StyleName, KeyRow(usize), KeyOn(usize), KeyBack(usize), Recap, Backup(usize), BackupNote, Deck, DeckNote, Look(usize), LookStyle(usize), LookPlace(usize), LookSize(usize), LookOff(usize), LookAdd, CutPick, CutHear, CutNote, CutAll, CutOne, CutHow, Head(&'static str), Say(&'static str), Fold, Spot(usize), Card(usize), Pull(usize) }
/// The parts with a theme of their own, in Panel::tt; the panel and its settings have Panel::t
pub const CLOCK: usize = 0;
pub const NOTCH: usize = 1;
pub const MENU: usize = 2;
pub const OVERLAY: usize = 3;
pub const TR: usize = 4;
pub const TASKBAR: usize = 5;
#[derive(Clone, Copy, PartialEq)]
pub enum Page { Tab, Vault, Find }

pub struct Tab { view: &'static str, label: &'static str, glyph: char }
pub const TABS: [Tab; 3] = [
    Tab { view: "Games", label: "GAMES", glyph: '\u{E7FC}' },
    Tab { view: "Apps", label: "APPS", glyph: '\u{E71D}' },
    Tab { view: "Mods", label: "MODS", glyph: '\u{E90F}' },
];

// the pages after these
pub const DL: usize = 3;
pub const OPT: usize = 4;
pub const PC: usize = 5;
pub const CONV: usize = 6;
pub const TRANS: usize = 7;
pub const MIC: usize = 8;
pub const HEAR: usize = 9;
pub const LAST: usize = HEAR;
const MORE: [(&str, &str, char); 7] = [("dl", "DOWNLOADS", '\u{E896}'), ("opt", "OPTIMIZE", '\u{E945}'), ("pc", "MY PC", '\u{E977}'), ("conv", "CONVERT", '\u{E8AB}'), ("tr", "TRANSLATE", '\u{E8C1}'), ("mic", "MIC FILTER", '\u{E720}'), ("ear", "HEADPHONES", '\u{E7F6}')];
const KIT: (&str, char) = ("TOOLS", '\u{E821}'); // the place of the last three
/// Who has used the translator keeps its page, also switched off: it says so there, and one click brings it back
fn has(s: &Store, tab: usize) -> bool { s.on(MORE[tab - DL].0) || tab == TRANS && (!s.text("tr_known").is_empty() || crate::tongues::ever()) }
/// Not switched off
fn there(s: &Store, slim: bool, tab: usize) -> bool { if tab < DL { tab == 2 || !slim } else { has(s, tab) } }
/// CONVERT lives inside DOWNLOADS, behind a button at its top; without DOWNLOADS it has its own place at the side
fn paired(s: &Store) -> bool { s.on("dl") && s.on("conv") }
/// The same for TOOLS: the translator, the microphone and the headphones, as many as are switched on
fn kit(s: &Store) -> Vec<usize> { (TRANS..=LAST).filter(|i| has(s, *i)).collect() }
fn first(s: &Store, slim: bool) -> usize { (0..=LAST).find(|i| there(s, slim, *i)).unwrap_or(2) }
/// One icon on the panel. app = None: the VAULT tile.
struct Tile { app: Option<App>, name: String, icon: Option<Com>, v: Visual, x: Glide, y: Glide, z: Glide, sp: Spin }
/// What makes an icon lively: speed of growing, angle and its speed, pushed aside by its neighbour
#[derive(Clone, Copy)]
struct Spin { zv: f32, a: f32, av: f32, px: Glide, py: Glide }
impl Spin {
    fn new() -> Spin { Spin { zv: 0.0, a: 0.0, av: 0.0, px: Glide::new(0.0), py: Glide::new(0.0) } }
    fn still(&self) -> bool { self.zv == 0.0 && self.a == 0.0 && self.av == 0.0 && self.px.still() && self.py.still() }
}
/// A spring: pulls v to its goal, b = how soon it comes to rest. Small steps, so a slow moment never makes it fly off.
fn spring(v: &mut f32, speed: &mut f32, to: f32, k: f32, b: f32, dt: f32) {
    let n = (dt / 0.004).ceil().max(1.0);
    for _ in 0..n as usize { *speed += ((to - *v) * k - *speed * b) * dt / n; *v += *speed * dt / n }
    if (to - *v).abs() < 0.0008 && speed.abs() < 0.02 { (*v, *speed) = (to, 0.0) }
}
/// The backgrounds as a menu, the one you have with a tick
pub unsafe fn kinds_menu(l: &[(&str, &str)], now: &str, id: usize) -> HMENU {
    let mn = CreatePopupMenu();
    let on = l.iter().position(|x| x.0 == now).unwrap_or(if now == "-" { usize::MAX } else { 0 }); // "-" = none of them
    for (i, x) in l.iter().enumerate() {
        let n = x.1[..1].to_string() + &x.1[1..].to_lowercase();
        AppendMenuW(mn, MF_STRING | if i == on { MF_CHECKED } else { 0 }, id + i, crate::ar::wide(&n).as_ptr());
    }
    mn
}
const COME: f32 = 0.52; // seconds until the last icon of a page is there
struct Drag { i: usize, gx: f32, gy: f32 }
/// What you are typing: a search, or a new name for an app.
struct Typing { text: String, rename: Option<App> }

/// "CTRL + ALT + O"; None = a key that can't be used
pub fn key_name(m: u32, k: u32) -> Option<String> {
    let key = match k {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(k)?.to_string(),
        0x60..=0x69 => format!("NUM {}", k - 0x60),
        0x70..=0x87 => format!("F{}", k - 0x6F),
        _ => [(0x13, "PAUSE"), (0x20, "SPACE"), (0x21, "PAGE UP"), (0x22, "PAGE DOWN"), (0x23, "END"), (0x24, "HOME"), (0x25, "LEFT"), (0x26, "UP"), (0x27, "RIGHT"),
            (0x28, "DOWN"), (0x2D, "INSERT"), (0x2E, "DELETE"), (0x6A, "NUM *"), (0x6B, "NUM +"), (0x6D, "NUM -"), (0x6F, "NUM /"), (0x91, "SCROLL LOCK"), (0xC0, "`")]
            .iter().find(|x| x.0 == k)?.1.into(),
    };
    Some([(8, "WIN + "), (2, "CTRL + "), (1, "ALT + "), (4, "SHIFT + ")].iter().filter(|x| m & x.0 != 0).map(|x| x.1).collect::<String>() + &key)
}
/// Alone, only keys you never need for typing or moving
fn alone_ok(k: u32) -> bool { matches!(k, 0x70..=0x87 | 0x13 | 0x21..=0x24 | 0x2D | 0x2E | 0x60..=0x6F | 0x91) }

pub struct Panel {
    pub li: List, scene: Scene, pub start: Option<Start>, pub told_ups: bool, up_next: i64, up_told: u32,
    pub slim: bool, pub float: bool, other: usize, pub news_due: bool, told_lost: bool, pub hello_due: Option<usize>, pub back_said: String, // PANEL: only the pages; open as a window; the page to come back to
    pub raised: bool, above: HWND, since: Instant, follows: Instant, pub tray: Option<Tray>, pub trwin: Option<crate::trwin::TrWin>, pub places: Option<crate::trwin::Picker>, pub tr_game: Option<crate::tr::Game>, pub tr_seen: Option<crate::tr::Game>, pub tr_places: Vec<crate::tr::Place>, pub tr_kind: u8, pub tr_wait: Option<Instant>, pub tr_for: String, pub tr_no: String, // shown over your windows (the one in front then)
    pub card: Card, strip: Visual, vault: Vec<Game>, told: HashMap<String, i64>, minute: i64, // VAULT extras
    pub set: Option<SetWin>, // the settings window, while it is open
    pub catching: Option<usize>, pub key_note: &'static str, // waiting for your keys, what was wrong with them
    pub h: HWND, pub g: Gfx, pub s: Store, pub t: Theme, pub tt: [Theme; 6], edge: Option<Color>, cfg: PathBuf, _target: Com, pub widget: Option<Widget>, pub pixel: Option<crate::pixel::Pixel>, pub pxbar: Option<crate::pxbar::PxBar>, pub cut: Option<crate::click::Cut>, pub cut_note: &'static str, clock_class: Vec<u16>,
    pub pull: Option<crate::zoom::Pull>, pub over: Option<Overlay>, pub bar: Option<Bar>, pub logo: Option<crate::logo::Logo>, track: Tracker, play: crate::recap::Play, pub recap: Option<crate::recap::Win>, waves: u32, pub notch: Option<crate::notch::Notch>, pub notch_look: String, pub dress: String, pub beat: u32, keys: [bool; KEYS.len()], pub testing: bool,
    pub k: f32, pub w: f32, pub ht: f32, pub size: f32, // screen scale, window size, tile size
    pub page: Page, pub tab: usize, pub hit: Hit, down: Hit, press: (f32, f32), pub last_at: (f32, f32), drag: Option<Drag>, typing: Option<Typing>,
    tiles: Vec<Tile>, pub drawn: (f32, f32), pub hero: Option<Hero>,
    root: Visual, bg: Visual, mark: Visual, heroc: Visual, heroi: Visual, framed: String, hero_size: (f32, f32), hero_logo: Option<(Com, Rect)>,
    gridc: Visual, grid: Visual, glow: Visual, chrome: Visual,
    shine: [Visual; 3], shine_at: (usize, f32), ring: Visual, ring_at: (usize, f32), come: f32, // light over an icon, launch wave, icons of a new page
    gx: Glide, gy: Glide, pub ga: Glide, my: Glide, pub scroll: Glide, pub fade: Glide, // hover box, tab mark, scroll, page slide
    time: f64, pub last: Instant, pub seen: bool, pub tracking: bool, timer: u32,
}

impl Panel {
    pub unsafe fn new(h: HWND, s: Store, cfg: PathBuf, clock_class: Vec<u16>, testing: bool, tab: usize, size: f32, k: f32) -> Panel {
        let g = Gfx::new();
        let v = || g.visual();
        let (root, bg, scene, mark, heroc, heroi) = (v(), v(), Scene::new(&g, h), v(), v(), v());
        let (gridc, mut grid, mut glow, chrome) = (v(), v(), v(), v());
        g.fade(&mut grid);
        g.fade(&mut glow);
        for x in [&bg, &scene.root, &mark, &heroc, &gridc, &chrome] { root.add(x) }
        heroc.add(&heroi);
        gridc.add(&grid);
        grid.add(&glow);
        let li = List::new(&g, &s.dir);
        let (shine, mut ring) = ([g.visual(), g.visual(), g.visual()], g.visual());
        g.fade(&mut ring);
        shine[0].add(&shine[1]);
        shine[1].add(&shine[2]);
        grid.add(&shine[0]);
        grid.add(&ring);
        grid.add(li.visual());
        li.visual().at(-9000.0, 0.0);
        updates::tell_to(h);
        let slim = !s.on("panel");
        let tab = if !there(&s, slim, tab) { first(&s, slim) } else { tab };
        let strip = g.visual();
        root.add(&strip);
        let card = Card::new(&g);
        root.add(&card.root);
        let _target = g.attach(h, &root);
        let (z, t) = (Glide::new(0.0), s.theme());
        let mut p = Panel {
            li, scene, start: None, told_ups: false, up_next: 0, up_told: 0, slim, float: false, other: first(&s, !slim), news_due: false, told_lost: false, hello_due: None, back_said: String::new(), raised: false, above: null_mut(), since: Instant::now(), follows: Instant::now(), tray: None, notch: None, notch_look: String::new(), trwin: None, places: None, pull: None, tr_game: None, tr_seen: None, tr_places: vec![], tr_for: String::new(), tr_no: String::new(), tr_kind: 0, tr_wait: None, card, strip, vault: vec![], told: HashMap::new(), minute: 0, set: None, catching: None, key_note: "", h, g, s, t, tt: [t; 6], edge: None, cfg, _target, widget: None, pixel: None, pxbar: None, cut: None, cut_note: "", clock_class, over: None, bar: None, logo: None, track: Tracker::new(), play: Default::default(), recap: None, waves: 0, dress: String::new(), beat: 0, keys: [false; KEYS.len()], testing, k, w: 0.0, ht: 0.0, size, page: Page::Tab, tab, hit: Hit::None, down: Hit::None, press: (0.0, 0.0), last_at: (0.0, 0.0), drag: None, typing: None,
            tiles: vec![], drawn: (0.0, 0.0), hero: None, root, bg, mark, heroc, heroi, framed: String::new(), hero_size: (0.0, 0.0), hero_logo: None, gridc, grid, glow, chrome, shine, shine_at: (0, 1.0), ring, ring_at: (0, 1.0), come: COME,
            gx: z, gy: z, ga: z, my: z, scroll: z, fade: Glide::new(1.0),
            time: 0.0, last: Instant::now(), seen: true, tracking: false, timer: 0,
        };
        (p.t, p.tt) = p.themes();
        crate::ar::set(&p.s);
        crate::tint::set(&p.s, p.t, p.tt[CLOCK], p.tt[TASKBAR]);
        p.fixed();
        p.measure();
        p.open(Page::Tab, tab);
        p.my.v = p.my.to;
        p.place();
        DragAcceptFiles(h, p.s.on("drop") as i32);
        p.clock();
        p.overlay();
        p.recolour();
        p.taskbar();
        p.lake();
        p.start_menu();
        p.tray_icon();
        p.edges();
        extras::boost(&p.s.dir, false); // left over from a hard stop
        SetTimer(h, 2, 500, None);
        crate::leftover::ON.store(p.s.on("endstuck"), std::sync::atomic::Ordering::Relaxed);
        crate::leftover::start(p.s.dir.clone());
        p
    }

    /// The clock window: there or not, as the settings say; with the parts that are on.
    /// Another background for one place: scene = the panel, w_scene = the clock, st_look = the start menu
    pub unsafe fn look_pick(&mut self, key: &str, kind: &str, owner: HWND) {
        if kind == "mine" {
            let Some(f) = shell::pick_picture(owner) else { return };
            let Some(n) = crate::scene::keep(&self.s.dir, key, &f) else { if let Some(t) = &mut self.tray { t.say("Windows can't open this picture", "Use a GIF, PNG, JPG, BMP or WEBP file") } return };
            self.s.put(&format!("{key}_file"), n);
        }
        // names stay readable on a bright picture: it starts a little darker, the slider says how much
        let light = match key { "scene" => "scene_light", "st_look" => "st_light", _ => "w_light" };
        let (was, l) = (self.s.text(key) == "mine", self.s.num(light, if light == "w_light" { 60.0 } else { 100.0 }));
        if kind == "mine" && !was && l > 65.0 { self.s.put(&format!("{light}_was"), l.to_string()); self.s.put(light, "65".into()) }
        else if kind != "mine" && was && l == 65.0 { if let Ok(v) = self.s.text(&format!("{light}_was")).parse::<f32>() { self.s.put(light, v.to_string()) } }
        self.s.put(key, kind.into());
        if key == "scene" && crate::skin::look(&self.s).is_some() { self.s.put("skin_sc", "1".into()) } // you picked one: it comes inside the frame of the theme
        self.play(Ev::Tab);
        self.clock();
        self.start_ready();
        self.layout();
        self.set_layout();
        self.tick();
    }
    pub unsafe fn clock(&mut self) {
        use crate::pixel::Pixel;
        let base = Pixel::on(&self.s).then(|| Pixel::base(&self.s));
        let px = Pixel::shown(&self.s, crate::pixel::Kind::Time).is_some(); // it has a clock of its own
        if self.pixel.as_ref().is_some_and(|x| Some(x.base) != base) { if let Some(x) = self.pixel.take() { x.close() } }
        if let (Some(l), None) = (base, &self.pixel) { self.pixel = Some(Pixel::new(l)) }
        if px || !self.s.on("widget") { if let Some(w) = self.widget.take() { crate::loads::WANT.store(false, std::sync::atomic::Ordering::Relaxed); DestroyWindow(w.h); crate::readings::WANT.store(false, std::sync::atomic::Ordering::Relaxed) } }
        else if let Some(w) = &mut self.widget { w.fit(&self.g, &self.s, self.tt[CLOCK]) }
        else { self.widget = Some(Widget::new(&self.g, &self.s, self.tt[CLOCK], &self.clock_class)) }
        let mine = self.h; // the panel keeps its place also while it is hidden, or not there yet because we just started
        let stays = self.resident() && !self.float;
        let taken: Vec<RECT> = [Some(self.h), self.widget.as_ref().map(|w| w.h)].into_iter().flatten().filter(|h| IsWindowVisible(*h) != 0 || *h == mine && stays).map(|h| { let mut r: RECT = zeroed(); GetWindowRect(h, &mut r); r }).collect();
        if let Some(x) = &mut self.pixel { x.fit(&self.g, &mut self.s, self.tt[CLOCK], &self.clock_class, &taken) } // last: the clock that goes stops the readings
    }
    /// Right click on a box of the pixel look
    pub unsafe fn box_menu(&mut self, h: HWND, kind: crate::pixel::Kind, task: Option<usize>) -> LRESULT {
        use crate::pixel::{self, Kind};
        let m = CreatePopupMenu();
        let item = |i: usize, t: &str| { AppendMenuW(m, MF_STRING, i, crate::ar::wide(t).as_ptr()); };
        if task.is_some() { item(4, if kind == Kind::Todo { "Delete this task" } else { "Delete this one" }) }
        if let (Kind::Again, Some(a)) = (kind, task.and_then(|i| pixel::agains(&self.s).into_iter().nth(i))) {
            for d in [1, 2, 3, 7, 14, 30, 90] { let t = if d == 1 { "Every day".into() } else if d == 7 { "Every week".into() } else { format!("Every {d} days") }; AppendMenuW(m, if a.every == d { MF_STRING | MF_CHECKED } else { MF_STRING }, 100 + d as usize, crate::ar::wide(&t).as_ptr()); }
        }
        if kind == Kind::Todo { item(5, "Delete what is done") }
        if kind == Kind::Sky || kind == Kind::Time && self.s.on("px_wx") { let c = pixel::whose(&self.s); item(6, &if c.is_empty() { "Set the city".into() } else { format!("City: {}", c.replace('&', "&&")) }) }
        if kind == Kind::Fire {
            let now = self.s.num("notch_fmin", 25.0) as usize;
            for d in [15, 25, 45, 60, 90] { AppendMenuW(m, if d == now { MF_STRING | MF_CHECKED } else { MF_STRING }, 200 + d, crate::ar::wide(&format!("{d} minutes")).as_ptr()); }
            if crate::pocket::timer().begun() { item(7, "Put it out") }
        }
        if kind == Kind::Dial { item(8, "Your own picture...") }
        let from = CreatePopupMenu(); // out of which theme
        let (i, now) = (crate::mix::piece(kind), crate::mix::now(&self.s, crate::mix::piece(kind)));
        for t in crate::mix::offers(&self.s, i) { AppendMenuW(from, if now == Some(t) { MF_STRING | MF_CHECKED } else { MF_STRING }, 300 + t, crate::ar::wide(crate::themes::name(t)).as_ptr()); }
        if kind != Kind::Fire { AppendMenuW(m, MF_POPUP, from as usize, crate::ar::wide("Take it from").as_ptr()); }
        item(1, "Settings");
        item(2, if kind == Kind::Time { if self.suit() > 0 && crate::mix::chosen(&self.s, "time").is_some() { "The clock of my theme" } else { "Usual clock" } } else { "Hide this box" });
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(h);
        let c = if self.testing { std::fs::read_to_string(self.s.dir.join("menu.txt")).ok().and_then(|x| x.trim().parse().ok()).unwrap_or(0) } else { TrackPopupMenu(m, TPM_RETURNCMD, pt.x, pt.y, 0, h, null()) };
        DestroyMenu(m);
        self.box_do(h, kind, task, c);
        0
    }
    /// Another theme for one part of the desktop
    pub unsafe fn mixed(&mut self, i: usize, suit: usize) {
        self.play(Ev::Tab);
        crate::mix::take(&mut self.s, i, suit);
        self.remix();
    }
    /// All of it as the settings say now
    pub unsafe fn remix(&mut self) {
        self.lake();
        self.recolour();
        self.dressed();
        self.clock();
        self.taskbar();
        self.keep_keys();
        self.set_layout();
        self.tick();
    }
    /// The panel in another skin, or in other colours: all of it is drawn again
    /// Another language: everything is written anew
    pub unsafe fn language(&mut self) {
        if !crate::ar::set(&self.s) { return self.set_redraw(); }
        self.start_anew();
        self.dressed();
        self.clock();
        self.taskbar();
        self.notch_colours();
        self.lake();
        self.set_layout();
        self.set_redraw()
    }
    unsafe fn dressed(&mut self) {
        (self.drawn, self.hero_size, self.li.glow) = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0));
        if let Some(x) = &mut self.set { x.arts.clear() }
        self.fixed();
        self.layout();
    }
    /// Your picture for the big circle: a copy of it is kept
    pub unsafe fn dial_picture(&mut self, owner: HWND) {
        let Some(f) = crate::shell::pick_image(owner, "Your picture for the big circle") else { return };
        let to = self.s.dir.join(format!("circle-{}.{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), f.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase()));
        if std::fs::copy(&f, &to).is_err() { return; }
        let old = self.s.text("dial_pic").to_string();
        if old.contains("circle-") && std::path::Path::new(&old).parent() == Some(&self.s.dir) { let _ = std::fs::remove_file(&old); }
        self.s.put("dial_pic", to.to_string_lossy().into());
        for k in ["dial_in", "dial_art"] { self.s.put(k, "pic".into()) }
        self.clock();
        self.set_redraw();
    }
    unsafe fn box_do(&mut self, h: HWND, kind: crate::pixel::Kind, task: Option<usize>, c: i32) {
        use crate::pixel::{self, Kind};
        match c {
            1 => self.settings(21),
            300..=306 => return self.mixed(crate::mix::piece(kind), c as usize - 300),
            8 => return self.dial_picture(h),
            2 => { if kind == Kind::Time && crate::mix::chosen(&self.s, "time").is_some() { crate::mix::choose(&mut self.s, "time", None) } else { let look = self.pixel.as_ref().map_or(0, |x| x.base); self.s.flip(kind.key(look)) } self.clock(); self.keep_keys(); self.set_redraw() }
            4 if kind == Kind::Again => { let mut l = pixel::agains(&self.s); if let Some(i) = task.filter(|i| *i < l.len()) { l.remove(i); } pixel::keep_agains(&self.s, &l) }
            7 => { crate::pocket::TIMER.lock().unwrap().back(); crate::pocket::plain(); }
            201..=290 => { // it begins anew with them, if it burns already
                self.s.put("notch_fmin", (c - 200).to_string());
                if crate::pocket::timer().begun() { crate::pocket::plain(); crate::pocket::round_go(1, (c - 200) as f64) }
            }
            101..=190 => { let mut l = pixel::agains(&self.s); if let Some(x) = task.and_then(|i| l.get_mut(i)) { x.every = c as i64 - 100 } pixel::keep_agains(&self.s, &l) }
            4 | 5 => {
                let mut n = 0;
                let mut l = pixel::tasks(&self.s);
                l.retain(|x| { n += 1; if c == 4 { task != Some(n - 1) } else { !x.0 } });
                pixel::keep(&self.s, &l);
            }
            6 => if let Some(b) = self.pixel.as_mut().and_then(|x| x.of(h)) { b.write(false) },
            _ => {}
        }
        if let Some(b) = self.pixel.as_mut().and_then(|x| x.of(h)) { b.step(&self.g, &self.s, self.tt[CLOCK]) }
    }
    /// The key of TO DO: its box comes over everything and waits for your words; again = away
    unsafe fn new_task(&mut self, kind: crate::pixel::Kind) {
        let t = self.tt[CLOCK];
        let Some(b) = self.pixel.as_mut().and_then(|x| x.l.iter_mut().find(|b| b.kind == kind)) else { return };
        if b.typing.is_some() { b.done(&mut self.s, true) } else { b.write(true) }
        b.step(&self.g, &self.s, t);
    }
    unsafe fn clock_there(&self) -> bool { self.widget.as_ref().map(|w| w.h).into_iter().chain(self.pixel.iter().flat_map(|x| x.l.iter().map(|b| b.h))).any(|h| IsWindowVisible(h) != 0) }

    /// The overlay: there or not, as the settings say.
    pub unsafe fn overlay(&mut self) {
        match (self.s.on("ov"), &mut self.over) {
            (true, None) => self.over = Some(Overlay::new(&self.g, self.testing)),
            (false, Some(o)) => { o.close(); self.over = None }
            _ => {}
        }
    }
    fn wants(&self, i: usize) -> bool { self.s.on(KEYS[i].0) && match i { 35 => crate::pixel::Pixel::shown(&self.s, crate::pixel::Kind::Todo).is_some(), 37 => self.s.on("bar"), 36 => crate::pixel::Pixel::shown(&self.s, crate::pixel::Kind::Again).is_some(), 0 | 13 => self.s.on("ov"), 5 => self.s.on("ov") && (matches!(self.s.text("ov_style"), "" | "rings") || self.s.on("ov_each") && self.s.looks().iter().any(|l| l.style == "rings")), 10 | 11 => self.s.on("ov"), 2 => self.s.on("panel") || self.s.on("pages"), 4 => self.s.on("panel"), 6..=8 | 14 => self.s.on("tr"), 25 => self.s.on("mic"), 26 => self.s.on("mic") && self.s.on("mic_pres"), 27 => self.s.on("mic") && crate::mic::busy(), 33 => self.s.on("mic") && self.s.on("mic_voices"), 28 => self.s.on("ear"), 29 => self.s.on("notch") && self.s.on("notch_power"), 30 | 31 => self.s.on("notch") && crate::media::on(&self.s) && self.s.on("notch_songvol"), 15 | 34 => self.s.on("notch"), 16 => self.s.on("notch") && self.s.on("notch_shelf"), 17 => self.s.on("notch") && self.s.on("notch_copy"), 18 => self.s.on("notch") && self.s.on("notch_sound"), 19 => self.s.on("notch") && self.s.on("notch_timer"), 20 => self.s.on("notch") && self.s.on("notch_mic"), 21 => self.s.on("notch") && self.s.on("notch_out"), 22 => self.s.on("notch") && crate::media::on(&self.s) && self.s.on(extra::PAGE.0), 23 | 24 => self.s.on("notch") && crate::media::on(&self.s) && self.s.on("notch_modes"), _ => true } }
    /// The games panel: there or not, as the settings say
    pub unsafe fn panel_on(&mut self) {
        if self.float && (!self.s.on("pages") || (self.s.on("pages_pin") && !self.s.on("panel"))) { self.pages_close() }
        self.slimmer(self.float || !self.s.on("panel"));
        if !there(&self.s, self.slim, self.tab) { self.open(Page::Tab, first(&self.s, self.slim)) }
        if self.float { return; }
        if self.resident() { ShowWindow(self.h, SW_SHOWNA); } else { self.show(false) }
    }

    // ---------------------------------------------------------------- PANEL: the pages without your games
    /// Has its place on the desktop
    pub fn resident(&self) -> bool { self.s.on("panel") || (self.s.on("pages") && self.s.on("pages_pin")) }
    pub fn typing(&self) -> bool { self.typing.is_some() }
    /// With your games or only the pages: each comes back where you left it
    unsafe fn slimmer(&mut self, on: bool) {
        if self.slim == on { return; }
        self.typing = None;
        let to = std::mem::replace(&mut self.other, self.tab);
        self.slim = on;
        self.open(Page::Tab, if there(&self.s, on, to) { to } else { first(&self.s, on) });
    }
    /// Opens like any window: it goes when you close it. Pinned, it comes from the desktop to the front.
    pub unsafe fn pages_open(&mut self) {
        if !self.s.on("pages") { return; }
        if !self.s.on("panel") && self.resident() { return self.show(true); }
        self.lower();
        self.float = true;
        self.slimmer(true);
        SetWindowLongPtrW(self.h, GWLP_HWNDPARENT, 0);
        SetWindowLongPtrW(self.h, GWL_EXSTYLE, GetWindowLongPtrW(self.h, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE as isize));
        SetWindowPos(self.h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        self.keep_on_screen();
        SetForegroundWindow(self.h);
        SetFocus(self.h);
        self.layout();
        self.seen = true;
        self.tick();
    }
    pub unsafe fn pages_close(&mut self) {
        if !self.float { return; }
        self.float = false;
        self.typing = None;
        SetWindowLongPtrW(self.h, GWL_EXSTYLE, GetWindowLongPtrW(self.h, GWL_EXSTYLE) | WS_EX_NOACTIVATE as isize);
        let stay = self.resident() && !extras::plain(&self.s);
        if !stay { crate::guest::hide(self.h) }
        crate::own(self.h);
        if stay { SetWindowPos(self.h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        self.slimmer(!self.s.on("panel"));
        self.layout();
        self.tick();
    }
    /// The panel comes to the front, with this page when it is switched on
    pub unsafe fn go_page(&mut self, tab: Option<usize>) {
        if self.resident() { self.show(true) } else if !self.float { self.pages_open() }
        if let Some(t) = tab.filter(|t| there(&self.s, self.slim, *t)) { self.play(Ev::Tab); self.typing = None; self.li.part = 0; self.open(Page::Tab, t) }
    }
    unsafe fn pin(&mut self) {
        self.s.flip("pages_pin");
        self.play(if self.s.on("pages_pin") { Ev::On } else { Ev::Off });
        if self.s.on("pages_pin") { self.pages_close() } else { self.lower(); self.pages_open() }
        self.set_redraw();
    }
    /// The signs at the top right of PANEL, from right to left
    fn signs(&self) -> Vec<(Hit, char, Rect)> {
        let mut l = vec![];
        if self.float { l.push((Hit::Close, '\u{E8BB}')) }
        if !self.s.on("panel") { l.push((Hit::Pin, if self.s.on("pages_pin") { '\u{E77A}' } else { '\u{E718}' })) }
        if self.tab < DL { l.push((Hit::Add, '\u{E710}')) }
        l.into_iter().enumerate().map(|(n, x)| (x.0, x.1, rect(self.w - RAIL - 42.0 - 36.0 * n as f32, 9.0, 34.0, 30.0))).collect()
    }
    /// Where the update button is; None = no room or none there
    fn up_box(&self) -> Option<Rect> {
        self.up_text().filter(|_| self.typing.is_none())?;
        let r = if self.slim { self.w - RAIL - 14.0 - 36.0 * self.signs().len() as f32 - 126.0 } else { self.w - RAIL - 204.0 };
        (r > 130.0).then_some(rect(r, 10.0, 118.0, 27.0))
    }
    /// Why these keys do nothing right now; the second: something is wrong
    pub fn key_state(&self, i: usize) -> Option<(String, bool)> {
        if !self.s.on(KEYS[i].0) { return Some(("Off".into(), false)); }
        if !self.wants(i) { return Some((if i == 5 && self.s.on("ov") { "Only with the style NEON RINGS" } else { "Its part of Duskayde is off" }.into(), false)); }
        if self.keys[i] { return None; }
        let same = (0..KEYS.len()).find(|j| *j != i && self.keys[*j] && self.s.hotkey(*j) == self.s.hotkey(i));
        Some((same.map_or("Another program uses these keys, pick others".into(), |j| format!("The same keys as {}", KEY_NAMES[j])), true))
    }
    unsafe fn take_key(&mut self, i: usize) -> bool {
        let (m, k) = self.s.hotkey(i);
        self.keys[i] = RegisterHotKey(self.h, i as i32 + 1, m | MOD_NOREPEAT, k) != 0;
        self.keys[i]
    }
    pub unsafe fn drop_key(&mut self, i: usize) { if self.keys[i] { UnregisterHotKey(self.h, i as i32 + 1); self.keys[i] = false } }
    /// The next keys you press become these keys. Esc = leave them as they were.
    pub unsafe fn catch(&mut self, k: u32) {
        let Some(i) = self.catching else { return };
        if matches!(k, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) { return; } // Ctrl, Alt, Shift, Windows: wait for the rest
        let held = |v: i32, m: u32| if GetKeyState(v) < 0 { m } else { 0 };
        let m = held(0x12, 1) | held(0x11, 2) | held(0x10, 4) | held(0x5B, 8) | held(0x5C, 8);
        self.key_note = "";
        if k != 27 {
            if key_name(m, k).is_none() || (m & 11 == 0 && !alone_ok(k)) { self.key_note = "Add Ctrl or Alt to that key"; return self.set_redraw(); }
            if (0..KEYS.len()).any(|j| j != i && self.s.hotkey(j) == (m, k)) { self.key_note = "You use those for something else"; return self.set_redraw(); }
            let old = self.s.text(KEYS[i].1).to_string();
            self.s.put(KEYS[i].1, format!("{m} {k}"));
            if !self.take_key(i) {
                self.key_note = "Another program uses those keys, try others";
                self.s.put(KEYS[i].1, old);
                return self.set_redraw();
            }
        }
        self.catching = None;
        self.keep_keys();
        self.set_redraw();
    }
    pub unsafe fn keep_keys(&mut self) {
        for i in 0..KEYS.len() {
            if !self.wants(i) { self.drop_key(i) } else if !self.keys[i] && self.catching != Some(i) { self.take_key(i); }
        }
    }
    pub unsafe fn mic_keys(&mut self) { if self.wants(27) != self.keys[27] { self.keep_keys() } }
    pub unsafe fn hot(&mut self, id: usize) {
        match id {
            1 => self.block_here(),
            2 => {
                if self.float { self.pages_close() }
                let hide = if self.resident() { self.in_view() } else { self.clock_there() };
                self.show(!hide);
                self.show_clock(!hide)
            }
            3 if !self.resident() => if self.float && self.in_view() { self.pages_close() } else { self.pages_open() },
            3 => { if self.float { self.pages_close() } let hide = self.in_view(); self.show(!hide) }
            4 => { let on = self.clock_there(); self.show_clock(!on) }
            5 => { extras::desk(&self.s); if extras::plain(&self.s) { self.show(false) } else { self.lower(); ShowWindow(self.h, SW_SHOWNA); } }
            6 => { // the rings side by side, or one above the other
                let to = if self.s.text("ov_dir") == "col" { "row" } else { "col" };
                self.s.put("ov_dir", to.into());
                self.watch(); self.layout(); self.set_redraw()
            }
            7..=9 => self.tr_key(id - 7),
            10 => self.recap_show(false),
            11 | 12 => self.next_look(id == 11),
            13 => self.save_now(),
            14 => self.block_here(),
            15 => self.tr_key(0),
            16 => self.notch_key(None),
            17 => self.notch_key(Some(3)),
            18 => self.notch_key(Some(5)),
            19 => self.notch_key(Some(4)),
            20 => self.notch_key(Some(6)),
            26 => self.mic_key(),
            27 => self.mic_next(),
            28 => self.mic_cancel(),
            34 => self.mic_voice_next(),
            29 => self.hear_key(),
            30 => self.notch_key(Some(9)),
            33 => self.notch_key(Some(10)),
            40 => if crate::call::there() { self.notch_key(Some(11)) },
            41 => if crate::call::there() { self.notch_strip() },
            42 => self.notch_stays(),
            35 => self.notch_volume(),
            36 => self.new_task(crate::pixel::Kind::Todo),
            37 => self.new_task(crate::pixel::Kind::Again),
            39 => { self.s.flip("mix"); self.play(Ev::Tab); self.remix(); self.set_redraw() }
            38 => { self.s.flip("bar_clear"); self.play(Ev::Tab); self.taskbar(); self.set_redraw(); self.clear_help() }
            31 | 32 => self.notch_song(if id == 31 { 1.0 } else { -1.0 }),
            21 => self.notch_mic(true),
            22 => self.notch_out(true),
            23 => self.notch_key(Some(8)),
            24 => self.notch_mode(crate::media::Do::Again),
            25 => self.notch_mode(crate::media::Do::Mixed),
            _ => {}
        }
    }
    /// A blocked game is on the screen: there the preview stays away too, or it looks as if blocking did nothing
    unsafe fn blocked_there(&self, f: Option<&game::Front>) -> bool {
        let off = |e: &str| !crate::store::BLOCK.split('|').any(|b| b == e) && self.s.blocked().any(|b| b == e);
        if f.is_some_and(|f| f.full && off(&f.exe)) { return true; }
        self.playing().is_some_and(|p| off(&game::exe_of(p.0)) && game::on_screen(p.0))
            || game::seen(0, &crate::store::BLOCK.split('|').collect::<Vec<_>>()).is_some_and(|g| off(&g.exe))
            || game::all_full().iter().any(|g| self.s.text("ov_keyed").split('|').any(|k| k == g.exe) && off(&g.exe))
    }
    /// No overlay in the game you play, or again
    unsafe fn block_here(&mut self) {
        let f = game::front().or_else(|| crate::start::came_from());
        let first = self.playing().map_or(0, |p| p.0);
        let Some(o) = &mut self.over else { return };
        let never = |e: &str| e.is_empty() || crate::store::BLOCK.split('|').any(|b| b == e);
        // the game in front; else the one that has the overlay; else the one you see while a chat has the keyboard; else one you blocked by hand
        let by_hand = |e: &str| self.s.no_games().any(|b| b == e);
        let here = f.as_ref().filter(|f| !never(&f.exe) && (f.full || f.exe == o.on || o.known.game(&self.s, f))).map(|f| f.exe.clone());
        let exe = here.clone().filter(|e| !by_hand(e)).or_else(|| Some(o.on.clone()).filter(|e| !never(e)))
            .or_else(|| { let no: Vec<&str> = crate::store::BLOCK.split('|').chain(self.s.no_games()).collect(); game::seen(first, &no).map(|f| f.exe) }).or_else(|| Some(game::exe_of(first)).filter(|e| first != 0 && !never(e)))
            .or_else(|| game::all_full().into_iter().find(|f| !never(&f.exe) && !by_hand(&f.exe) && (o.known.game(&self.s, f) || self.s.text("ov_keyed").split('|').any(|k| k == f.exe))).map(|f| f.exe)).or(here); // the game that runs, whatever lies over it
        crate::start::wrote(&self.s.dir, &format!("block key: in front {:?}, for {exe:?}", f.as_ref().map(|f| &f.exe)));
        let Some(exe) = exe else { return };
        let off = self.s.block_key(&exe);
        if let Some(o) = &mut self.over { if off { o.test = false } else { o.say("OVERLAY IS BACK IN THIS GAME".into()) } } // TEST shows it over everything, so it ends here
        self.play(if off { Ev::Off } else { Ev::On });
        self.over_step(f.as_ref());
        self.layout();
        self.set_layout()
    }
    /// Another style or corner, for the game you play
    unsafe fn next_look(&mut self, style: bool) {
        let Some(exe) = self.over.as_ref().map(|o| o.on.clone()) else { return };
        let name = self.exe_name(&exe);
        let i = self.s.turn(if style { "ov_style" } else { "ov_place" }, &exe, &name);
        let what = if style { STYLES[i].name } else { crate::overlay::PLACES[i] };
        if let Some(o) = &mut self.over { o.say(if exe.is_empty() || !self.s.on("ov_each") { what.into() } else { format!("{what}  \u{b7}  KEPT FOR THIS GAME") }) }
        self.keep_keys();
        let f = game::front();
        self.over_step(f.as_ref());
        self.set_layout()
    }
    pub fn playing(&self) -> Option<(u32, &str)> { self.track.playing() }
    /// The last summary; the same keys again put it away
    pub unsafe fn recap_show(&mut self, new: bool) {
        if !new { if let Some(w) = self.recap.as_mut().filter(|w| w.shown) { return w.hide(); } }
        let Some(r) = crate::recap::Recap::last(&self.s) else { if let Some(t) = &mut self.tray { t.say("No summary yet", "It comes when you close a game you played for 3 minutes or more") } return };
        let at = game::front().filter(|f| f.full).map(|f| f.screen);
        if new && at.is_some() { return; } // you are in the next game already: the keys show it
        if self.recap.is_none() { self.recap = Some(crate::recap::Win::new(&self.g, self.testing)) }
        let (g, s, t) = (&self.g, &self.s, self.t);
        if let Some(w) = &mut self.recap { w.show(g, s, t, &r, at, if new { 20 } else { 15 }) }
    }
    pub unsafe fn save_now(&mut self) { self.save(); self.s.save(); crate::keep::save_now(self.s.dir.clone(), self.cfg.clone()) }
    pub unsafe fn bring_back(&mut self, zip: PathBuf) { crate::keep::bring(self.s.dir.clone(), self.cfg.clone(), zip) }
    pub unsafe fn keep_news(&mut self) {
        let (busy, said) = crate::keep::SAID.lock().unwrap().clone();
        if self.set.as_ref().is_some_and(|x| x.backup_open()) { self.set_redraw() } // it is written there
        else if let (false, Some(t)) = (busy, &mut self.tray) { t.say("Backup of Duskayde", &said) }
    }
    /// All of the panel is on the screen right now
    pub unsafe fn in_view(&self) -> bool { IsWindowVisible(self.h) != 0 && (self.raised || seen_points(self.h) == 9) }
    /// Over your windows until you go to another one; or away.
    unsafe fn show(&mut self, on: bool) {
        if !on { self.lower(); crate::guest::hide(self.h); return; }
        if !self.resident() { return; }
        if self.float { self.pages_close() }
        (self.raised, self.above, self.since) = (true, GetForegroundWindow(), Instant::now());
        SetWindowLongPtrW(self.h, GWLP_HWNDPARENT, 0); // what belongs to the desktop cannot go over windows
        SetWindowPos(self.h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        self.seen = true;
        self.tick();
    }
    unsafe fn lower(&mut self) {
        if !self.raised { return; }
        SetWindowPos(self.h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        self.raised = false;
        crate::own(self.h);
        SetWindowPos(self.h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    unsafe fn show_clock(&self, on: bool) { if let Some(w) = &self.widget { if on { ShowWindow(w.h, SW_SHOWNA); } else { crate::guest::hide(w.h) } } if let Some(x) = &self.pixel { x.show(on) } }

    // ---------------------------------------------------------------- icon by the clock
    pub unsafe fn tray_icon(&mut self) {
        if !self.s.on("tray") { self.tray = None }
        else if let Some(t) = &mut self.tray { t.keep() }
        else { self.tray = Some(Tray::new(self.h, &self.t)) }
    }
    pub unsafe fn tray_menu(&mut self) {
        let mn = CreatePopupMenu();
        let item = |id: usize, t: &str, on: bool| { AppendMenuW(mn, MF_STRING | if on { MF_CHECKED } else { 0 }, id, crate::ar::wide(t).as_ptr()); };
        let last = self.over.as_ref().map_or(String::new(), |o| o.last.clone());
        item(1, "Performance overlay", self.s.on("ov"));
        item(2, "Test it now", self.over.as_ref().is_some_and(|o| o.test));
        if !last.is_empty() { item(3, &format!("No overlay in {last}"), self.s.blocked().any(|b| b == last)) }
        AppendMenuW(mn, MF_SEPARATOR, 0, null());
        if let Some(t) = self.up_text() { item(9, &format!("Duskayde: {}", t.to_lowercase()), false) }
        item(8, "Overlay settings", false);
        item(4, "Settings, parts on / off", false);
        if self.s.on("panel") { item(5, "Show the games panel", false) }
        else if self.s.on("pages") { item(10, "Open PANEL: mods, downloads, optimize", false) }
        item(11, "What's new", false);
        AppendMenuW(mn, MF_SEPARATOR, 0, null());
        item(7, "Close Duskayde", false);
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(self.h); // so a click elsewhere closes the menu
        let c = TrackPopupMenu(mn, TPM_RETURNCMD | TPM_BOTTOMALIGN, pt.x, pt.y, 0, self.h, null());
        DestroyMenu(mn);
        match c {
            1 => { self.s.flip("ov"); self.overlay(); self.keep_keys(); self.layout() }
            2 => { if let Some(o) = &mut self.over { o.test = !o.test } self.watch(); self.layout() }
            3 => { self.s.block(&last); self.layout() }
            4 => self.settings(0),
            9 => self.up_click(),
            8 => self.settings(1),
            5 => self.show(true),
            10 => self.pages_open(),
            11 => self.settings(13),
            7 => { DestroyWindow(self.h); }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- Duskayde itself
    /// What the update button says; None = there is none to show
    pub fn up_text(&self) -> Option<String> {
        use crate::selfup::*;
        match now() { State::Ready(v, _) => Some(format!("UPDATE TO {}", name(v))), State::Loading(_, p) => Some(format!("UPDATING {p}%")), _ => None }
    }
    pub unsafe fn up_click(&mut self) {
        use crate::selfup::*;
        match now() { State::Ready(..) => install(self.h as usize, &self.s.dir), State::Looking | State::Loading(..) => {} _ => look(self.h as usize, &self.s.dir, true) }
        self.play(Ev::Tab);
    }
    pub unsafe fn up_news(&mut self) {
        if let crate::selfup::State::Ready(v, n) = crate::selfup::now() { if self.up_told != v { self.up_told = v; if let Some(t) = &mut self.tray { t.say(&format!("Duskayde {} is here", crate::selfup::name(v)), if n.is_empty() { "Press UPDATE at the top of the panel" } else { &n }) } } }
        if let (crate::selfup::State::Failed(e), Some(t)) = (crate::selfup::now(), &mut self.tray) { t.say("Duskayde was not updated", &e) }
        self.layout();
        self.set_redraw();
    }

    // ---------------------------------------------------------------- window edges, the VAULT
    pub fn edge_colour(&self) -> Color { u32::from_str_radix(self.s.text("bd_colour"), 16).map_or_else(|_| self.lights().filter(|_| self.s.on("au_bd")).or_else(|| crate::paint::own(&self.s, "pc_bd")).map_or(self.s.theme().red, |t| t.red), hex) }
    /// Window edges in your colour, as the settings say. Tests leave Windows' colours alone.
    pub unsafe fn edges(&self) { if !self.testing { extras::borders(&self.s.dir, self.s.on("borders"), self.edge_colour(), self.s.num("bd_part", 100.0) / 100.0) } }
    /// Once a minute: which VAULT games run
    unsafe fn vault_minute(&mut self, game: bool) {
        if !extra::strip(&self.s) { return; }
        if self.vault.is_empty() || self.minute % 5 == 0 { self.vault = game::catalog(&self.s).into_iter().filter(|g| g.key.starts_with("Vault/")).collect() }
        extra::count(&self.s, &self.vault, &game::running().into_iter().map(|p| p.1).collect());
        if let (false, Some(t)) = (game, &mut self.tray) { if let Some((a, b)) = extra::tell(&self.s, &mut self.told) { t.say(&a, &b) } }
        self.draw_strip();
        self.g.commit();
    }
    fn show_strip(&self) -> bool { self.page == Page::Vault && extra::strip(&self.s) }
    unsafe fn draw_strip(&self) {
        if !self.show_strip() { self.strip.at(-9000.0, 0.0); return; }
        let (w, k) = (self.w - PAD - RAIL - 6.0, self.k);
        self.strip.at(PAD * k, (self.area().t - STRIP - 12.0) * k);
        let _w = crate::skin::wear(&self.g, &self.s);
        self.g.paint(&self.strip, w, STRIP, k, |p| extra::draw(&self.s, p, w, STRIP, &self.t));
    }
    /// The pixel background behind the icons
    pub fn lake(&self) {
        let s = &self.s;
        if crate::mix::has(s, "sg_wall") && s.text("sg_ring") == "games" || s.text("dial_ring") == "games" && crate::pixel::Pixel::shown(s, crate::pixel::Kind::Dial) == Some(crate::pixel::PANE) { // the games you play most, around the glass; those of the VAULT stay a secret
            let s = s.clone();
            std::thread::spawn(move || {
                let l = crate::hours::most(&s, 40, s.text("sg_games") != "now").into_iter().map(|x| x.2).filter(|f| f.is_file()).take(12).map(|f| f.to_string_lossy().into_owned()).collect();
                crate::stage::give_icons(l)
            });
        }
        let mood = crate::afterglow::mood(s.text("ag_sky"));
        crate::tint::MOOD.store(mood, std::sync::atomic::Ordering::Relaxed);
        crate::dusk::set(s, self.h as isize);
        crate::pxwall::LAMPS.store(s.on("px_st"), std::sync::atomic::Ordering::Relaxed);
        crate::pxwall::set(crate::mix::has(s, "px_wall"), s.on("px_wall_all"), self.testing);
        crate::stage::tasks(crate::pixel::tasks(s));
        let (kind, at) = [("em", "em_wall"), ("in", "in_wall"), ("sg", "sg_wall"), ("rt", "rt_wall"), ("gx", "gx_wall"), ("ag", "ag_wall")].iter().position(|x| crate::mix::has(s, x.1)).map_or((0, ""), |i| (i as u8 + 1, ["em", "in", "sg", "rt", "gx", "ag"][i]));
        let on = |l: [&str; 6]| l.map(|k| !k.is_empty() && s.on(k));
        crate::stage::set((kind > 0).then(|| crate::stage::Look {
            ink: crate::tint::mark(kind as usize + 1, crate::tint::WALL), kind, all: s.on("px_wall_all"), moves: s.on("em_move"),
            ring: match s.text(&format!("{at}_ring")) { "" => (kind < 5) as u8, "clock" => 1, "pic" => 2, "games" => 3, "signs" => 4, _ => 0 }, pic: s.text(&format!("{at}_pic")).into(),
            on: on(match kind { 2 => ["in_bird", "in_lan", "in_boat", "in_fog", "in_pet", ""], 3 => ["sg_gem", "sg_bits", "sg_beam", "", "", "sg_st"], 4 => ["rt_eq", "rt_ro", "rt_job", "", "", "rt_st"], 5 => ["gx_st", "gx_met", "gx_ro", "gx_cl", "", ""], 6 => ["ag_st", "ag_ro", "ag_eq", "", "", ""], _ => ["em_fire", "em_torch", "em_sparks", "em_fog", "", "em_st"] }),
            pick: match kind { 2 => match s.text("in_sky") { "rain" => 1, "snow" => 2, _ => 0 }, 3 => match s.text("sg_art") { "bird" => 1, "koi" => 2, "pic" => 3, _ => 0 }, 6 => mood as u8, _ => 0 },
            more: if kind == 3 { s.on("sg_light") as u8 + match s.text("sg_fine") { "big" => 2, "small" => 4, _ => 0 } } else { (kind == 2 && s.text("in_mode") == "night") as u8 },
        }), self.testing)
    }
    /// The floating taskbar: there or not, as the settings say.
    /// One picture of the screen while the taskbar is on its way: only what moves
    pub unsafe fn taskbar_step(&mut self) {
        crate::deck::shown();
        let mut new = self.bar.as_mut().is_some_and(|b| b.flow(&self.g, &self.s, self.tt[TASKBAR]));
        if let Some(l) = &mut self.logo { new |= l.flow(&self.g) }
        if new { self.g.commit() }
    }
    pub unsafe fn taskbar(&mut self) {
        for (n, ms) in crate::bar::SLOWEST.lock().unwrap().drain(..) { crate::start::wrote(&self.s.dir, &format!("taskbar: {n} steps, the longest {ms} ms")) }
        Bar::other_screens(self.s.on("bar_all"));
        Bar::shape(&self.s);
        match (self.s.on("bar"), &mut self.bar) {
            (true, None) => { self.s.put("bar_cut", "1".into()); self.bar = Some(Bar::new(self.h, self.testing)) }
            (true, Some(b)) => b.draw(&self.g, &self.s, self.tt[TASKBAR]),
            (false, Some(b)) => { b.close(); self.bar = None; self.s.put("bar_cut", "0".into()) }
            (false, None) if self.s.num("bar_cut", 0.0) > 0.0 => { crate::bar::mend(); self.s.put("bar_cut", "0".into()) } // we were stopped hard
            _ => {}
        }
        self.bar_wave();
        let icons = crate::pxbar::READY && self.s.on("bar") && crate::mix::has(&self.s, "px_bar") && self.s.on("px_icons");
        if icons && self.pxbar.is_none() { self.pxbar = Some(crate::pxbar::PxBar::new(self.h, self.testing)) }
        if !icons { if let Some(mut x) = self.pxbar.take() { x.close() } }
        if let Some(x) = &mut self.pxbar { x.draw(&self.g, &self.s, self.tt[TASKBAR]) }
        crate::logo::Logo::other_screens(self.s.on("bar_all"));
        match (self.s.on("bar_logo"), &mut self.logo) {
            (true, None) => self.logo = Some(crate::logo::Logo::new(self.h, self.testing)),
            (false, Some(l)) => { l.close(); self.logo = None }
            _ => {}
        }
        self.logo_paint();
    }
    /// The Windows logo in the colours of the taskbar, or of Duskayde
    pub unsafe fn logo_paint(&mut self) {
        let Some(l) = &mut self.logo else { return };
        let (s, t, b, own) = (&self.s, &self.t, &self.bar, &self.tt[TASKBAR]);
        let app = s.text("bar_logoc") == "app";
        l.draw(&self.g, s.text("bar_logoshape"), s.text("bar_logopic"), s.on("bar_logogif"), |bar| if app { [t.steel, t.red] } else { b.as_ref().map_or(Bar::own(s, own), |b| b.colours(bar, s, own)) });
    }
    /// The theme out of the background: seen now, or the last time
    pub fn lights(&self) -> Option<Theme> {
        let l = crate::wall::FOUND.lock().unwrap().iter().find(|x| x.0 == 0).map(|x| x.1);
        l.or_else(|| { let v: Vec<Color> = self.s.text("au_last").split(' ').filter_map(|x| u32::from_str_radix(x, 16).ok()).map(hex).collect(); Some([*v.first()?, *v.get(1)?]) }).map(crate::wall::theme)
    }
    fn themes(&self) -> (Theme, [Theme; 6]) {
        let (own, l) = (crate::dusk::theme(&self.s).unwrap_or_else(|| self.s.theme()), self.lights());
        let of = |(k, mine): (&str, &str)| l.filter(|_| self.s.on(k)).or_else(|| crate::paint::own(&self.s, mine).filter(|_| !self.s.on(k))).unwrap_or(own); // paint.rs
        (of(("au_panel", "pc_panel")), [("au_clock", "pc_clock"), ("au_notch", "pc_notch"), ("au_st", "pc_st"), ("au_ov", "pc_ov"), ("au_tr", "pc_tr"), ("bar_auto", "pc_bar")].map(of))
    }
    /// Every part in its colours: your theme, or those of the background. Draws only what has others now
    pub unsafe fn recolour(&mut self) {
        let on = Store::AUTO.iter().any(|k| self.s.on(k));
        crate::wall::ALL.store(on, std::sync::atomic::Ordering::Relaxed);
        if on { Bar::watch(self.h) } else { crate::wall::FOUND.lock().unwrap().retain(|x| x.0 != 0) }
        let seen = crate::wall::FOUND.lock().unwrap().iter().find(|x| x.0 == 0).map(|x| x.1);
        if let Some(c) = seen { // for the next start, so nothing jumps
            let c = c.map(|c| format!("{:02x}{:02x}{:02x}", (c.0 * 255.0).round() as u8, (c.1 * 255.0).round() as u8, (c.2 * 255.0).round() as u8)).join(" ");
            if self.s.text("au_last") != c { self.s.put("au_last", c) }
        }
        crate::dusk::set(&self.s, self.h as isize);
        let at = Instant::now();
        let (t, tt) = self.themes();
        let inked = crate::tint::set(&self.s, t, tt[CLOCK], tt[TASKBAR]);
        let (was, had) = (std::mem::replace(&mut self.t, t), std::mem::replace(&mut self.tt, tt));
        let edge = self.edge_colour();
        if self.edge.replace(edge).is_some_and(|e| e != edge) && self.s.on("borders") { self.edges() }
        if had[CLOCK] != tt[CLOCK] && (self.widget.is_some() || self.pixel.is_some()) { self.clock() }
        if had[NOTCH] != tt[NOTCH] { self.notch_colours() }
        if had[OVERLAY] != tt[OVERLAY] { let f = game::front(); self.over_step(f.as_ref()) }
        if had[TASKBAR] != tt[TASKBAR] || was != t { self.taskbar() }
        if was != t {
            if let Some(i) = &mut self.tray { i.colour(&t, self.set.as_ref().map(|x| x.h)) }
            (self.drawn, self.hero_size, self.li.glow) = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0));
            self.fixed();
            self.layout();
        } else if had != tt { self.set_redraw() }
        if inked { self.lake(); self.clock(); self.taskbar(); self.dressed(); self.set_redraw() }
        if self.testing && (was != t || had != tt) { crate::start::wrote(&self.s.dir, &format!("colours: {:.1} ms", at.elapsed().as_secs_f32() * 1000.0)) }
    }
    /// The background has other colours: the edge of the taskbar goes over to them, softly.
    pub unsafe fn bar_colours(&mut self) { if let Some(b) = &mut self.bar { b.turn(); SetTimer(self.h, 4, 33, None); } }
    pub unsafe fn bar_fade(&mut self) {
        if self.bar.as_mut().is_none_or(|b| b.fade(&self.g, &self.s, self.tt[TASKBAR])) { KillTimer(self.h, 4); }
        if self.s.text("bar_logoc") != "app" { self.logo_paint() }
    }
    /// The light inside the boxes that moves with the sound; slower looks while it is quiet, none in a game
    pub unsafe fn bar_wave(&mut self) {
        let on = self.s.on("bar") && ["bar_wave", "bar_light", "bar_halo"].iter().any(|k| self.s.on(k));
        let next = match &mut self.bar { Some(b) if on => b.wave(&self.g, &self.s, &self.tt[TASKBAR]), Some(b) => { b.wave_off(&self.g); 0 } _ => 0 };
        if next != self.waves { self.waves = next; if next == 0 { KillTimer(self.h, crate::bar::WAVE); } else { SetTimer(self.h, crate::bar::WAVE, next, None); } }
    }
    /// The strip once more: now, and shortly after a click, when the answer is there
    pub unsafe fn strip_soon(&mut self, last: bool) {
        if last { KillTimer(self.h, crate::bar::SOON); } else { SetTimer(self.h, crate::bar::SOON, 260, None); }
        if let Some(b) = &mut self.bar { if b.strip(&self.g, &self.s, self.tt[TASKBAR]) { self.g.commit() } }
    }
    /// A click on the thin strip
    pub unsafe fn strip_press(&mut self, right: bool, x: i32, y: i32) {
        use crate::mini;
        let Some(piece) = self.bar.as_ref().and_then(|b| b.piece(x, y)) else { return };
        if !right {
            match piece { "song" => crate::media::ask(crate::media::Do::Toggle), "mic" => crate::ears::ask(crate::ears::Do::Mic), _ => return }
            self.play(Ev::Tab);
            return self.strip_soon(false);
        }
        let there = self.bar.as_ref().map_or(vec![], |b| b.pieces());
        let m = CreatePopupMenu();
        let item = |m: HMENU, i: usize, t: &str, on: bool| { AppendMenuW(m, if on { MF_STRING | MF_CHECKED } else { MF_STRING }, i, crate::ar::wide(t).as_ptr()); };
        if piece == "song" { item(m, 10, "Next", false); item(m, 11, "Back", false); AppendMenuW(m, MF_SEPARATOR, 0, null()); }
        let looks = mini::looks(piece);
        if !looks.is_empty() {
            let key = mini::PIECES.iter().find(|p| p.0 == piece).map_or("", |p| p.3);
            let l = CreatePopupMenu();
            for (j, o) in looks.iter().enumerate() { item(l, 100 + j, &o.1[..1].to_string().to_uppercase().chars().chain(o.1[1..].to_lowercase().chars()).collect::<String>(), self.s.text(key) == o.0) }
            AppendMenuW(m, MF_POPUP, l as usize, crate::ar::wide("Look").as_ptr());
        }
        for (i, r, t) in [(3, false, "Move left"), (4, true, "Move right")] { if mini::shift(&self.s, piece, r, &there).is_some() { item(m, i, t, false) } }
        item(m, 5, "Take away", false);
        let more: Vec<_> = mini::PIECES.iter().enumerate().filter(|p| !self.s.on(p.1.1)).collect();
        if !more.is_empty() {
            let l = CreatePopupMenu();
            for (i, p) in more { item(l, 200 + i, p.2, false) }
            AppendMenuW(m, MF_POPUP, l as usize, crate::ar::wide("Add").as_ptr());
        }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        let l = CreatePopupMenu();
        for (j, o) in crate::bar::SHAPES.iter().enumerate() { item(l, 300 + j, ["Boxes", "Whole width", "Floating"][j], self.s.text("bar_shape") == o.0) }
        AppendMenuW(m, MF_POPUP, l as usize, crate::ar::wide("Taskbar").as_ptr());
        item(m, 12, "See-through", self.s.on("bar_clear"));
        item(m, 14, "Sound waves", self.s.on("bar_wave"));
        item(m, 13, "Beside the clock", self.s.text("bar_side") == "right");
        item(m, 1, "Settings", false);
        SetForegroundWindow(self.h);
        let c = if self.testing { std::fs::read_to_string(self.s.dir.join("menu.txt")).ok().and_then(|x| x.trim().parse().ok()).unwrap_or(0) } else { TrackPopupMenu(m, TPM_RETURNCMD | TPM_BOTTOMALIGN, x, y, 0, self.h, null()) };
        DestroyMenu(m);
        let own = mini::PIECES.iter().find(|p| p.0 == piece).unwrap();
        match c {
            1 => self.settings(4),
            3 | 4 => if let Some(o) = mini::shift(&self.s, piece, c == 4, &there) { self.s.put("bar_order", o) },
            5 => self.s.flip(own.1),
            12 => { self.s.flip("bar_clear"); self.taskbar(); self.clear_help() }
            14 => { self.s.flip("bar_wave"); self.taskbar() }
            13 => { let v = if self.s.text("bar_side") == "right" { "" } else { "right" }; self.s.put("bar_side", v.into()) }
            300..=302 => { self.s.put("bar_shape", crate::bar::SHAPES[c as usize - 300].0.into()); self.taskbar() }
            10 => crate::media::ask(crate::media::Do::Next),
            11 => crate::media::ask(crate::media::Do::Back),
            100..=109 => if let Some(o) = looks.get(c as usize - 100) { self.s.put(own.3, o.0.into()) },
            200..=209 => if let Some(p) = mini::PIECES.get(c as usize - 200) { self.s.flip(p.1) },
            _ => return,
        }
        self.set_redraw();
        self.strip_soon(false);
    }
    /// See-through without the program that makes it fully clear: the settings say what to do. Never over a game
    unsafe fn clear_help(&mut self) {
        if self.s.on("bar_clear") && !self.testing && crate::bar::helper().is_null() && !game::front().is_some_and(|f| f.full) { self.settings(4) }
    }
    /// Another window came to the front: Windows' taskbar goes over or under it a moment later. For a while our boxes and the logo look very often, so they come and go with it.
    pub unsafe fn follow(&mut self, first: bool) {
        if first { self.follows = std::time::Instant::now(); SetTimer(self.h, 6, 10, None); }
        if self.bar.is_none() && self.logo.is_none() || self.follows.elapsed().as_millis() > 1500 { KillTimer(self.h, 6); return; }
        let f = game::front();
        let new = self.bar.as_mut().is_some_and(|b| b.step(f.as_ref()));
        if let (true, Some(l)) = (new || self.bar.is_none(), &mut self.logo) { l.step(&self.g, f.as_ref()) }
        if let (true, Some(x)) = (new, &mut self.pxbar) { x.step(&self.g, &self.s, self.tt[TASKBAR]) }
    }
    /// Twice a second: what is in front, the overlay over it, play time.
    pub unsafe fn watch(&mut self) {
        let f = game::front();
        self.beat += 1;
        if self.beat % 2 == 1 && self.tab == MIC { self.mic_meter() }
        if self.beat % 20 == 0 && crate::store::LOST.swap(false, std::sync::atomic::Ordering::Relaxed) && !std::mem::replace(&mut self.told_lost, true) {
            if let Some(t) = &mut self.tray { t.say("Duskayde cannot save", "Something holds its files, or the disk is full. What you change now may be gone at the next start") }
        }
        if self.beat % 2 == 0 { self.guest_step() }
        if self.beat % 10 == 1 { self.keep_keys(); self.tray_icon() } // keys taken by another program, icon lost? again in 5 s
        if let (true, Some(w)) = (self.raised, &f) { // you went to another window; at first Windows itself moves the focus around
            if self.since.elapsed().as_millis() < 1500 { self.above = w.hwnd } else if w.hwnd != self.above { self.lower() }
        }
        if shell::utc() / 3600 != self.minute / 60 { // ANOTHER EVERY HOUR
            if self.s.text("scene") == "auto" { self.layout() }
            if [self.s.text("scene"), self.s.text("w_scene")].contains(&"auto") { self.clock() }
        }
        if shell::utc() / 60 != self.minute { self.minute = shell::utc() / 60; let full = f.as_ref().is_some_and(|f| f.full); self.vault_minute(full); if !full && self.s.on("selfup") && (self.beat > 80 && self.minute >= self.up_next) { self.up_next = self.minute + 360; crate::selfup::look(self.h as usize, &self.s.dir, false) } if !full && self.beat > 120 { self.list_daily() } }
        // every minute, not over a game; a test looks every 3 seconds
        let (each, wait) = if self.testing { (6, 2) } else { (120, 50) };
        if self.beat % each == each / 2 && self.s.on("gone") && !f.as_ref().is_some_and(|f| f.full) { crate::gone::look(&self.s, std::time::Duration::from_secs(wait)) }
        crate::wall::BUSY.store(f.as_ref().is_some_and(|f| f.full && (f.screen.left, f.screen.top) == (0, 0)), std::sync::atomic::Ordering::Relaxed);
        *crate::start::GAME_AT.lock().unwrap() = f.as_ref().filter(|f| f.full).map(|f| f.screen);
        crate::start::GAME.store(f.as_ref().is_some_and(|f| f.full), std::sync::atomic::Ordering::Relaxed);
        crate::start::IN_GAMES.store(self.s.on("st_game"), std::sync::atomic::Ordering::Relaxed);
        if self.beat > 3 && !f.as_ref().is_some_and(|f| f.full) { if let Some(at) = self.hello_due.take() { self.hello(at) } }
        if self.news_due && self.hello_due.is_none() && self.set.as_ref().is_none_or(|x| x.step.is_none()) && self.beat > 3 && !f.as_ref().is_some_and(|f| f.full) { self.news_due = false; self.settings(13) } // never over a game
        if self.beat % 4 == 0 { self.list_watch() }
        crate::echo::follow(&self.s);
        if crate::echo::news() && self.listed() && self.tab == MIC { self.list_show() }
        if self.beat % 2 == 0 {
            match self.track.tick(&mut self.s, f.as_ref()) {
                Event::Start(key) => {
                    self.play.start();
                    if self.s.on("boost") { extras::boost(&self.s.dir, true); }
                    if self.s.on("savebackup") { extras::backup(&self.s, &key) }
                }
                Event::End(key, name, secs, gpu, cpu) => {
                    extras::boost(&self.s.dir, false);
                    let r = self.play.end(key, name, secs, gpu, cpu);
                    if self.s.on("report") && secs >= if self.testing { 3 } else { 180 } { r.keep(&self.s); self.recap_show(true) }
                    if matches!(self.page, Page::Tab | Page::Vault) && self.drag.is_none() { self.reload(); self.layout() }
                }
                Event::None => {}
            }
        }
        if self.beat % 2 == 0 { // the summary: once a second, only while the game is in front
            let pid = self.track.playing().map(|p| p.0).filter(|_| self.s.on("report"));
            crate::readings::PLAY.store(pid.is_some(), std::sync::atomic::Ordering::Relaxed);
            let data = self.testing.then_some(self.s.dir.as_path());
            self.play.second(pid.filter(|p| f.as_ref().is_some_and(|f| f.pid == *p)).unwrap_or(0), self.over.as_ref().map(|o| o.frames()), data);
        }
        if let Some(w) = &mut self.recap { w.step() }
        if self.bar.is_some() && !crate::start::lifted() { crate::bar::sink() }
        if let Some(b) = &mut self.bar { b.step(f.as_ref()); if b.strip(&self.g, &self.s, self.tt[TASKBAR]) { self.g.commit() } }
        if let Some(l) = &mut self.logo { l.step(&self.g, f.as_ref()) }
        if let Some(x) = &mut self.pxbar { x.step(&self.g, &self.s, self.tt[TASKBAR]) }
        self.over_step(f.as_ref());
        self.tr_step(f.as_ref());
        self.notch_step(f.as_ref());
    }
    /// The overlay right now; with its settings open it shows how it will look.
    pub unsafe fn over_step(&mut self, f: Option<&game::Front>) {
        let look = self.set.as_ref().is_some_and(|x| x.overlay_open()) && self.s.on("ov_preview") && !self.blocked_there(f);
        let games = self.set.as_ref().is_some_and(|x| x.games_open());
        if let Some(o) = &mut self.over { o.plain = !games; if games { o.dress.clone_from(&self.dress) } else { o.dress.clear() } o.preview = look; o.step(&self.g, &mut self.s, self.tt[OVERLAY], f) }
    }
    pub unsafe fn bye(&mut self) {
        self.track.save(&self.s);
        if let Some(t) = extras::boost(&self.s.dir, false) { let _ = t.join(); }
        self.tray = None;
        crate::start::listen(self.h, false);
        crate::joy::alone_with(&mut self.s, false); // the button is Windows' again while we are away
        crate::tr::stop();
        if let Some(b) = &mut self.bar { b.close(); self.s.put("bar_cut", "0".into()) }
        if let Some(l) = &mut self.logo { l.close() }
        if let Some(x) = &mut self.pxbar { x.close() }
        crate::pxwall::close();
        crate::stage::close();
        if let Some(o) = &mut self.over { o.close() }
        if let Some(w) = &self.recap { w.close() }
        if let Some(n) = &mut self.notch { n.close() }
        self.save();
    }

    /// Pictures that never change size: the drifting lights and the tab mark.
    pub unsafe fn fixed(&self) {
        let t = self.t;
        if crate::skin::look(&self.s).is_none() { self.g.paint(&self.bg, 8.0, 8.0, 1.0, |p| p.fill(rect(-4.0, -4.0, 16.0, 16.0), 0.0, t.bg)) }
        if let Some(l) = crate::skin::look(&self.s) { self.g.paint(&self.mark, RAIL - 16.0, TAB - 8.0, self.k, |p| crate::skin::mark(p, &self.s, l, t, RAIL - 16.0, TAB - 8.0)); return; }
        self.g.paint(&self.mark, RAIL - 16.0, TAB - 8.0, self.k, |p| {
            p.fill(rect(0.0, 0.0, RAIL - 16.0, TAB - 8.0), 12.0, t.red.a(0.17));
            p.fill(rect(RAIL - 19.0, 14.0, 3.0, TAB - 36.0), 1.5, t.red);
        });
    }

    // ---------------------------------------------------------------- where things are
    pub fn area(&self) -> Rect {
        let t = HEAD + if self.parted() { PARTS_H } else { 0.0 } + if self.show_hero() { HERO + 14.0 } else { 0.0 } + if self.show_strip() { STRIP + 12.0 } else { 0.0 };
        Rect { l: PAD, t, r: self.w - RAIL, b: self.ht - if crate::skin::look(&self.s).is_some() { 18.0 } else { 8.0 } }
    }
    fn show_hero(&self) -> bool { self.hero.is_some() && self.ht > 430.0 }
    fn fixed_tiles(&self) -> usize { self.tiles.iter().take_while(|t| t.app.is_none()).count() }
    /// The pages on the right side, from top to bottom, and how much room each gets
    fn rail(&self) -> (Vec<usize>, f32) {
        let l: Vec<usize> = (0..=LAST).filter(|i| there(&self.s, self.slim, *i) && (*i != CONV || !paired(&self.s)) && (*i <= TRANS || kit(&self.s).first() == Some(i))).collect();
        let h = ((self.gear_y() - HEAD) / l.len() as f32).min(TAB);
        (l, h)
    }
    fn gear_y(&self) -> f32 { self.ht - 16.0 - TAB - if self.s.on("support") { 56.0 } else { 0.0 } }
    /// columns, tile width, tile height. A bigger panel has room for more: the icons grow only a
    /// touch, and only while all of them still fit.
    fn cells(&self) -> (usize, f32, f32) {
        let a = self.area();
        let (w, h) = (a.r - a.l - 6.0, a.b - a.t);
        let cols = |s: f32| ((w / s).floor() as usize).max(1);
        let mut s = if self.s.on("grow") { self.size * 1.1 } else { self.size };
        while s > self.size && self.tiles.len().div_ceil(cols(s)) as f32 * s > h { s -= 1.0 }
        let s = s.max(self.size);
        (cols(s), w / cols(s) as f32, s)
    }
    fn slot(&self, i: usize) -> Rect {
        let (n, w, h) = self.cells();
        rect((i % n) as f32 * w, (i / n) as f32 * h, w, h)
    }
    pub fn max_scroll(&self) -> f32 {
        let a = self.area();
        if self.listed() { return (self.li.high - (a.b - a.t)).max(0.0); }
        let (n, _, h) = self.cells();
        let full = self.tiles.len().div_ceil(n) as f32 * h;
        (full - (a.b - a.t)).max(0.0)
    }
    /// OPTIMIZE has its things on a few pages of its own
    pub fn parted(&self) -> bool { self.listed() && (self.tab == OPT || matches!(self.tab, DL | CONV) && paired(&self.s) || self.tab >= TRANS && kit(&self.s).len() > 1) }
    /// The place at the side that belongs to this page
    fn side(&self) -> usize { if self.tab == CONV && paired(&self.s) { DL } else if self.tab >= TRANS { kit(&self.s).first().copied().unwrap_or(self.tab) } else { self.tab } }
    /// The buttons at the top of a page: name, sign, is it this one
    fn top_button(&self, i: usize) -> (&'static str, char, bool) {
        if self.tab == OPT { (PARTS[i].0, PARTS[i].1, i == self.li.part) } else { let m = &MORE[i - DL]; (m.1, m.2, i == self.tab) }
    }
    fn part_boxes(&self) -> Vec<(usize, Rect)> {
        let l = if self.tab == OPT { self.parts() } else if self.tab >= TRANS { kit(&self.s) } else { vec![DL, CONV] };
        let a = self.area();
        let q = ((a.r - a.l - 2.0) / l.len() as f32).min(170.0);
        l.iter().enumerate().map(|(n, i)| (*i, rect(a.l + n as f32 * q, a.t - PARTS_H, q - 6.0, 34.0))).collect()
    }
    pub fn at(&self, x: f32, y: f32) -> Hit {
        if x > self.w - RAIL + 4.0 {
            if self.s.on("support") && y > self.ht - 68.0 { return Hit::Support; }
            let g = self.gear_y();
            if y >= g && y < g + TAB { return Hit::Gear; }
            let (l, th) = self.rail();
            return if y < HEAD { Hit::None } else { l.get(((y - HEAD) / th) as usize).map_or(Hit::None, |i| Hit::Tab(*i)) };
        }
        if y < HEAD {
            if self.page == Page::Vault && self.typing.is_none() && x < 130.0 { return Hit::Back; }
            let r = self.w - RAIL;
            if self.up_box().is_some_and(|b| x >= b.l && x < b.r) { return Hit::Update; }
            if self.slim { return self.signs().into_iter().find(|s| x >= s.2.l && x < s.2.r + 2.0).map_or(Hit::None, |s| s.0); }
            if x > r - 44.0 { return if self.tab >= DL { Hit::None } else { Hit::Add }; }
            if self.s.on("search") && x > r - 80.0 { return Hit::Search; }
            return Hit::None;
        }
        if self.show_hero() && y < HEAD + HERO { return if x > PAD && x < self.w - RAIL - 6.0 { Hit::Hero } else { Hit::None }; }
        let a = self.area();
        if self.parted() && y < a.t { return self.part_boxes().into_iter().find(|(_, r)| x >= r.l && x < r.r && y >= r.t && y < r.b).map_or(Hit::None, |p| Hit::Part(p.0)); }
        if x < a.l || x > a.r || y < a.t || y > a.b { return Hit::None; }
        let (x, y) = (x - a.l, y - a.t + self.scroll.v);
        if self.listed() { return self.li.at(x, y).map_or(Hit::None, Hit::Row); }
        let (n, w, h) = self.cells();
        let (c, r) = ((x / w) as usize, (y / h) as usize);
        if c < n && r * n + c < self.tiles.len() { Hit::Tile(r * n + c) } else { Hit::None }
    }

    // ---------------------------------------------------------------- pages
    pub unsafe fn open(&mut self, page: Page, tab: usize) {
        if self.listed() { self.list_gone() }
        self.card_away();
        (self.page, self.tab) = (page, tab);
        self.drag = None;
        self.reload();
        self.scroll = Glide::new(0.0);
        self.ga = Glide::new(0.0);
        self.fade = Glide { v: 0.0, to: 1.0 };
        self.hit = Hit::None;
        self.layout();
        for i in 0..self.tiles.len() { self.snap(i) } // a new page starts in place and comes in as a whole
        (self.shine_at.1, self.ring_at.1, self.come) = (1.0, 1.0, COME);
        if self.s.on("motion") && !self.listed() && !matches!(self.s.text("fx_page"), "slide" | "none") { // or icon by icon
            (self.come, self.fade) = (0.04, Glide::new(1.0));
            for t in &mut self.tiles { self.g.fade(&mut t.v) }
        } else if self.s.text("fx_page") == "none" { self.fade = Glide::new(1.0) }
        self.place();
    }

    /// Reads the tab's apps again. Tiles that stay keep their place and glide to the new one.
    pub unsafe fn reload(&mut self) {
        let view = match self.page { Page::Vault => "Vault", _ => self.view() };
        let mut l: Vec<Option<App>> = vec![];
        match self.page {
            Page::Find => {
                let q = self.typing.as_ref().map_or(String::new(), |t| t.text.to_lowercase());
                let mut a: Vec<App> = TABS.iter().flat_map(|t| self.s.apps(t.view)).filter(|a| a.name.to_lowercase().contains(&q) || a.file.to_lowercase().contains(&q)).collect();
                a.sort_by_key(|a| !a.name.to_lowercase().starts_with(&q));
                l.extend(a.into_iter().map(Some));
            }
            _ if self.listed() => self.list_load(),
            _ => {
                if self.page == Page::Tab && self.tab == 0 { l.push(None) }
                l.extend(self.s.apps(view).into_iter().map(Some));
            }
        }
        self.track.forget();
        let mut old = std::mem::take(&mut self.tiles);
        for a in l {
            let key = |x: &Option<App>| x.as_ref().map(|a| (a.view, a.file.clone()));
            if let Some(i) = old.iter().position(|t| key(&t.app) == key(&a)) { self.tiles.push(old.remove(i)); continue; }
            let icon = match &a { Some(a) => self.s.icon(a), None => self.vault_file() };
            let v = self.g.visual();
            self.grid.add(&v);
            let name = a.as_ref().map_or("VAULT".into(), |a| a.name.clone());
            let z = Glide::new(0.0);
            self.tiles.push(Tile { icon: self.g.load(&icon.to_string_lossy()), app: a, name, v, x: z, y: z, z: Glide::new(1.0), sp: Spin::new() });
            let i = self.tiles.len() - 1;
            self.snap(i);
            self.drawn = (0.0, 0.0); // the next layout draws it, once the final size is known
        }
        for t in &old { self.grid.remove(&t.v) }
        if self.shine_at.0 >= self.tiles.len() { self.shine_at = (0, 1.0) }
        if self.ring_at.0 >= self.tiles.len() { self.ring_at = (0, 1.0) }
        if self.come >= COME { for t in &mut self.tiles { t.v.solid() } } else { for t in &mut self.tiles { self.g.fade(&mut t.v) } }
        let on = matches!(self.page, Page::Tab | Page::Vault) && (self.page == Page::Vault || self.tab == 0) && self.s.on("hero");
        self.hero = if on { self.s.hero(view) } else { None };
        self.hero_logo = self.hero.as_ref().filter(|_| self.s.on("hero_logo")).and_then(|h| h.logo.as_ref()).and_then(|p| self.g.load_trim(&p.to_string_lossy()));
        self.hero_size = (0.0, 0.0);
    }

    /// The picture of the VAULT tile: yours, else the one that comes with Duskayde
    fn vault_file(&self) -> PathBuf {
        let d = self.s.dir.join(r"Icons\Vault");
        if !self.s.on("vault_pic") { return PathBuf::new(); }
        let (own, base) = (d.join("_folder.png"), d.join("_base.png"));
        if own.is_file() { return own; }
        let pic: &[u8] = include_bytes!("fx/vault.png");
        if std::fs::metadata(&base).map_or(true, |m| m.len() != pic.len() as u64) { let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(&base, pic); }
        base
    }
    pub unsafe fn vault_picture(&mut self) {
        let f = self.vault_file();
        let icon = self.g.load(&f.to_string_lossy());
        if let Some(t) = self.tiles.iter_mut().find(|t| t.app.is_none()) { t.icon = icon; self.drawn = (0.0, 0.0); self.layout() }
    }
    unsafe fn vault_pick(&mut self) {
        let Some(f) = shell::pick_image(self.h, "Picture for VAULT") else { return };
        let d = self.s.dir.join(r"Icons\Vault");
        let _ = std::fs::create_dir_all(&d);
        if shell::save_round(&f, &d.join("_new.png")) && std::fs::rename(d.join("_new.png"), d.join("_folder.png")).is_ok() {
            if !self.s.on("vault_pic") { self.s.flip("vault_pic") }
            self.vault_picture()
        } else if let Some(t) = &mut self.tray { t.say("Windows can't open this picture", "Use a GIF, PNG, JPG, BMP or WEBP file") }
    }
    /// Games and programs that are no longer on this PC, or are again
    pub unsafe fn gone_news(&mut self) {
        if !self.s.on("gone") || self.drag.is_some() || self.typing.is_some() { return; } // the next look finds them again
        let (off, back) = crate::gone::apply(&self.s);
        if off.is_empty() && back.is_empty() { return; }
        if let Some(t) = &mut self.tray {
            if !off.is_empty() { t.say(&off.join(", "), "Deleted from this PC, so it left the panel. It comes back if you install it again") } else { t.say(&back.join(", "), "Installed again: back on the panel") }
        }
        self.card_away();
        self.reload();
        self.layout();
    }

    /// desk = onto the desktop, else onto the panel
    pub unsafe fn regain(&mut self, desk: bool) {
        if desk {
            let l = crate::gone::off_desktop(&self.s);
            if l.is_empty() { self.play(Ev::Tab); self.back_said = "Nothing is missing on the desktop".into(); return; }
            if !self.sure(&format!("Put {} apps back on your desktop?\n\nOnly what was there before. The panel keeps them too.", l.len())) { return; }
            let l = crate::gone::to_desktop(&self.s, &l);
            self.play(Ev::On);
            self.back_said = format!("{} came back: {}", l.len(), l.join(", "));
            return;
        }
        let l = crate::gone::regain(&self.s);
        self.play(if l.is_empty() { Ev::Tab } else { Ev::On });
        self.back_said = if l.is_empty() { "Nothing is missing, all of them are on the panel".into() } else { format!("{} came back: {}", l.len(), l.join(", ")) };
        if l.is_empty() { return; }
        self.card_away();
        self.reload();
        self.layout();
    }

    unsafe fn snap(&mut self, i: usize) {
        let r = self.slot(i);
        (self.tiles[i].x, self.tiles[i].y) = (Glide::new(r.l), Glide::new(r.t));
    }
    /// Every tile heads for its place.
    fn arrange(&mut self) {
        for i in 0..self.tiles.len() {
            if self.drag.as_ref().is_some_and(|d| d.i == i) { continue; }
            let r = self.slot(i);
            (self.tiles[i].x.to, self.tiles[i].y.to) = (r.l, r.t);
        }
    }

    unsafe fn measure(&mut self) {
        let mut r: RECT = zeroed();
        GetClientRect(self.h, &mut r);
        (self.w, self.ht) = (r.right as f32 / self.k, r.bottom as f32 / self.k);
    }

    /// After a resize, another tab, another icon size: redraws what changed size, moves the rest.
    pub unsafe fn layout(&mut self) {
        self.measure();
        self.card_away();
        self.scroll.to = self.scroll.to.min(self.max_scroll());
        self.scroll.v = self.scroll.v.min(self.max_scroll());
        let (k, w, h) = (self.k, self.w, self.ht);
        let look = crate::skin::look(&self.s);
        self.g.round_clip(&self.root, w * k, h * k, match look { None | Some(crate::pixel::ORBIT) => 14.0 * k, Some(crate::pixel::DUSK) => 9.0 * k, _ => 0.0 });
        let solid = 1.0 - self.s.clear("scene");
        if let Some(l) = look { // the frame of the theme in place of our background
            let pictured = crate::skin::pictured(&self.s);
            let dusk = if l == crate::pixel::DUSK { let mut r: RECT = zeroed(); GetWindowRect(self.h, &mut r); crate::dusk::aim((IsWindowVisible(self.h) != 0).then_some(r), crate::tint::PANEL, (w, h)); crate::dusk::mark() } else { String::new() };
            self.bg.scale(1.0, 1.0);
            let key = format!("{dusk}{l} {w} {h} {k} {solid} {} {:?} {}", crate::tint::mark(crate::skin::suit(&self.s), crate::tint::PANEL), [self.t.bg, self.t.red, self.t.steel], format!("{} {pictured}", self.s.text("in_mode")));
            if self.framed != key { self.hero_size = (0.0, 0.0); self.g.paint(&self.bg, w, h, k, |p| { crate::skin::frame(p, &self.s, l, self.t, w, h, RAIL, false); if pictured { p.fill(crate::skin::hole(l, w, h), if crate::pixel::round_frame(l) { 13.0 } else { 0.0 }, self.t.bg.a(solid)) } }); self.framed = key }
        } else {
            if !self.framed.is_empty() { self.hero_size = (0.0, 0.0) }
            self.framed.clear();
            self.g.paint(&self.bg, 8.0, 8.0, 1.0, |p| p.fill(rect(-4.0, -4.0, 16.0, 16.0), 0.0, self.t.bg.a(solid)));
            self.bg.scale(w * k / 8.0, h * k / 8.0);
        }
        let shown = look.is_none() || crate::skin::pictured(&self.s);
        self.scene.root.at(if shown { 0.0 } else { -9000.0 }, 0.0);
        let q = look.map_or(rect(0.0, 0.0, w, h), |l| crate::skin::hole(l, w, h));
        self.scene.root.clip(Rect { l: q.l * k, t: q.t * k, r: q.r * k, b: q.b * k });
        self.scene.quiet = self.listed();
        self.scene.set(&self.g, &self.s, "scene", self.s.num("scene_light", 100.0) / 100.0, self.t, w, h, k);
        let a = self.area();
        self.gridc.at(a.l * k, a.t * k);
        self.gridc.clip(rect(0.0, 0.0, (a.r - a.l) * k, (a.b - a.t) * k));
        let (l, th) = self.rail();
        self.my.to = HEAD + l.iter().position(|i| *i == self.side()).unwrap_or(0) as f32 * th + (th - TAB + 8.0) / 2.0;
        self.draw_hero();
        self.draw_strip();
        if self.listed() { self.drawn = (0.0, 0.0); self.list_build(); self.scroll.to = self.scroll.to.min(self.max_scroll()); self.scroll.v = self.scroll.v.min(self.max_scroll()); self.list_draw() } else { self.li.visual().at(-9000.0, 0.0); self.draw_tiles() }
        self.arrange();
        self.draw_chrome();
        self.place();
        self.set_layout();
    }

    // ---------------------------------------------------------------- drawing (only when something really changes)
    unsafe fn draw_hero(&mut self) {
        let (w, k) = (self.w - PAD - RAIL - 6.0, self.k);
        if !self.show_hero() { self.heroc.at(-9000.0, 0.0); return; }
        self.heroc.at(PAD * k, HEAD * k);
        self.g.round_clip(&self.heroc, w * k, HERO * k, 12.0 * k);
        if self.hero_size == (w, k) { return; }
        self.hero_size = (w, k);
        let art = self.hero.as_ref().and_then(|h| h.art.as_ref()).and_then(|p| self.g.load_sized(&p.to_string_lossy()));
        let t = self.t;
        let ww = w + 48.0;
        // over a background of yours nothing hides its corners: it is cut itself
        let form = crate::skin::look(&self.s).filter(|l| !crate::pixel::round_frame(*l) && crate::skin::pictured(&self.s)).map(|l| vec![crate::skin::cut(l, rect(24.0, 0.0, w, HERO), 0.0)]);
        let draw = |p: &Pen| match &art {
            // a sharp picture fills it all, as it is: never pulled out of shape (Steam's banner is 3.1 : 1)
            Some((b, bw, bh)) if *bw >= ww * k * 0.8 => { // the upper part of a tall picture: faces are there
                let s = (ww / bw).max(HERO / bh);
                p.image(b, rect((ww - bw * s) / 2.0, (HERO - bh * s) * if bw / bh >= 2.2 { 0.35 } else { 0.22 }, bw * s, bh * s), 1.0);
            }
            // a small picture: soft behind, the whole picture sharp on the right, its left edge fading in
            Some((b, bw, bh)) => {
                let s = (ww / bw).max(HERO / bh);
                p.image(b, rect((ww - bw * s) / 2.0, (HERO - bh * s) * 0.4, bw * s, bh * s), 0.9);
                p.fill(rect(0.0, 0.0, ww, HERO), 0.0, Color(0.02, 0.02, 0.05, 0.3));
                let ih = HERO.min(bh / k); // never bigger than it is
                let iw = (ih * bw / bh).min(ww * 0.62);
                let ih = iw * bh / bw;
                let (x, y) = (ww - 24.0 - iw - 8.0, (HERO - ih) / 2.0);
                const N: usize = 16; // the first third comes in step by step
                let fade = iw * 0.35;
                for i in 0..N {
                    let (a, z) = (fade * i as f32 / N as f32, fade * (i + 1) as f32 / N as f32);
                    p.image_part(b, rect(x + a, y, z - a, ih), Rect { l: a / iw * bw, t: 0.0, r: z / iw * bw, b: *bh }, (i as f32 + 0.5) / N as f32);
                }
                p.image_part(b, rect(x + fade, y, iw - fade, ih), Rect { l: fade / iw * bw, t: 0.0, r: *bw, b: *bh }, 1.0);
            }
            None => p.gradient(rect(0.0, 0.0, w + 48.0, HERO), 0.0, (0.0, 0.0), (w, HERO), &[(0.0, t.steel.a(0.35)), (1.0, t.red.a(0.45))]),
        };
        self.g.paint(&self.heroi, ww, HERO, k, |p| if let Some(f) = &form { p.inside(f, || draw(p)) } else { draw(p) });
    }

    unsafe fn draw_tiles(&mut self) {
        let (_, w, h) = self.cells();
        if self.drawn == (w, h * self.k) { return; }
        self.drawn = (w, h * self.k);
        for i in 0..self.tiles.len() { self.draw_tile(i) }
        let t = self.t;
        let (b, k) = (icon_box(w, h), self.k);
        let ic = b.r - b.l;
        self.g.round_clip(&self.shine[1], ic * k, ic * k, ic * 0.2 * k);
        self.shine[1].at(b.l * k, b.t * k);
        self.g.paint(&self.shine[2], ic, ic * 1.6, k, |p| p.gradient(rect(0.0, 0.0, ic, ic * 1.6), 0.0, (ic * 0.2, ic * 0.2), (ic * 0.8, ic * 0.5), &[(0.0, WHITE.a(0.0)), (0.5, WHITE.a(0.42)), (1.0, WHITE.a(0.0))]));
        self.g.paint(&self.ring, ic * 2.0, ic * 2.0, k, |p| {
            for i in 0..5 { let x = ic * 0.5 - i as f32 * 2.0; p.stroke(rect(x, x, ic * 2.0 - x * 2.0, ic * 2.0 - x * 2.0), ic * 0.24 + i as f32 * 2.0, if i == 0 { WHITE.a(0.8) } else { t.red.a(0.6 - i as f32 * 0.12) }, 2.0) }
        });
        let _w = crate::skin::wear(&self.g, &self.s);
        self.g.paint(&self.glow, w, h, self.k, |p| {
            let r = rect(3.0, 1.0, w - 6.0, h - 4.0);
            p.gradient(r, 12.0, (0.0, 0.0), (0.0, h), &[(0.0, t.red.a(0.10)), (1.0, t.red.a(0.30))]);
            p.stroke(r, 12.0, t.red.a(0.85), 1.0);
        });
    }
    unsafe fn draw_tile(&self, i: usize) {
        let ((_, w, h), t, me) = (self.cells(), self.t, &self.tiles[i]);
        let _w = crate::skin::wear(&self.g, &self.s);
        let look = crate::skin::look(&self.s);
        let game = self.tab == 0 && me.name != "VAULT"; // a game keeps its name
        self.g.paint(&me.v, w, h, self.k, |p| {
            let b = icon_box(w, h);
            if let Some(l) = look { crate::skin::plate(p, &self.s, l, &t, b) }
            let ic = b.r - b.l;
            match &me.icon {
                Some(m) => p.image(m, b, 1.0),
                None => {
                    p.fill(b, ic * 0.22, t.steel.a(0.25));
                    p.text(&me.name.chars().take(1).collect::<String>(), b, ic * 0.5, true, t.text, Al::C);
                }
            }
            p.text(&if game { crate::ar::raw(&me.name) } else { me.name.clone() }, rect(4.0, h * 0.68, w - 8.0, h * 0.24), (h * 0.115).clamp(10.5, 17.0), false, t.text, Al::C);
        });
    }

    /// Everything still that lies on top: title, banner text, tabs, edges.
    unsafe fn draw_chrome(&self) {
        let (w, h, t) = (self.w, self.ht, self.t);
        let _w = crate::skin::wear(&self.g, &self.s);
        let look = crate::skin::look(&self.s);
        self.g.paint(&self.chrome, w, h, self.k, |p| {
            if let Some(l) = look.filter(|_| crate::skin::pictured(&self.s)) { crate::skin::frame(p, &self.s, l, t, w, h, RAIL, true) }
            if look.is_none() {
            p.gradient(rect(w - RAIL - 30.0, 0.0, RAIL + 30.0, h), 0.0, (w - RAIL - 30.0, 0.0), (w - RAIL + 30.0, 0.0), &[(0.0, t.bg.a(0.0)), (1.0, t.bg.a(0.5 * (1.0 - self.s.clear("scene"))))]); // the names there stay readable on any background
            p.gradient(rect(0.0, 0.0, w, 2.0), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
            p.stroke(rect(0.0, 0.0, w, h), 14.0, WHITE.a(0.09), 1.0);
            p.fill(rect(w - RAIL + 4.0, HEAD, 1.0, h - HEAD - 16.0), 0.0, WHITE.a(0.07));
            }
            let hot = |x: Hit| self.hit == x;
            if let Some(y) = &self.typing { // the line you type in
                let r = rect(PAD, 9.0, w - RAIL - PAD - if self.slim { 128.0 } else { 92.0 }, 30.0);
                p.fill(r, 8.0, WHITE.a(0.08));
                p.stroke(r, 8.0, t.red.a(0.8), 1.0);
                p.icon(if y.rename.is_some() { '\u{E8AC}' } else { '\u{E721}' }, rect(r.l + 4.0, r.t, 28.0, 30.0), 12.0, t.red);
                let hint = if y.rename.is_some() { "New name, then Enter" } else { "Type a name, Enter opens the first" };
                let (s, c) = if y.text.is_empty() { (hint.to_string(), t.dim) } else { (format!("{}|", y.text), t.text) };
                p.text(&s, rect(r.l + 36.0, r.t, r.r - r.l - 44.0, 30.0), 14.0, false, c, Al::L);
            } else {
                let mut x = PAD + 4.0;
                if self.page == Page::Vault {
                    p.icon('\u{E76B}', rect(PAD - 4.0, 10.0, 26.0, 28.0), 12.0, if hot(Hit::Back) { t.text } else { t.red });
                    x += 22.0;
                }
                let title = match self.page { Page::Vault => "VAULT", _ if self.tab == CONV && paired(&self.s) => MORE[0].1, _ if self.tab >= TRANS => KIT.0, _ if self.tab >= DL => MORE[self.tab - DL].1, _ => TABS[self.tab].label };
                crate::skin::title(p, &self.s, look, title, x, &t);
            }
            let r = w - RAIL;
            if self.slim { for (a, sign, b) in self.signs() { p.icon(sign, b, if a == Hit::Close { 12.0 } else { 15.0 }, if hot(a) || (a == Hit::Pin && self.s.on("pages_pin")) { t.red } else { t.dim }) } }
            else if self.tab < DL { p.icon('\u{E710}', rect(r - 42.0, 9.0, 34.0, 30.0), 15.0, if hot(Hit::Add) { t.red } else { t.dim }) }
            if self.s.on("search") && !self.slim { p.icon('\u{E721}', rect(r - 78.0, 9.0, 34.0, 30.0), 15.0, if hot(Hit::Search) || self.page == Page::Find { t.red } else { t.dim }) }
            if let (Some(s), Some(b)) = (self.up_text(), self.up_box()) { // a new Duskayde is there
                p.fill(b, 13.5, t.red.a(if hot(Hit::Update) { 1.0 } else { 0.8 }));
                p.text(&s, b, 11.5, true, WHITE, Al::C);
            }
            if let (true, Some(o)) = (self.show_hero(), &self.hero) {
                let r = rect(PAD, HEAD, w - PAD - RAIL - 6.0, HERO);
                let b = Color(0.02, 0.02, 0.05, 1.0);
                let form = self.g.form.get();
                self.g.form.set(Form { dark: false, ..Form::NONE }); // a picture is behind it: light on dark, whatever the panel is made of
                let shade = || p.gradient(r, 12.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, b.a(0.86)), (0.5, b.a(0.45)), (1.0, b.a(0.05))]);
                match look.filter(|l| !crate::pixel::round_frame(*l) && crate::skin::pictured(&self.s)) { Some(l) => p.inside(&[crate::skin::cut(l, r, 0.0)], shade), None => shade() }
                let on = hot(Hit::Hero);
                if let Some(l) = look { crate::skin::banner(p, &self.s, l, &t, r, on) } else { p.stroke(r, 12.0, if on { t.red.a(0.9) } else { WHITE.a(0.1) }, 1.0) }
                self.g.form.set(Form { dark: false, ..form });
                let tw = r.r - r.l - 40.0;
                p.text("CONTINUE", rect(r.l + 20.0, r.t + 14.0, tw, 16.0), 11.5, true, t.red, Al::L);
                match &self.hero_logo { // its logo, when there is one: as wide as it may be, never out of shape
                    Some((b, q)) => { let (bw, bh) = (q.r - q.l, q.b - q.t); let s = (220.0 / bw).min(34.0 / bh); p.image_part(b, rect(r.l + 20.0, r.t + 29.0 + (34.0 - bh * s) / 2.0, bw * s, bh * s), *q, 1.0) }
                    None => crate::skin::named(p, look, |z| p.text(&crate::ar::raw(&o.name), rect(r.l + 20.0, r.t + 29.0, tw, 34.0), 25.0 * z, true, WHITE, Al::L)),
                }
                p.text(&o.sub, rect(r.l + 20.0, r.t + 62.0, tw, 18.0), 12.5, false, t.dim, Al::L);
                let b = rect(r.l + 20.0, r.b - 37.0, 92.0, 26.0);
                p.fill(b, 13.0, if on { t.red } else { t.red.a(0.85) });
                let ink = ink(t.red);
                p.icon('\u{E768}', rect(b.l + 14.0, b.t, 20.0, 26.0), 12.0, ink);
                p.text("PLAY", rect(b.l + 38.0, b.t, 50.0, 26.0), 13.0, true, ink, Al::L);
                self.g.form.set(form);
            }
            if self.parted() {
                for (i, r) in self.part_boxes() {
                    let (on, q) = (hot(Hit::Part(i)), self.top_button(i));
                    let me = q.2;
                    p.fill(r, 9.0, t.bg.a(0.45));
                    p.fill(r, 9.0, if me { t.red.a(0.30) } else { WHITE.a(if on { 0.13 } else { 0.06 }) });
                    if me { p.stroke(r, 9.0, t.red.a(0.8), 1.0) }
                    let tw = self.g.width(q.0, 12.5, true);
                    let x = (r.l + r.r - tw - 22.0) / 2.0; // the sign and the name together in the middle
                    let c = if me || on { t.text } else { t.dim };
                    if r.r - r.l > tw + 34.0 { p.icon(q.1, rect(x - 2.0, r.t, 18.0, 34.0), 13.0, if me { t.red } else { c }); p.text(q.0, rect(x + 22.0, r.t, tw + 8.0, 34.0), 12.5, true, c, Al::L) }
                    else { p.text(q.0, r, 12.0, true, c, Al::C) }
                }
            }
            let item = |y: f32, f: f32, glyph: char, label: &str, me: bool, hit: Hit| { // f: less room, all a bit closer
                let c = if me || hot(hit) { t.text } else { t.dim };
                p.icon(glyph, rect(w - RAIL + 8.0, y + 8.0 * f, RAIL - 16.0, 30.0 * f), 21.0 * f.max(0.8), if me { crate::skin::on_mark(look, &t) } else { c });
                p.text(label, rect(w - RAIL + 8.0, y + 38.0 * f, RAIL - 16.0, 18.0 * f), 11.5, true, c, Al::C);
            };
            let (l, th) = self.rail();
            for (n, i) in l.into_iter().enumerate() {
                let (glyph, label) = if i < DL { (TABS[i].glyph, TABS[i].label) } else if i >= TRANS { (KIT.1, KIT.0) } else { (MORE[i - DL].2, MORE[i - DL].1) };
                item(HEAD + n as f32 * th, th / TAB, glyph, label, i == self.side(), Hit::Tab(i));
            }
            let (g, on) = (self.gear_y(), hot(Hit::Gear)); // Duskayde's own settings
            p.neon(w - RAIL / 2.0, g + 23.0, 26.0, &t, on);
            p.text("SETTINGS", rect(w - RAIL + 8.0, g + 38.0, RAIL - 16.0, 18.0), 11.5, true, if on { t.text } else { t.dim }, Al::C);
            if self.s.on("support") {
                let c = if hot(Hit::Support) { t.text } else { t.dim };
                p.icon(crate::support::GLYPH, rect(w - RAIL + 8.0, h - 66.0, RAIL - 16.0, 26.0), 19.0, c);
                p.text("SUPPORT", rect(w - RAIL + 8.0, h - 39.0, RAIL - 16.0, 18.0), 11.5, true, c, Al::C);
            }
            for i in 0..3 { // the corner you can pull
                for j in 0..=i { p.fill(rect(w - 8.0 - j as f32 * 4.0, h - 16.0 + i as f32 * 4.0, 1.6, 1.6), 0.8, t.dim.a(0.55)) }
            }
        });
    }

    // ---------------------------------------------------------------- moving (no drawing: the GPU shifts finished pictures)
    unsafe fn place(&mut self) {
        let (k, e) = (self.k, self.fade.v);
        self.grid.at(0.0, (-self.scroll.v + (1.0 - e) * 22.0) * k);
        self.grid.opacity(e);
        self.glow.at(self.gx.v * k, self.gy.v * k);
        self.glow.opacity(self.ga.v);
        let (a, (_, w, h)) = (self.area(), self.cells());
        for (i, t) in self.tiles.iter().enumerate() {
            // a tile you hold lies over everything, so it can also go to the tabs
            let (ox, oy) = if self.drag.as_ref().is_some_and(|d| d.i == i) { (a.l, a.t - self.scroll.v) } else { (0.0, 0.0) };
            let (s, turn, dx, dy, see) = self.coming(i, w, h);
            let (x, y, z, r) = ((t.x.v + t.sp.px.v + dx + ox) * k, (t.y.v + t.sp.py.v + dy + oy) * k, t.z.v * s, t.sp.a + turn);
            t.v.at(x, y);
            t.v.turn(z, r, w * k / 2.0, h * k * 0.42);
            if self.come < COME { t.v.opacity(see) }
            if self.shine_at == (i, self.shine_at.1) && self.shine_at.1 < 1.0 {
                self.shine[0].at(x, y);
                self.shine[0].turn(z, r, w * k / 2.0, h * k * 0.42);
                let b = icon_box(w, h);
                self.shine[2].at((b.r - b.l) * (self.shine_at.1 * 2.4 - 1.2) * k, (b.r - b.l) * -0.3 * k);
            }
            if self.ring_at.0 == i && self.ring_at.1 < 1.0 {
                let (b, e) = (icon_box(w, h), 1.0 - (1.0 - self.ring_at.1).powi(3));
                let ic = b.r - b.l;
                self.ring.at(x + (b.l - ic * 0.5) * k, y + (b.t - ic * 0.5) * k);
                self.ring.turn(0.9 + e * 0.95, 0.0, ic * k, ic * k);
                self.ring.opacity((1.0 - self.ring_at.1).powf(1.4));
            }
        }
        if self.shine_at.1 >= 1.0 { self.shine[0].at(-9000.0, 0.0) }
        if self.ring_at.1 >= 1.0 { self.ring.at(-9000.0, 0.0) }
        self.mark.at((self.w - RAIL + 10.0) * k, self.my.v * k);
        let t = self.time;
        let s = |a: f64, b: f64| (t * a + b).sin() as f32;
        let flow = t * self.s.num("scene_speed", 100.0) as f64 / 100.0;
        self.scene.mend();
        if (self.framed.is_empty() || crate::skin::pictured(&self.s)) && (self.seen || self.scene.fresh()) { self.scene.step(&self.g, flow) } // covered: nothing is drawn
        if self.s.on("heromotion") && !crate::skin::pictured(&self.s) { self.heroi.at((-24.0 + 24.0 * s(0.17, 0.0)) * k, 0.0) } else { self.heroi.at(-24.0 * k, 0.0) }
        if let Some(x) = &mut self.widget { x.drift(&self.g, &self.s, self.tt[CLOCK], self.time, flow) }
        self.card.place(k);
        self.g.commit();
    }
    /// An icon and where it is in the window
    pub fn tile_at(&self, i: usize) -> Option<(App, Rect)> {
        let (a, r) = (self.area(), self.slot(i));
        Some((self.tiles.get(i)?.app.clone()?, rect(a.l + r.l, a.t + r.t - self.scroll.v, r.r - r.l, r.b - r.t)))
    }

    /// Where an icon of a new page is on its way: size, angle, offset, how much you see of it
    fn coming(&self, i: usize, w: f32, h: f32) -> (f32, f32, f32, f32, f32) {
        if self.come >= COME { return (1.0, 0.0, 0.0, 0.0, 1.0); }
        let kind = self.s.text("fx_page");
        let late = if kind == "zoom" { 0.0 } else { (0.2 / self.tiles.len().max(1) as f32).min(0.018) * i as f32 };
        let p = ((self.come - late) / 0.3).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - p).powi(3);
        let over = 1.0 + 2.2 * (p - 1.0).powi(3) + 1.2 * (p - 1.0).powi(2); // a touch too far, then back
        let (a, t) = (self.area(), &self.tiles[i]);
        let (cx, cy) = ((a.r - a.l - w) / 2.0 - t.x.v, (a.b - a.t - h) / 2.0 - t.y.v + self.scroll.v);
        match kind {
            "fan" => (0.4 + 0.6 * over, (1.0 - e) * -0.5, cx * (1.0 - over), cy * (1.0 - over), (p * 2.0).min(1.0)),
            "zoom" => (0.72 + 0.28 * e, 0.0, cx * 0.28 * (1.0 - e), cy * 0.28 * (1.0 - e), e),
            "flip" => (0.5 + 0.5 * over, (1.0 - over) * 1.3, (1.0 - e) * 70.0, 0.0, (p * 2.0).min(1.0)),
            _ => (0.6 + 0.4 * over, 0.0, 0.0, (1.0 - over) * 46.0, (p * 2.0).min(1.0)),
        }
    }
    pub fn play(&self, e: Ev) {
        let s = &self.s;
        if !s.on("sound") || !match e { Ev::Open => true, Ev::Hover => s.on("snd_hover"), Ev::Show | Ev::Hide => s.on("snd_start"), _ => s.on("snd_more") } { return; }
        sound::play(if s.text("snd").is_empty() { sound::KINDS[0].0 } else { s.text("snd") }, e, s.num("snd_vol", 60.0) / 100.0, s.dir.join(if s.text("snd") == "mine" { "click-mine.wav" } else { "click.wav" }));
    }
    /// The wave of light around icon i, and the icon jumps
    unsafe fn wave(&mut self, i: usize) {
        if i >= self.tiles.len() || !self.s.on("motion") { return; }
        if self.s.text("fx_hover") != "none" { self.tiles[i].sp.zv += 4.5 }
        if self.s.on("fx_launch") { self.grid.remove(&self.ring); self.grid.add(&self.ring); self.ring_at = (i, 0.0) }
    }

    /// Something you can see glides right now
    pub fn gliding(&self) -> bool { self.notch.as_ref().is_some_and(|n| n.busy()) || self.others() }
    fn others(&self) -> bool { self.start.as_ref().is_some_and(|s| !s.still()) || (self.seen && self.moving()) || self.set.as_ref().is_some_and(|x| !x.scroll.still() || !x.slide.still()) }
    pub fn moving(&self) -> bool {
        ![self.gx, self.gy, self.ga, self.my, self.scroll, self.fade].iter().all(Glide::still) || !self.tiles.iter().all(|t| t.x.still() && t.y.still() && t.z.still() && t.sp.still()) || self.come < COME || self.shine_at.1 < 1.0 || self.ring_at.1 < 1.0 || !self.card.still()
    }

    pub unsafe fn step(&mut self) { self.go(false) }
    /// drift: a background moves too, even while everything else rests
    unsafe fn go(&mut self, drift: bool) {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        if self.s.on("anim") || self.s.on("heromotion") { self.time += dt as f64 }
        self.notch_frame();
        if !drift && !self.others() { return; } // only the notch moves: nothing else is touched
        let m = if self.s.on("motion") { 1.0 } else { 1e6 };
        for (g, speed) in [(&mut self.gx, 22.0), (&mut self.gy, 22.0), (&mut self.ga, 16.0), (&mut self.my, 14.0), (&mut self.scroll, 16.0), (&mut self.fade, 11.0)] { g.step(dt, speed * m) }
        for t in &mut self.tiles {
            t.x.step(dt, 15.0 * m);
            t.y.step(dt, 15.0 * m);
            let sp = &mut t.sp;
            if m > 1.0 { (t.z.v, *sp) = (t.z.to, Spin::new()); continue; }
            let (k, b) = match self.s.text("fx_hover") { "swing" | "bounce" => (520.0, 17.0), "lift" | "none" => (420.0, 41.0), _ => (460.0, 26.0) };
            spring(&mut t.z.v, &mut sp.zv, t.z.to, k, b, dt);
            spring(&mut sp.a, &mut sp.av, 0.0, 260.0, 9.0, dt);
            sp.px.step(dt, 16.0);
            sp.py.step(dt, 16.0);
        }
        if self.come < COME { self.come += dt; if self.come >= COME { for t in &mut self.tiles { t.v.solid() } } }
        self.shine_at.1 = (self.shine_at.1 + dt / 0.55).min(1.0);
        self.ring_at.1 = (self.ring_at.1 + dt / 0.5).min(1.0);
        if let Some(x) = &mut self.set { x.scroll.step(dt, 16.0 * m); x.slide.step(dt, 13.0 * m); x.place() }
        if let Some(x) = &mut self.start { if !x.still() { x.step(dt * m) } }
        self.card.step(dt, m);
        self.list_scrolled();
        self.place();
    }

    /// 30 small moves a second while you see it and something drifts; asleep otherwise.
    pub unsafe fn tick(&mut self) {
        self.g.alive();
        if self.testing { match self.s.read("fall.txt").trim() { "panic" => { let _ = fs::remove_file(self.s.dir.join("fall.txt")); panic!("a test") } "fault" => { let _ = fs::remove_file(self.s.dir.join("fall.txt")); std::ptr::null_mut::<u32>().write_volatile(1) } "always" => panic!("a test, always"), _ => {} } }
        self.seen = visible(self.h);
        if let Some(w) = &mut self.widget { w.seen = visible(w.h) }
        if !self.seen && self.moving() { // covered halfway through a move: finish it now, so it never sleeps on an empty page
            for g in [&mut self.gx, &mut self.gy, &mut self.ga, &mut self.my, &mut self.scroll, &mut self.fade] { g.v = g.to }
            for t in &mut self.tiles { (t.x.v, t.y.v, t.z.v) = (t.x.to, t.y.to, t.z.to); (t.sp.zv, t.sp.a, t.sp.av, t.sp.px.v, t.sp.py.v) = (0.0, 0.0, 0.0, t.sp.px.to, t.sp.py.to); t.v.solid() }
            (self.come, self.shine_at.1, self.ring_at.1) = (COME, 1.0, 1.0);
            self.card.finish();
            self.list_scrolled();
            self.place();
        }
        let drift = self.seen && (self.s.on("anim") || (self.s.on("heromotion") && self.show_hero()));
        let drift = drift || (self.s.on("anim") && self.widget.as_ref().is_some_and(|w| w.seen));
        if drift || (self.seen && self.moving()) { self.go(drift) } else { self.last = Instant::now() }
        let ms = if drift { if self.s.text("scene_fps") == "60" { 16 } else { 33 } } else { 300 };
        if self.timer != ms { self.timer = ms; SetTimer(self.h, 1, ms, None); }
    }

    // ---------------------------------------------------------------- mouse
    pub unsafe fn hover(&mut self, h: Hit) {
        if h == self.hit { return; }
        let old = std::mem::replace(&mut self.hit, h);
        self.lean(h);
        self.card_hover(h);
        if let Hit::Tile(i) = h {
            let r = self.slot(i);
            (self.gx.to, self.gy.to, self.ga.to) = (r.l, r.t, 1.0);
            if self.ga.v < 0.05 { (self.gx.v, self.gy.v) = (r.l, r.t) } // appears on the tile, then glides from tile to tile
        } else {
            self.ga.to = 0.0
        }
        if let (Hit::Row(i), true) = (h, self.listed()) {
            if let Some((r, _)) = self.li.row(i).filter(|r| !matches!(r.1, Act::Mic(crate::micui::M::Eq | crate::micui::M::Slide(_) | crate::micui::M::Top | crate::micui::M::Knobs) | Act::Hear(crate::hear::H::Eq | crate::hear::H::Top))).cloned() {
                let (w, hh, t) = (r.r - r.l, r.b - r.t, self.t);
                if self.li.glow != (w, hh) { // another size of line: the light is drawn for it
                    self.li.glow = (w, hh);
                    let _w = crate::skin::wear(&self.g, &self.s);
                    self.g.paint(&self.glow, w, hh, self.k, |p| {
                        let q = (hh / 2.0).min(11.0);
                        p.gradient(rect(0.0, 0.0, w, hh), q, (0.0, 0.0), (0.0, hh), &[(0.0, t.red.a(0.12)), (1.0, t.red.a(0.30))]);
                        p.stroke(rect(0.0, 0.0, w, hh), q, t.red.a(0.85), 1.0);
                    });
                    self.ga.v = 0.0;
                }
                (self.gx.to, self.gy.to, self.ga.to) = (r.l, r.t, 1.0);
                if self.ga.v < 0.05 { (self.gx.v, self.gy.v) = (r.l, r.t) }
            }
        }
        let top = |x: Hit| !matches!(x, Hit::Tile(_) | Hit::Row(_) | Hit::None);
        if top(old) || top(h) { self.draw_chrome() }
        self.g.commit();
    }

    /// The icon under the mouse comes forward; how, you pick. Its neighbours make room in a WAVE.
    unsafe fn lean(&mut self, h: Hit) {
        let kind = self.s.text("fx_hover").to_string();
        let big = big(&kind);
        let wave = matches!(kind.as_str(), "" | "wave");
        let (_, w, hh) = self.cells();
        let me = if let Hit::Tile(i) = h { self.tiles.get(i).map(|t| (i, t.x.to, t.y.to)) } else { None };
        for (i, t) in self.tiles.iter_mut().enumerate() {
            (t.z.to, t.sp.px.to, t.sp.py.to) = (1.0, 0.0, 0.0);
            let Some((j, x, y)) = me else { continue };
            if i == j { t.z.to = big; if kind == "swing" { t.sp.av = if t.sp.av > 0.0 { -2.6 } else { 2.6 } } if kind == "bounce" { t.sp.zv += 2.4 } continue; }
            let (dx, dy) = ((t.x.to - x) / w, (t.y.to - y) / hh);
            let d = (dx * dx + dy * dy).sqrt();
            if wave && d < 1.6 { let f = 1.0 - d / 1.7; t.z.to = 1.0 + 0.05 * f; (t.sp.px.to, t.sp.py.to) = (dx / d.max(0.1) * 10.0 * f, dy / d.max(0.1) * 8.0 * f) }
        }
        if let Some((i, ..)) = me {
            self.play(Ev::Hover);
            if self.s.on("motion") && self.s.on("fx_shine") && self.come >= COME { self.grid.remove(&self.shine[0]); self.grid.add(&self.shine[0]); self.shine_at = (i, 0.0) }
        }
    }
    pub fn dragging(&self) -> bool { self.drag.is_some() }
    pub unsafe fn press(&mut self, x: f32, y: f32) {
        self.seen = true; // you clicked it, so you see it
        self.hover(self.at(x, y));
        (self.down, self.press) = (self.hit, (x, y));
        if self.mic_grab(x, y) || self.hear_grab(x, y) { SetCapture(self.h); return; }
        self.card_away();
        if let (Hit::Tile(i), true) = (self.hit, self.s.text("fx_hover") != "none") { if let Some(t) = self.tiles.get_mut(i) { t.z.to = 0.9 } } // pressed in
    }
    pub unsafe fn mouse(&mut self, x: f32, y: f32, held: bool) {
        if self.li.grab.is_some() { return if self.tab == HEAR { self.hear_drag(x, y) } else { self.mic_drag(x, y) }; }
        self.last_at = (x, y);
        if self.drag.is_none() {
            let h = self.at(x, y);
            let far = (x - self.press.0).abs() + (y - self.press.1).abs() > 8.0;
            match self.down {
                Hit::Tile(i) if held && far && i >= self.fixed_tiles() && i < self.tiles.len() && self.s.on("arrange") && matches!(self.page, Page::Tab | Page::Vault) => {
                    let (a, t) = (self.area(), &self.tiles[i]);
                    self.drag = Some(Drag { i, gx: self.press.0 - a.l - t.x.v, gy: self.press.1 - a.t + self.scroll.v - t.y.v });
                    self.grid.remove(&t.v);
                    self.root.add(&t.v);
                    self.hover(Hit::None);
                    SetCapture(self.h);
                }
                _ => { self.hover(h); self.card_mouse(x, y); return; }
            }
        }
        let (a, (n, w, hh), fx) = (self.area(), self.cells(), self.fixed_tiles());
        let over = if x > self.w - RAIL { self.at(x, y) } else { Hit::None };
        if self.drag.as_ref().is_some_and(|d| d.i >= self.tiles.len()) { self.drag = None; return; } // it left while you held it
        let d = self.drag.as_mut().unwrap();
        let (tx, ty) = (x - a.l - d.gx, y - a.t + self.scroll.v - d.gy);
        let t = &mut self.tiles[d.i];
        (t.x, t.y, t.z.to) = (Glide::new(tx), Glide::new(ty), 1.12);
        if x <= self.w - RAIL { // the others make room while you move
            let c = (((x - a.l) / w).max(0.0) as usize).min(n - 1);
            let r = ((y - a.t + self.scroll.v) / hh).max(0.0) as usize;
            let to = (r * n + c).clamp(fx, self.tiles.len() - 1);
            if to != d.i {
                let t = self.tiles.remove(d.i);
                self.tiles.insert(to, t);
                d.i = to;
                self.arrange();
            }
            if y > a.b - 24.0 { self.scroll.to = (self.scroll.to + 14.0).min(self.max_scroll()) }
            if y < a.t + 10.0 { self.scroll.to = (self.scroll.to - 14.0).max(0.0) }
        }
        if self.hit != over { self.hit = over; self.draw_chrome() }
        self.place();
    }
    /// Lets go of the held tile: it stays where it is in the list, or goes to the tab under the mouse.
    pub unsafe fn drop_tile(&mut self, ok: bool) {
        if self.li.grab.is_some() { self.point_drop() }
        let Some(d) = self.drag.take() else { return };
        self.root.remove(&self.tiles[d.i].v);
        self.grid.add(&self.tiles[d.i].v);
        self.tiles[d.i].z.to = 1.0;
        match (self.hit, &self.tiles[d.i].app) {
            (Hit::Tab(t), Some(a)) if ok && t < DL && TABS[t].view != a.view => {
                self.s.move_to(&a.clone(), TABS[t].view);
                self.reload();
                self.layout();
            }
            (_, Some(a)) if ok => {
                let l: Vec<&App> = self.tiles.iter().filter_map(|t| t.app.as_ref()).collect();
                self.s.set_order(a.view, &l);
            }
            _ => self.reload(), // Windows took the mouse away: back as it was
        }
        self.hit = Hit::None;
        self.draw_chrome();
        self.arrange();
        self.place();
    }
    /// Lets go of the point of an equalizer
    unsafe fn point_drop(&mut self) { if self.tab == HEAR { self.hear_drop() } else { self.mic_drop() } }
    pub unsafe fn release(&mut self) {
        let down = std::mem::replace(&mut self.down, Hit::None);
        if self.li.grab.is_some() { self.point_drop(); ReleaseCapture(); return; }
        if self.drag.is_some() { self.drop_tile(true); ReleaseCapture(); return; }
        if let (Hit::Tile(i), true) = (down, self.s.text("fx_hover") != "none") { if let Some(t) = self.tiles.get_mut(i) { t.z.to = if self.hit == down { big(self.s.text("fx_hover")) } else { 1.0 } } }
        if down == self.hit { self.click() }
    }

    /// The shortcuts that belong to this page
    fn view(&self) -> &'static str { TABS.get(self.tab).map_or("Apps", |t| t.view) }
    fn launch(&mut self, i: usize) { if let Some(a) = self.tiles.get(i).and_then(|t| t.app.clone()) { self.launch_app(&a) } }
    pub fn launch_app(&mut self, a: &App) {
        self.play(Ev::Open);
        shell::run(&self.s.path(a).to_string_lossy());
        self.s.opened(a);
    }

    unsafe fn click(&mut self) {
        match self.hit {
            Hit::Tab(i) => if i != self.tab || self.page != Page::Tab { self.play(Ev::Tab); self.typing = None; self.li.part = 0; self.open(Page::Tab, i) },
            Hit::Back => self.open(Page::Tab, 0),
            Hit::Gear => { self.typing = None; self.settings(2) }
            Hit::Support => crate::support::open(),
            Hit::Hero => if let Some(h) = &self.hero {
                self.play(Ev::Open);
                shell::run(&h.path.to_string_lossy());
                self.s.opened(&h.app);
            },
            Hit::Add => { let l = shell::pick(self.h); self.add(l) }
            Hit::Update => self.up_click(),
            Hit::Close => self.pages_close(),
            Hit::Pin => self.pin(),
            Hit::Search => if self.page == Page::Find { self.typing_done(false) } else { self.type_in(None) },
            Hit::Row(i) => self.list_click(i),
            Hit::Part(i) if self.tab == OPT => self.list_part(i),
            Hit::Part(i) => if i != self.tab { self.play(Ev::Tab); self.open(Page::Tab, i) },
            Hit::Tile(i) if i < self.fixed_tiles() => { self.play(Ev::Tab); self.open(Page::Vault, 0) }
            Hit::Tile(i) => { self.wave(i); self.launch(i); if self.page == Page::Find { self.typing_done(false) } }
            _ => {}
        }
    }
    pub unsafe fn resize_icons(&mut self, d: f32) {
        self.size = (self.size + d).clamp(SIZE.0, SIZE.1);
        self.ga = Glide::new(0.0);
        self.layout();
        self.save();
    }
    pub unsafe fn wheel(&mut self, d: f32, ctrl: bool) {
        if self.drag.is_some() { return; }
        self.card_away();
        if self.mic_wheel(d) || self.hear_wheel(d) { return; }
        if ctrl { self.resize_icons(d * 8.0) } else { self.scroll.to = (self.scroll.to - d * 100.0).clamp(0.0, self.max_scroll()) }
    }

    /// Files dropped on the panel or picked with +: into the tab you are looking at.
    pub unsafe fn add(&mut self, l: Vec<PathBuf>) {
        if l.is_empty() { return; }
        if self.tab == MIC && self.page == Page::Tab && self.s.on("mic_pres") { if !crate::mic::busy() { self.mic_add(l); self.mic_page() } return; } // presets
        if self.tab == HEAR && self.page == Page::Tab { self.li.note.clear(); self.hear_add(l); return self.hear_page(); }
        if self.tab == DL && self.page == Page::Tab && paired(&self.s) { self.open(Page::Tab, CONV) } // files dropped on DOWNLOADS: to be converted
        if self.tab == CONV && self.page == Page::Tab { return self.conv_pick(l); }
        let view = if self.page == Page::Vault { "Vault" } else { self.view() };
        for f in &l { self.s.add(view, f); }
        if matches!(self.page, Page::Tab | Page::Vault) { self.reload(); self.layout(); self.scroll.to = self.max_scroll() } else { self.typing = None; self.open(Page::Tab, self.tab) }
    }

    pub unsafe fn menu(&mut self, x: f32, y: f32) {
        self.card_away();
        self.last_at = (x, y);
        let row = match self.at(x, y) { Hit::Row(i) => self.li.row(i).map(|r| r.1.clone()), _ => None };
        if let Some(r) = &row { if self.list_menu(r.clone()) { return; } }
        let prog = match row { Some(Act::Prog(i) | Act::Open(i)) => self.prog(i).map(|p| (i, p.id.clone(), p.file.clone())), _ => None };
        let app = match (self.at(x, y), &row) {
            (Hit::Tile(i), _) => self.tiles[i].app.clone(),
            (_, Some(Act::Tool(i))) => self.li.tools.get(*i).cloned(),
            _ => prog.as_ref().and_then(|p| p.2.clone()).and_then(|f| self.s.apps("Mods").into_iter().chain(self.s.apps("Vault")).find(|a| a.file == f)),
        };
        let mine = app.as_ref().filter(|_| self.listed()).map(|a| a.file.clone());
        let hidden = self.has_hidden();
        let mn = CreatePopupMenu();
        let item = |id: usize, t: &str| { AppendMenuW(mn, MF_STRING, id, crate::ar::wide(t).as_ptr()); };
        if let Some(a) = &app {
            item(1, "Open");
            item(2, "Rename");
            item(3, "Show file");
            for (i, v) in VIEWS.iter().enumerate() { if *v != a.view { item(10 + i, &format!("Move to {}", v.to_uppercase())) } }
            if a.view == "Vault" { extra::menu(&self.s, a, mn) }
            if let Some(f) = &mine { item(20, if self.li.mine.folder.contains_key(f) { "Forget its mods folder" } else { "Pick its mods folder..." }) }
            if prog.is_some() { item(21, "Move up"); item(22, "Move down"); item(23, "Hide from the list") }
            item(4, "Remove from panel");
        } else if prog.is_some() {
            item(21, "Move up"); item(22, "Move down"); item(23, "Hide from the list")
        } else {
            if matches!(self.at(x, y), Hit::Tile(i) if i < self.fixed_tiles()) {
                item(30, "Change the VAULT picture...");
                if self.s.dir.join(r"Icons\Vault\_folder.png").exists() { item(31, "The first picture again") }
            }
            if let Some(t) = &hidden { item(24, t) }
            item(5, "Add...");
            item(26, "Bring my apps back to the desktop");
            item(25, "Bring my apps to the panel");
            item(6, "Settings");
            let sub = kinds_menu(&crate::scene::KINDS, if crate::skin::own(&self.s) { "-" } else { self.s.text("scene") }, 100);
            AppendMenuW(mn, MF_POPUP, sub as usize, crate::ar::wide("Background").as_ptr());
            item(9, "Close Duskayde");
        }
        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(self.h); // so a click elsewhere closes the menu
        let c = TrackPopupMenu(mn, TPM_RETURNCMD, pt.x, pt.y, 0, self.h, null()) as usize;
        DestroyMenu(mn);
        match (c, app) {
            (1, Some(a)) => self.launch_app(&a),
            (2, Some(a)) => self.type_in(Some(a)),
            (3, Some(a)) => shell::show_in_folder(&self.s.path(&a)),
            (4, Some(a)) => { let _ = self.s.remove(&a); self.reload(); self.layout() }
            (10..=13, Some(a)) => { self.s.move_to(&a, VIEWS[c - 10]); self.reload(); self.layout() }
            (20, _) => if let Some(f) = mine { self.prog_folder(&f) },
            (21 | 22, _) => if let Some(p) = prog { self.prog_move(p.0, c == 21) },
            (23, _) => if let Some(p) = prog { self.prog_hide(p.1) },
            (24, _) => self.show_hidden(),
            (30, _) => self.vault_pick(),
            (31, _) => { let _ = std::fs::remove_file(self.s.dir.join(r"Icons\Vault\_folder.png")); self.vault_picture() }
            (5, _) => { let l = shell::pick(self.h); self.add(l) }
            (25 | 26, _) => { self.regain(c == 26); if let Some(t) = &mut self.tray { t.say("YOUR APPS", &self.back_said) } }
            (6, _) => self.settings(2),
            (7 | 40 | 200..=247, Some(a)) => {
                if extra::picked(&mut self.s, &a, c) { self.play(Ev::On); self.reload() }
                self.layout()
            }
            (100..=130, _) => self.look_pick("scene", crate::scene::KINDS[c - 100].0, self.h),
            (9, _) => { DestroyWindow(self.h); }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- typing
    pub unsafe fn type_in(&mut self, rename: Option<App>) {
        SetForegroundWindow(self.h);
        SetFocus(self.h);
        let text = rename.as_ref().map_or(String::new(), |a| a.name.clone());
        let find = rename.is_none();
        if find && self.listed() { self.list_gone() }
        self.typing = Some(Typing { text, rename });
        if find { self.open(Page::Find, self.tab) } else { self.draw_chrome(); self.g.commit(); }
    }
    pub unsafe fn typing_done(&mut self, ok: bool) {
        let Some(t) = self.typing.take() else { return };
        match t.rename {
            Some(a) if a.view == "hear" => { if ok { self.hear_named(&a.file, &t.text) } self.hear_page(); self.draw_chrome(); self.g.commit() }
            Some(a) if a.view == "mic" => { if ok { self.mic_named(&a.file, &t.text) } self.mic_page(); self.draw_chrome(); self.g.commit() }
            Some(a) => { if ok { self.s.rename(&a, &t.text) } self.reload(); self.layout() }
            None => { if ok { self.launch(0) } self.open(Page::Tab, self.tab) }
        }
    }
    pub unsafe fn key(&mut self, c: char) {
        let Some(t) = &mut self.typing else { return };
        match c {
            '\r' => return self.typing_done(true),
            '\u{1b}' => return self.typing_done(false),
            '\u{8}' => { t.text.pop(); }
            '\u{7f}' => t.text.clear(), // Ctrl + Backspace
            c if !c.is_control() && t.text.chars().count() < 60 => t.text.push(c),
            _ => return,
        }
        if t.rename.is_none() { self.reload(); self.layout() } else { self.draw_chrome(); self.g.commit(); }
    }

    // ---------------------------------------------------------------- window
    pub unsafe fn rescale(&mut self, k: f32) {
        if k == self.k { return; }
        self.k = k;
        (self.hero_size, self.drawn) = ((0.0, 0.0), (0.0, 0.0));
        self.fixed();
        self.layout();
    }
    /// The picture as it is, bigger or smaller, while you pull a corner
    pub unsafe fn stretch(&self, f: f32) { self.root.scale(f, f); self.g.commit() }
    pub unsafe fn keep_on_screen(&self) { keep_on_screen(self.h) }
    pub unsafe fn save(&self) {
        let r = crate::guest::place(self.h);
        crate::store::write(&self.cfg, &format!("{} {} {} {} {} {}", r.left, r.top, r.right - r.left, r.bottom - r.top, self.size, if self.float && self.s.on("panel") { self.other } else { self.tab }));
    }
}

/// How much the icon under the mouse grows
fn big(kind: &str) -> f32 { match kind { "none" => 1.0, "lift" => 1.07, "swing" => 1.09, "bounce" => 1.13, _ => 1.14 } }
/// Where the icon is in its place
fn icon_box(w: f32, h: f32) -> Rect { let ic = (h * 0.55).min(w - 16.0); rect((w - ic) / 2.0, h * 0.09, ic, ic) }
/// Can you see this window? Looks at 49 points of it, its edges too: a strip beside another window counts. Hidden behind windows or a game = it sleeps.
pub unsafe fn visible(h: HWND) -> bool { any_seen(h) }
unsafe fn seen_points(h: HWND) -> usize {
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    let (w, t) = (r.right - r.left, r.bottom - r.top);
    (0..9).filter(|i| WindowFromPoint(POINT { x: r.left + w * (1 + i % 3 * 4) / 10, y: r.top + t * (1 + i / 3 * 4) / 10 }) == h).count()
}
/// The same with the edges, done at the first point you see
unsafe fn any_seen(h: HWND) -> bool {
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    spread(r.left, r.right).iter().any(|x| spread(r.top, r.bottom).iter().any(|y| WindowFromPoint(POINT { x: *x, y: *y }) == h))
}
/// The middle first, the edges last
fn spread(a: i32, b: i32) -> [i32; 7] { let w = b - a; [a + w / 2, a + w / 10, b - w / 10, a + w * 3 / 10, b - w * 3 / 10, a + (w / 2).min(4), b - 1 - (w / 2).min(4)] }
/// Never left half outside: back in when it hangs over the edge of its screen.
pub unsafe fn keep_on_screen(win: HWND) {
    let mut i: MONITORINFO = zeroed();
    i.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(win, MONITOR_DEFAULTTONEAREST), &mut i) == 0 { return; } // no screen right now: everything waits where it is
    // with the taskbar in other hands the free room is not yours: nothing moves out of its way
    let (m, mut r) = (if crate::guest::here() { i.rcMonitor } else { i.rcWork }, zeroed::<RECT>());
    GetWindowRect(win, &mut r);
    let (w, h) = ((r.right - r.left).min(m.right - m.left), (r.bottom - r.top).min(m.bottom - m.top));
    let (x, y) = (r.left.clamp(m.left, m.right - w), r.top.clamp(m.top, m.bottom - h));
    if (x, y, w, h) != (r.left, r.top, r.right - r.left, r.bottom - r.top) { SetWindowPos(win, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE); }
}
