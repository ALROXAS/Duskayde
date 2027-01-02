//! The settings: a window of its own. Works without the games panel; opens from the icon by the clock.
use crate::{extras, sound::{self, Ev}, extra, game, gfx::*, overlay::{line_can, line_more, metric_name, ring_can, PLACES}, panel::*, scene, shell, start::{win_back, win_now, win_set, BAR_WIN, WIN}, store::*};
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, Shell::DragAcceptFiles, WindowsAndMessaging::*}};

const SIDE: f32 = 176.0;
const ROW: f32 = 33.0;
const LEAST: (f32, f32) = (560.0, 550.0);

pub struct Sect { name: &'static str, title: &'static str, pub opts: &'static [&'static str] }
pub const SECTS: [Sect; 26] = [
    Sect { name: "HOME", title: "WHAT DO YOU WANT TO USE?", opts: &["#ON THE DESKTOP", "panel", "widget", "bar", "notch", "st", "#IN YOUR GAMES", "ov", "tr", "#SOUND", "mic", "ear", "#PAGES IN THE PANEL", "dl", "opt", "pc"] },
    Sect { name: "OVERLAY", title: "PERFORMANCE OVERLAY", opts: &[] }, // its switches: OV_TABS
    Sect { name: "GAMES PANEL", title: "GAMES PANEL", opts: &["panel", "hero", "card", "search", "drop", "gone", "+", "#THE BIG PICTURE", "hero_logo", "heromotion", "#INFO CARD", "card_art", "card_steam", "#ICONS AND EXTRAS", "grow", "arrange", "edgelight", "vault_pic", "#KEYS", "k_apps", "k_panel", "k_desk"] },
    Sect { name: "CLOCK", title: "CLOCK AND READINGS", opts: &["widget", "w_24h", "w_seconds", "w_rings", "#READINGS", "w_temps", "w_net", "w_disks", "+", "w_line", "w_glide", "w_down", "w_game", "k_clock"] },
    Sect { name: "TASKBAR", title: "TASKBAR", opts: &["bar", "bar_clear", "bar_line", "bar_dark", "bar_all", "bar_mini", "bar_logo", "bar_wave", "bar_light", "bar_halo", "bar_song", "bar_clock", "bar_mic", "+", "#WHAT THE THIN STRIP SHOWS", "bar_mini_use", "bar_mini_net", "bar_mini_down", "bar_mini_wx", "bar_mini_all", "bar_logogif", "k_clear", "#THE BOXES"] },
    Sect { name: "PLAYING", title: "WHILE YOU PLAY", opts: crate::extra::PLAYING },
    Sect { name: "GENERAL", title: "GENERAL", opts: &["autostart", "tray", "selfup", "news", "guide", "thanks", "support", "zoom", "+", "k_save"] },
    Sect { name: "MODS", title: "MODS PAGE", opts: &["mods_list", "mods_pics", "mods_off", "mods_tools"] },
    Sect { name: "DOWNLOADS", title: "DOWNLOADS AND UPDATES", opts: &["dl", "dl_files", "dl_drv", "dl_win", "dl_apps", "dl_auto", "dl_tell"] },
    Sect { name: "START MENU", title: "START MENU", opts: &["st", "st_mouse", "st_all", "st_find", "st_right", "st_power", "+", "st_game", "st_zoom", "st_add", "st_page", "st_tasks", "st_bin"] },
    Sect { name: "OPTIMIZE + PC", title: "OPTIMIZE, MY PC, CONVERT", opts: &["#PAGES IN THE PANEL", "opt", "pc", "conv", "conv_menu", "+", "#ON THE OPTIMIZE PAGE", "opt_clean", "opt_ram", "opt_tune", "opt_fast", "opt_cache", "opt_jobs", "opt_bloat", "opt_start", "opt_tools", "opt_tips", "opt_info"] },
    Sect { name: "SOUND + MOTION", title: "SOUNDS AND ANIMATIONS", opts: &["sound", "snd_more", "snd_start", "snd_hover", "|", "#MOTION", "motion", "fx_launch", "fx_shine"] },
    Sect { name: "BACKGROUNDS", title: "BACKGROUNDS", opts: &["anim", "w_move", "st_scene", "scene_mouse"] }, // LOOKS
    Sect { name: "WHAT'S NEW", title: "WHAT'S NEW", opts: &[] }, // news.rs
    Sect { name: "NO GAMES", title: "THE PANEL WITHOUT YOUR GAMES", opts: &["pages", "pages_pin"] },
    Sect { name: "TRANSLATE", title: "TRANSLATE YOUR GAMES", opts: &["tr", "tr_auto", "tr_smart", "tr_both", "+", "tr_edge", "tr_tint", "tr_log", "#KEYS", "k_tr", "k_tr2", "k_trall", "k_trput"] }, // 15
    Sect { name: "HOTKEYS", title: "ALL THE HOTKEYS", opts: &[] }, // 16: KEYS
    Sect { name: "NOTCH", title: "NEON NOTCH", opts: &[] }, // 17, its switches: NT_TABS
    Sect { name: "MIC FILTER", title: "YOUR MIC FILTER", opts: &["mic", "mic_pres", "mic_voices", "mic_echo", "mic_keep", "mic_tell", "+", "mic_same", "mic_meter", "#KEYS", "k_mic", "k_micv", "k_micn", "k_micx"] }, // 18
    Sect { name: "HEADPHONES", title: "YOUR HEADPHONES", opts: &["ear", "eq_move", "k_ear"] }, // 19
    Sect { name: "PARTS", title: "", opts: &["#BOXES ON THE DESKTOP", "dk", "px", "em", "in", "sg", "rt", "gx", "ag", "px_wx", "px_pc", "px_games", "px_todo", "px_again", "px_disc", "px_dial", "px_fire", "#BACKGROUND AND TASKBAR", "px_wall", "em_wall", "in_wall", "sg_wall", "rt_wall", "gx_wall", "ag_wall", "px_wall_all", "px_bar", "em_bar", "in_bar", "sg_bar", "rt_bar", "gx_bar", "ag_bar", "sg_light", "+", "#WHAT MOVES", "em_move", "em_fire", "em_st", "em_torch", "em_sparks", "em_fog", "in_bird", "in_lan", "in_boat", "in_fog", "in_pet", "sg_st", "sg_gem", "sg_bits", "sg_beam", "rt_st", "rt_eq", "rt_ro", "rt_job", "gx_st", "gx_met", "gx_ro", "gx_cl", "ag_st", "ag_ro", "ag_eq", "#THE BOXES", "px_st", "px_sun", "px_net", "px_more", "top_all", "px_play", "px_many", "px_disc_l", "k_todo", "k_rep"] }, // 20: no page of its own, stands on THEMES under the two pictures
    Sect { name: "THEME", title: "THEMES", opts: &["skin", "+"] }, // 21
    Sect { name: "THANKS", title: "SPECIAL THANKS", opts: &[] }, // 22: thanks.rs
    Sect { name: "MIX", title: "MIX THE THEMES", opts: &["mix", "+", "k_mix"] }, // 23: mix.rs
    Sect { name: "COLOURS", title: "COLOURS", opts: &["tint", "ag_seen", "borders", "au_all", "au_panel", "au_clock", "bar_auto", "au_notch", "au_st", "au_ov", "au_tr", "au_bd"] }, // 24: paint.rs, its cards stand for the switches
    Sect { name: "GUIDE", title: "WHAT IS WHAT", opts: &[] }, // 25: guide.rs
];
/// What stands on the left: the group it begins, its name, its sign, its pages (one of SECTS, the name of the page)
struct Nav { group: &'static str, name: &'static str, glyph: char, pages: &'static [(usize, &'static str)] }
const NAV: [Nav; 17] = [
    Nav { group: "", name: "HOME", glyph: '\u{E80F}', pages: &[(0, "")] },
    Nav { group: "", name: "GUIDE", glyph: '\u{E897}', pages: &[(GUIDE, "")] },
    Nav { group: "", name: "THEMES", glyph: '\u{E771}', pages: &[(21, "THEMES"), (23, "MIX"), (12, "BACKGROUNDS")] },
    Nav { group: "", name: "COLOURS", glyph: '\u{E790}', pages: &[(24, "")] },
    Nav { group: "DESKTOP", name: "PANEL", glyph: '\u{E7FC}', pages: &[(2, "GAMES"), (7, "MODS"), (8, "DOWNLOADS"), (10, "OPTIMIZE + PC"), (14, "NO GAMES")] },
    Nav { group: "", name: "CLOCK", glyph: '\u{E823}', pages: &[(3, "")] },
    Nav { group: "", name: "TASKBAR", glyph: '\u{E90E}', pages: &[(4, "")] },
    Nav { group: "", name: "NOTCH", glyph: '\u{E90D}', pages: &[(17, "")] },
    Nav { group: "", name: "START MENU", glyph: '\u{E8FC}', pages: &[(9, "")] },
    Nav { group: "GAMES", name: "OVERLAY", glyph: '\u{E9D9}', pages: &[(1, "")] },
    Nav { group: "", name: "TRANSLATE", glyph: '\u{E8C1}', pages: &[(15, "")] },
    Nav { group: "", name: "PLAYING", glyph: '\u{E768}', pages: &[(5, "")] },
    Nav { group: "SOUND", name: "HEADSET", glyph: '\u{E7F6}', pages: &[(18, "MIC FILTER"), (19, "HEADPHONES")] },
    Nav { group: "", name: "SOUND + MOTION", glyph: '\u{E767}', pages: &[(11, "")] },
    Nav { group: "PROGRAM", name: "HOTKEYS", glyph: '\u{E765}', pages: &[(16, "")] },
    Nav { group: "", name: "GENERAL", glyph: '\u{E713}', pages: &[(6, "")] },
    Nav { group: "", name: "WHAT'S NEW", glyph: '\u{E8E1}', pages: &[(13, "WHAT'S NEW"), (22, "SPECIAL THANKS")] },
];
/// Which theme alone has this switch
fn whose(k: &str) -> Option<usize> { ["em", "in", "sg", "rt", "gx", "ag"].iter().position(|p| k == *p || k.strip_prefix(p).is_some_and(|r| r.starts_with('_'))).map(|i| i + 2) }
/// What the page THEMES shows of the parts: all have nearly the same boxes, the others than DUSKAYDE a background and a taskbar of their own
fn parts(suit: usize, wall: usize, more: bool) -> Vec<&'static str> {
    let from = if more { wall } else { suit }; // what moves belongs to the background, wherever it comes from
    let l = SECTS[20].opts;
    let i = l.iter().position(|o| *o == "+").unwrap_or(l.len());
    let not = |k: &str| match k {
        "dk" => suit != 0,
        "px_st" => wall != 1,
        "px" | "px_wall" | "px_bar" => suit != 1,
        "px_fire" => suit != 2,
        "#WHAT MOVES" | "em_move" => wall < 2,
        "px_pc" | "px_net" | "px_more" | "#BACKGROUND AND TASKBAR" | "px_wall_all" => suit == 0,
        _ => whose(k).is_some_and(|x| x != from),
    };
    if more { &l[i + 1..] } else { &l[..i] }.iter().copied().filter(|k| !not(k)).collect()
}
fn nav_of(sect: usize) -> usize { NAV.iter().position(|n| n.pages.iter().any(|p| p.0 == sect)).unwrap_or(0) }
const GUIDE: usize = 25;
const PANEL: usize = 98; // no part of the settings: opens PANEL
/// Where the gear beside a switch of HOME goes
fn gear(key: &str) -> usize { match key { "panel" => 2, "widget" => 3, "bar" => 4, "notch" => 17, "st" => 9, "ov" => 1, "tr" => 15, "mic" => 18, "ear" => 19, "dl" => 8, _ => 10 } }
/// The three places with a background: its choice, brightness, transparency, whether it moves
const SPOTS: [(&str, usize, usize, usize, &str); 3] = [("GAMES PANEL", 5, 9, 28, "anim"), ("CLOCK", 13, 26, 29, "w_move"), ("START MENU", 14, 27, 21, "st_scene")];
/// The pages of the overlay
const OV_TABS: [(&str, &[&str]); 6] = [
    ("BASICS", &["ov", "ov_games", "ov_preview", "ov_stay", "+", "ov_share", "ov_all", "ov_key", "ov_key2"]),
    ("READINGS", &["ov_fps", "ov_api", "ov_ft", "ov_low", "ov_avg", "ov_graph", "ov_gpu", "ov_gpuclock", "ov_gpulimit", "ov_gpumem", "ov_vram", "ov_fan", "ov_cpu", "ov_cpuclock", "ov_cpupower", "ov_cpucore", "ov_ram", "ov_cache", "ov_commit",
        "ov_gameram", "ov_disk", "ov_net", "ov_play", "ov_clock"]),
    ("STYLES", &[]), ("PLACE + SIZE", &["ov_line"]), ("COLOURS", &[]), ("GAMES", &["ov_each", "k_look", "k_spot"]), // the switches of a style: STYLES
];
/// The pages of the notch
const NT_TABS: &[(&str, &[&str])] = &[
    ("LOOK", &["notch", "notch_stay", "notch_bare", "notch_waves", "notch_eyes", "notch_songcol", "+"]),
    ("PLACES", &["notch_board", "notch_under", "notch_batring"]),
    ("HOME", &["#AUDIO AND VIDEOS", "notch_music", "notch_video", #[cfg(private)] crate::extra::SIDE.0, "notch_songvol", "#THE REST", "notch_mic", "notch_out", "notch_last", "notch_use", "+", "notch_skip", "notch_player", "notch_rest", "notch_modes", "notch_played", "notch_down"]),
    ("PAGES", &["notch_games", "notch_shelf", "notch_tools", "notch_sound", "notch_copy", "notch_timer", "notch_focus", "notch_ring", "notch_beep", "notch_power", "notch_pad"]),
    ("NOTICES", &["notch_note", "notch_notevol", "notch_notegame", "notch_songnote", "notch_lowbat", "notch_wheel", "notch_big", "notch_follow"]),
    ("KEYS", &["k_notch", "k_nshelf", "k_ncopy", "k_nsound", "k_ntimer", "k_nmic", "k_nout", #[cfg(private)] crate::extra::SIDE_KEY.0, "k_nagain", "k_nmixed", "k_nbat", "k_nup", "k_ndown", "k_nboard", "k_nstay", #[cfg(all(private, not(plus)))] "k_ncallg", #[cfg(all(private, not(plus)))] "k_ncall"]),
    ("VOLUME", &["k_nmix", "notch_mixkeys", "notch_mixmouse", "notch_joy", "notch_joyonly", "notch_joyshut", "notch_joysteam", "notch_joygame"]),
    #[cfg(all(private, not(plus)))] ("CALL", &["notch_call", "notch_callgame", "notch_callvol", "notch_callfirst", "notch_callnote"]), // 7
];
fn tabs_of(sect: usize) -> &'static [(&'static str, &'static [&'static str])] { match sect { 1 => &OV_TABS, 17 => NT_TABS, _ => &[] } }
/// What only one style has. All of them are built the same way, so none is left out.
pub struct Style { id: &'static str, pub name: &'static str, what: &'static str, opts: &'static [&'static str], picks: &'static [usize], nums: &'static [usize], keys: &'static [&'static str] }
pub const STYLES: [Style; 5] = [
    Style { id: "rings", name: "NEON RINGS", what: "Round meters, the number in the middle", opts: &["ov_flip"], picks: &[15, 2], nums: &[6, 7, 4], keys: &["ov_rings", "ov_dir", "ov_fpspos", "ov_fpscol", "ov_ringsize", "ov_ringwidth", "ov_bg"] },
    Style { id: "lines", name: "NEON THE LINES", what: "A bar for every reading", opts: &["ov_lnfade"], picks: &[19, 20], nums: &[30, 31, 32, 41], keys: &["ov_lines", "ov_heat", "ov_lnfps", "ov_lnlen", "ov_lnw", "ov_lngap", "ov_lbg", "ov_lnfade"] },
    Style { id: "nline", name: "NEON LINE", what: "One thin glowing strip along the edge", opts: &["ov_nlfade", "ov_nlslash"], picks: &[21], nums: &[43, 44, 45, 46, 33], keys: &["ov_nlw", "ov_nlth", "ov_nlglow", "ov_nlhigh", "ov_nlroom", "ov_nbg", "ov_nlfade", "ov_nlslash"] },
    Style { id: "neon", name: "DUSKAYDE BASH", what: "A big FPS number, the rest under it", opts: &["ov_drule"], picks: &[], nums: &[47, 48, 49, 50, 34], keys: &["ov_dfps", "ov_dnum", "ov_dcols", "ov_dround", "ov_dbg", "ov_drule"] },
    Style { id: "msi", name: "NEON BURNER", what: "Columns of numbers, one row for each part", opts: &["ov_mbold", "ov_munit"], picks: &[], nums: &[51, 52, 42], keys: &["ov_mgap", "ov_mcol", "ov_mbg", "ov_mbold", "ov_munit"] },
];
fn style_of(s: &Store) -> usize { STYLES.iter().position(|x| x.id == s.text("ov_style")).unwrap_or(0) }
/// A small picture of a style, for its card
unsafe fn style_art(p: &crate::gfx::Pen, i: usize, r: Rect, t: crate::store::Theme) {
    let (x, y, m) = (r.l, r.t, (r.l + r.r) / 2.0);
    let (pink, blue) = (hex(0xFF2E63), hex(0x6C63FF));
    match i {
        0 => for (n, v) in [0.75, 0.45, 0.6].into_iter().enumerate() {
            let cx = m + (n as f32 - 1.0) * 34.0;
            p.ring(cx, y + 20.0, 11.0, 3.5, 1.0, WHITE.a(0.14));
            p.ring(cx, y + 20.0, 11.0, 3.5, v, t.red);
        },
        1 => for (n, v) in [0.8, 0.45, 0.62].into_iter().enumerate() {
            let (y, w) = (y + 4.0 + n as f32 * 13.0, 92.0);
            p.fill(rect(m - w / 2.0, y, 18.0, 3.0), 1.0, WHITE.a(0.6));
            p.fill(rect(m - w / 2.0, y + 5.0, w, 3.5), 1.7, WHITE.a(0.14));
            p.gradient(rect(m - w / 2.0, y + 5.0, w * v, 3.5), 1.7, (m - w / 2.0, 0.0), (m + w / 2.0, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
        },
        2 => {
            let b = rect(x + 6.0, y + 9.0, r.r - x - 12.0, 16.0);
            p.fill(b, 0.0, Color(0.0, 0.0, 0.0, 0.55));
            p.text("144  GPU 62  CPU 31", b, 9.0, true, WHITE, Al::C);
            p.gradient(rect(b.l, b.b, b.r - b.l, 8.0), 0.0, (0.0, b.b), (0.0, b.b + 8.0), &[(0.0, t.red.a(0.45)), (1.0, t.red.a(0.0))]);
            p.gradient(rect(b.l, b.b - 1.0, b.r - b.l, 2.0), 0.0, (b.l, 0.0), (b.r, 0.0), &[(0.0, t.red), (0.5, t.steel), (1.0, t.red)]);
        }
        3 => {
            let b = rect(m - 48.0, y, 96.0, 40.0);
            p.fill(b, 5.0, hex(0x0E0B16));
            p.text("144", rect(b.l + 7.0, y + 1.0, 50.0, 24.0), 21.0, false, pink, Al::L);
            p.text("FPS", rect(b.l + 48.0, y + 4.0, 40.0, 16.0), 8.0, true, hex(0xFF8FAB), Al::L);
            for (n, c) in [pink, blue, blue].into_iter().enumerate() { p.text(["62%", "31%", "14"][n], rect(b.l + 7.0 + n as f32 * 29.0, y + 25.0, 30.0, 12.0), 9.0, true, c, Al::L) }
        }
        _ => for (n, (a, b)) in [("GPU", ["62", "%", "64", "\u{b0}C"]), ("CPU", ["31", "%", "58", "\u{b0}C"]), ("D3D12", ["144", "FPS", "6.9", "ms"])].into_iter().enumerate() {
            let y = y + n as f32 * 13.5;
            p.text(a, rect(m - 52.0, y, 40.0, 13.0), 9.5, true, hex(0xFF9C1A), Al::L);
            for i in 0..2 { // the number ends at a line, its unit small and high
                let x = m + 10.0 + i as f32 * 32.0;
                p.text(b[i * 2], rect(x - 30.0, y, 30.0, 13.0), 9.5, true, WHITE, Al::R);
                p.text(b[i * 2 + 1], rect(x + 1.5, y - 1.0, 20.0, 9.0), 6.0, true, WHITE, Al::L);
            }
        },
    }
}
const SHAPE: usize = 56; // SHAPE of the taskbar
const LOGO: usize = 18; // the place of LOGO SHAPE in PICKS
/// Words, buttons and icons of a window
const SIZES: [(&str, &str); 8] = [("80", "80 %"), ("90", "90 %"), ("", "100 %"), ("115", "115 %"), ("130", "130 %"), ("150", "150 %"), ("175", "175 %"), ("200", "200 %")];
/// One of a few: key, name, (value, what you see). The first is the one at first.
const PICKS: [(&str, &str, &[(&str, &str)]); 68] = [
    ("ov_style", "STYLE", &[("rings", "NEON RINGS"), ("lines", "NEON THE LINES"), ("nline", "NEON LINE"), ("neon", "DUSKAYDE BASH"), ("msi", "NEON BURNER")]),
    ("ov_font", "FONT", &[("", "AUTO"), ("Bahnschrift", "BAHNSCHRIFT"), ("Consolas", "CONSOLAS"), ("Segoe UI", "SEGOE"), ("Arial", "ARIAL")]),
    ("ov_fpspos", "FPS PLACE", &[("rings", "UNDER RINGS"), ("top", "ABOVE RINGS"), ("bottom", "AT THE BOTTOM")]),
    ("ov_place", "CORNER", &[("0", PLACES[0]), ("1", PLACES[1]), ("2", PLACES[2]), ("3", PLACES[3])]),
    ("ov_color", "MAIN COLOUR", &[("", "THEME"), ("ff9c1a", "ORANGE"), ("ff3b4e", "RED"), ("ffd23f", "YELLOW"), ("3fe07a", "GREEN"), ("33d6ff", "CYAN"), ("5b8cff", "BLUE"), ("b46bff", "PURPLE"), ("ff5fc8", "PINK"), ("ffffff", "WHITE")]),
    ("scene", "GAMES PANEL", &scene::KINDS),
    ("scene_fps", "SMOOTHNESS", &[("30", "LIGHTEST"), ("60", "SMOOTHEST")]),
    ("st_pins", "SHOWS YOUR", &[("All", "WINDOWS PINS + APPS"), ("Win", "WINDOWS PINS"), ("Apps", "APPS"), ("Games", "GAMES"), ("Both", "GAMES AND APPS")]),
    ("st_place", "PLACE", &[("bottom", "ABOVE THE TASKBAR"), ("left", "LEFT CORNER"), ("mid", "MIDDLE OF THE SCREEN")]),
    ("snd", "SOUND", &sound::KINDS),
    ("fx_hover", "UNDER THE MOUSE", &[("wave", "WAVE"), ("swing", "SWING"), ("bounce", "BOUNCE"), ("lift", "LIFT"), ("none", "STILL")]),
    ("fx_page", "A PAGE OPENS", &[("rain", "ONE BY ONE"), ("fan", "FAN OUT"), ("zoom", "ZOOM"), ("flip", "TURN IN"), ("slide", "SLIDE"), ("none", "AT ONCE")]),
    ("st_move", "START MENU", &[("rise", "RISE"), ("pop", "POP"), ("fade", "FADE"), ("none", "AT ONCE")]),
    ("w_scene", "CLOCK", &scene::KINDS2), // 13
    ("st_look", "START MENU", &scene::KINDS2), // 14
    ("ov_dir", "RINGS LAYOUT", &[("row", "SIDE BY SIDE"), ("col", "STACKED")]),
    ("ov_fpscol", "FPS PLACE", &[("side", "BESIDE RINGS"), ("under", "UNDER RINGS"), ("top", "ABOVE RINGS")]), // 16: when stacked
    ("bar_logoc", "LOGO COLOURS", &[("bar", "LIKE THE TASKBAR"), ("app", "LIKE DUSKAYDE")]), // 17
    ("bar_logoshape", "LOGO SHAPE", &crate::logo::SHAPES), // 18
    ("ov_heat", "USAGE + HEAT", &[("own", "A LINE EACH"), ("load", "IN ONE LINE")]), // 19: how the lines start
    ("ov_lnfps", "FPS", &[("bar", "WITH A LINE"), ("top", "JUST THE NUMBER, ABOVE"), ("bottom", "JUST THE NUMBER, UNDER")]), // 20
    ("ov_nlw", "STRIP", &[("fit", "AS LONG AS THE READINGS"), ("full", "ALL ALONG THE SCREEN")]), // 21
    ("tr_where", "IT STANDS", &[("", "OVER THE ENGLISH"), ("up", "ABOVE IT"), ("down", "UNDER IT"), ("top", "TOP OF THE SCREEN"), ("low", "BOTTOM OF THE SCREEN")]), // 22
    ("tr_font", "FONT", &[("", "SEGOE"), ("Tahoma", "TAHOMA"), ("Arial", "ARIAL"), ("Times New Roman", "TIMES"), ("Sakkal Majalla", "MAJALLA"), ("Traditional Arabic", "TRADITIONAL"), ("Simplified Arabic", "SIMPLIFIED"), ("Andalus", "ANDALUS")]), // 23
    ("notch_shape", "SHAPE", &crate::notch::SHAPES), // 24
    ("notch_design", "LOOK", &crate::notch::DESIGNS), // 25
    ("notch_rim", "EDGE", &crate::notch::RIMS), // 26
    ("notch_b1", "BOARD, LEFT", &crate::notch::BIG), ("notch_b2", "BOARD, MIDDLE", &crate::notch::BIG), ("notch_b3", "BOARD, RIGHT", &crate::notch::BIG), // 27
    ("notch_h1", "HOME, BOX 1", &crate::notch::SMALL), ("notch_h2", "HOME, BOX 2", &crate::notch::SMALL), ("notch_h3", "HOME, BOX 3", &crate::notch::SMALL), ("notch_h4", "HOME, BOX 4", &crate::notch::SMALL), // 30
    ("notch_cl", "CLOSED, LEFT", &crate::notch::TINY), ("notch_cr", "CLOSED, RIGHT", &crate::notch::TINY), // 34
    ("notch_nav", "PAGES AS", &crate::notch::NAVS), // 36
    ("z_panel", "SIZE IN PANEL", &SIZES), ("z_set", "SIZE IN SETTINGS", &SIZES), // 37
    ("notch_mixsize", "OPENS", &[("", "SMALL, ONE LINE"), ("big", "BIG, ALL PROGRAMS")]), // 39
    ("notch_joybtn", "ON THE CONTROLLER", &crate::joy::BUTTONS), // 40
    ("em_ring", "THE ECLIPSE", &[("", "A CLOCK"), ("plain", "AS IT IS"), ("pic", "YOUR OWN PICTURE")]), // 41: EMBER
    ("in_ring", "THE SUN", &[("", "A CLOCK"), ("plain", "AS IT IS"), ("pic", "YOUR OWN PICTURE")]), // 42: INK
    ("in_sky", "WEATHER OVER IT", &[("", "CLEAR"), ("rain", "RAIN"), ("snow", "SNOW")]), // 43
    ("sg_ring", "AROUND THE GLASS", &[("", "A CLOCK"), ("games", "YOUR TOP GAMES"), ("signs", "SIGNS")]), // 44: STAINED
    ("sg_art", "THE GLASS", &[("", "ROSE"), ("bird", "FIREBIRD"), ("koi", "KOI"), ("pic", "YOUR OWN PICTURE")]), // 45
    ("sg_fine", "PIECES OF YOUR PICTURE", &[("", "MEDIUM"), ("big", "BIG"), ("small", "SMALL")]), // 46
    ("rt_ring", "THE MOON", &[("", "A CLOCK"), ("plain", "AS IT IS"), ("pic", "YOUR OWN PICTURE")]), // 47: UPROAR
    ("gx_ring", "THE GALAXY", &[("", "AS IT IS"), ("clock", "A CLOCK"), ("pic", "YOUR OWN PICTURE")]), // 48: GALAXY
    ("sg_games", "WHICH GAMES", &[("", "ALL YOU EVER PLAYED"), ("now", "ONLY ON THIS PC")]), // 49: STAINED, the games around it
    ("in_mode", "THE PAPER", &[("", "LIGHT COLOURS"), ("night", "DARK")]), // 50: INK, the background and the boxes
    ("bar_wavel", "SOUND WAVES", &[("", "WAVES"), ("bars", "BARS")]), // 51 - 55: the taskbar
    ("bar_gauge", "READINGS", &crate::mini::GAUGES), ("bar_songl", "AUDIO", &crate::mini::SONGS), ("bar_clockl", "CLOCK", &crate::mini::CLOCKS), ("bar_micl", "MICROPHONE", &crate::mini::MICS),
    ("bar_shape", "SHAPE", &crate::bar::SHAPES), ("bar_side", "THIN STRIP", &[("", "LEFT"), ("right", "BESIDE THE CLOCK")]), // 56, 57
    ("dial_in", "IN THE CIRCLE", &[("", "AS IN THE THEME"), ("pic", "YOUR OWN PICTURE")]), // 58 - 60: the big circle, the last two for the one out of STAINED
    ("dial_art", "IN THE CIRCLE", &[("", "ROSE"), ("bird", "FIREBIRD"), ("koi", "KOI"), ("pic", "YOUR OWN PICTURE")]), ("dial_ring", "AROUND IT", &[("", "A CLOCK"), ("games", "YOUR TOP GAMES")]),
    ("skin_sc", "IN THE PANEL", &[("", "MADE FOR THE THEME"), ("1", "THE ONE YOU PICK HERE")]), // 61
    ("lang", "LANGUAGE", &[("", "LIKE WINDOWS"), ("en", "ENGLISH"), ("ar", "العربية")]), // 62
    ("dial_bare", "AROUND THE CIRCLE", &[("", "AS IN THE THEME"), ("1", "NOTHING")]), // 63 - 65: the big circle; the last for the one out of STAINED
    ("dial_tone", "PICTURE COLOURS", &[("", "AS IN THE THEME"), ("mine", "YOUR COLOUR"), ("own", "CLASSIC")]), ("dial_glass", "PICTURE COLOURS", &[("", "CLASSIC"), ("mine", "YOUR COLOUR")]),
    ("ag_sky", "THE SKY", &crate::afterglow::SKIES), // 66: AFTERGLOW
    ("notch_callstyle", "OVER GAMES", &crate::notch::CALLS), // 67: the call
];
/// Numbers with a slider: key, name, from, to, step, at first, unit
const NUMS: [(&str, &str, f32, f32, f32, f32, &str); 62] = [
    ("ov_size", "OVERLAY SIZE", 40.0, 300.0, 5.0, 100.0, "%"), ("ov_offx", "FROM THE SIDE", 0.0, 1600.0, 5.0, 0.0, "px"), ("ov_offy", "FROM TOP / BOTTOM", 0.0, 1000.0, 5.0, 0.0, "px"),
    ("ov_outw", "EDGE STRENGTH", 1.0, 6.0, 1.0, 2.0, "px"), ("ov_bg", "DARK BOX", 0.0, 95.0, 5.0, 0.0, "%"), ("ov_alpha", "OPACITY", 30.0, 100.0, 5.0, 100.0, "%"),
    ("ov_ringsize", "RING SIZE", 36.0, 120.0, 2.0, 60.0, "px"), ("ov_ringwidth", "RING THICKNESS", 2.0, 14.0, 1.0, 6.0, "px"),
    ("scene_speed", "SPEED", 20.0, 250.0, 10.0, 100.0, "%"), ("scene_light", "BRIGHTNESS", 20.0, 100.0, 5.0, 100.0, "%"), // 8
    ("bar_round", "CORNERS", 0.0, 20.0, 1.0, 13.0, "px"), ("bar_alpha", "DARKNESS", 0.0, 100.0, 2.0, 78.0, "%"), ("bar_edge", "EDGE", 0.5, 4.0, 0.5, 1.5, "px"), // 10
    ("bar_glow", "GLOW", 0.0, 100.0, 5.0, 0.0, "%"), ("bar_pad", "ROOM AT THE SIDES", 0.0, 24.0, 1.0, 8.0, "px"), ("bar_gap", "SPLIT BOXES AT", 8.0, 120.0, 2.0, 30.0, "px"),
    ("mods_wide", "WIDTH OF A MOD", 170.0, 520.0, 10.0, 250.0, "px"), ("mods_high", "HEIGHT OF A MOD", 34.0, 80.0, 2.0, 46.0, "px"), // 16
    ("dl_count", "HOW MANY FILES", 4.0, 60.0, 2.0, 12.0, ""), // 18
    ("st_size", "SIZE", 70.0, 150.0, 5.0, 100.0, "%"), ("st_icon", "ICON SIZE", 56.0, 200.0, 4.0, 92.0, "px"), ("st_clear", "TRANSPARENCY", 0.0, 100.0, 2.0, 6.0, "%"), // 19
    ("snd_vol", "LOUDNESS", 10.0, 100.0, 5.0, 60.0, "%"), // 22
    ("card_size", "CARD SIZE", 70.0, 150.0, 5.0, 100.0, "%"), ("card_wait", "CARD COMES AFTER", 0.0, 1500.0, 50.0, 300.0, "ms"), ("card_dark", "CARD DARKNESS", 20.0, 100.0, 5.0, 70.0, "%"), // 23
    ("w_light", "BRIGHTNESS", 10.0, 100.0, 5.0, 60.0, "%"), ("st_light", "BRIGHTNESS", 10.0, 100.0, 5.0, 100.0, "%"), // 26
    ("scene_clear", "TRANSPARENCY", 0.0, 100.0, 2.0, 0.0, "%"), ("w_clear", "TRANSPARENCY", 0.0, 100.0, 2.0, 0.0, "%"), // 28
    ("ov_lnlen", "LINE LENGTH", 150.0, 600.0, 5.0, 236.0, "px"), ("ov_lnw", "LINE THICKNESS", 2.0, 16.0, 1.0, 5.0, "px"), ("ov_lngap", "SPACE BETWEEN", 0.0, 30.0, 1.0, 7.0, "px"), // 30
    ("ov_nbg", "DARK BOX", 0.0, 100.0, 5.0, 80.0, "%"), // 33: NEON LINE
    ("ov_dbg", "DARK BOX", 0.0, 100.0, 5.0, 100.0, "%"), // 34: DUSKAYDE BASH
    ("tr_size", "LETTERS", 60.0, 180.0, 5.0, 100.0, "%"), ("tr_dark", "DARK BOX", 0.0, 100.0, 5.0, 90.0, "%"), // 35: TRANSLATE
    ("tr_round", "CORNERS", 0.0, 30.0, 1.0, 14.0, "px"), ("tr_every", "READS EVERY", 100.0, 1000.0, 50.0, 200.0, "ms"), ("tr_calm", "WAITS TO FINISH", 100.0, 1500.0, 50.0, 250.0, "ms"), ("tr_hold", "STAYS FOR", 300.0, 5000.0, 100.0, 800.0, "ms"), // 37
    ("ov_lbg", "DARK BOX", 0.0, 95.0, 5.0, 0.0, "%"), ("ov_mbg", "DARK BOX", 0.0, 95.0, 5.0, 0.0, "%"), // 41: LINES, BURNER
    ("ov_nlth", "LINE THICKNESS", 1.0, 6.0, 1.0, 2.0, "px"), ("ov_nlglow", "GLOW", 0.0, 200.0, 10.0, 100.0, "%"), ("ov_nlhigh", "STRIP HEIGHT", 22.0, 44.0, 1.0, 25.0, "px"), ("ov_nlroom", "SPACE BETWEEN", 0.0, 24.0, 1.0, 0.0, "px"), // 43: NEON LINE
    ("ov_dfps", "FPS NUMBER", 30.0, 90.0, 2.0, 54.0, "px"), ("ov_dnum", "OTHER NUMBERS", 12.0, 36.0, 1.0, 18.0, "px"), ("ov_dcols", "IN ONE ROW", 1.0, 6.0, 1.0, 3.0, ""), ("ov_dround", "CORNERS", 0.0, 24.0, 1.0, 9.0, "px"), // 47: DUSKAYDE BASH
    ("ov_mgap", "ROW HEIGHT", 16.0, 36.0, 1.0, 21.0, "px"), ("ov_mcol", "AFTER THE NAMES", 4.0, 80.0, 2.0, 9.0, "px"), // 51: BURNER
    ("notch_size", "SIZE", 70.0, 160.0, 5.0, 100.0, "%"), ("notch_dark", "DARKNESS", 40.0, 100.0, 5.0, 100.0, "%"), ("notch_wait", "OPENS AFTER", 0.0, 1000.0, 20.0, 120.0, "ms"), // 53: NEON NOTCH
    ("notch_low", "BATTERY LOW AT", 5.0, 50.0, 5.0, 20.0, "%"), ("notch_fmin", "FOCUS ROUND", 5.0, 90.0, 5.0, 25.0, "min"), ("notch_bmin", "BREAK", 1.0, 30.0, 1.0, 5.0, "min"), // 56
    ("notch_mixsecs", "GOES AWAY AFTER", 2.0, 60.0, 1.0, 6.0, "s"), // 59: VOLUME
    ("st_list", "LIST SIZE", 70.0, 200.0, 10.0, 100.0, "%"), // 60: START MENU, all programs and what is found
    ("notch_callseen", "HOW CLEAR", 30.0, 100.0, 5.0, 90.0, "%"), // 61: the call over games
];
/// Every colour of the overlay: key, name, its own colour at first ("" = follows the main one)
const COLOURS: [(&str, &str, &str); 25] = [
    ("label", "Labels, all", ""), ("lbl_FPS", "FPS label", ""), ("lbl_GPU", "GPU labels", ""), ("lbl_CPU", "CPU labels", ""), ("lbl_RAM", "RAM labels", ""), ("lbl_SYS", "Drive, internet, time", ""),
    ("fps", "FPS number", ""), ("value", "Values", "ffffff"), ("unit", "Units (%, MHz...)", "b8bcc6"), ("graph", "Frame graph", ""), ("ring", "Ring or line, filled", ""), ("track", "Ring or line, empty", "2a2d38"),
    ("ringtext", "Ring number", "ffffff"), ("outline", "Text edge", "000000"), ("bg", "Dark box", "06070b"),
    ("bar_c1", "Edge, left", ""), ("bar_c2", "Edge, right", ""), ("bar_c3", "Box", ""), // the taskbar
    ("tr_c1", "Writing", "ffffff"), ("tr_c2", "Box", ""), ("tr_c3", "Edge", ""), // 18: the translation
    ("nt_edge", "Edge", ""), ("nt_mid", "Edge, middle", ""), ("nt_in", "Inside", ""), ("nt_press", "Buttons and sliders", ""), // 21: the notch, each look by itself
];
const OV_COLOURS: usize = 15;
const TR_COLOURS: usize = 18;
const NT_COLOURS: usize = 21;
fn colour_key(s: &Store, i: usize) -> String { if i >= NT_COLOURS { crate::notch::colour_key(s, i - NT_COLOURS) } else if i < OV_COLOURS { format!("ovc_{}", COLOURS[i].0) } else { COLOURS[i].0.into() } }
const NOTES: [&str; 28] = [
    "Off = not running at all. This window does not need any of them: it opens from the Duskayde",
    "icon at the bottom right (behind the arrow), or by starting Duskayde once more.",
    "What each ring shows: its middle, and the small text under it. The arrows change the order.",
    "What this style shows is chosen on the page READINGS:",
    "One colour for each single piece. AUTO = it follows the colour you picked above.",
    "Windows' own taskbar, works without the boxes too:",
    "Windows' own start menu. Windows hides a few of these in some versions:",
    "Colours of the boxes. AUTO = your theme.",
    "NO OVERLAY IN",
    "RUNNING NOW  \u{b7}  click one and the overlay never shows over it",
    "Nothing else runs now. Open a program and come back, or switch on SHOW EVERY PROGRAM.",
    "BLOCKED  \u{b7}  click one to take it off",
    "ALL OTHER PROGRAMS OF THIS PC",
    "Nothing is blocked.",
    "For all of them:",
    "Transparency: 0 % = solid, 50 % = half, 100 % = only the icons and the text stay.",
    "Used at once. A look for one game only: page GAMES.",
    "First: what the bar shows (its number is always the one of the bar). Second: one more number",
    "on the right, if you want it. The arrows change the order. Temperature: 100\u{b0} = a full bar.",
    "Full bar = the most your screen can show",
    "Just the number. Its place is chosen above",
    "Click a colour to change it. AUTO = as at first.",
    "How it reads. Waits: for games that type letter by letter. Stays: after the English is gone.",
    "These games keep their own look:",
    "The colours of this look. AUTO = as the look has it, or as your wallpaper when that is on.",
    "BOARD is a page with three big places, the same in every look. Choose what stands where:",
    "The boxes on HOME, and what stands beside the closed notch:",
    "Steam still opens on HOME? In Steam: Settings, Controller, switch off \"Guide button focuses Steam\".",
];

/// A program you can block from the overlay: name, its files, has a window now
struct Prog { name: String, exes: Vec<String>, open: bool, runs: bool }
static PROGS: std::sync::Mutex<Vec<(String, Vec<String>)>> = std::sync::Mutex::new(vec![]);

pub struct SetWin {
    pub h: HWND, _target: Com, root: Visual, bg: Visual, holder: Visual, opts: Visual, chrome: Visual,
    k: f32, pub w: f32, pub ht: f32, pub sect: usize, open: Vec<usize>, spot: usize, part: usize, topic: usize, pub painted: Vec<std::collections::HashMap<String, String>>, pub samples: Vec<crate::samples::Sample>, pub sample_arts: Vec<Option<Com>>, pub sample_own: Option<(Com, f32, f32)>, pub sample_key: String, pub sample_turn: u32, pub sample_beat: u32, pub arts: Vec<Option<Com>>, // open = the pages with all their options, spot = whose background
     pub hit: Hit, down: Hit, pub scroll: Glide, tab: usize, tracking: bool, progs: Vec<Prog>, pub step: Option<usize>, pub slide: Glide, // progs = what you can block
}
impl SetWin {
    /// Where everything on the left stands: Ok = a part, Err = the name of a group. All of them fit, in a low window too
    fn side(&self) -> Vec<(f32, f32, Result<usize, &'static str>)> {
        let heads = NAV.iter().filter(|n| !n.group.is_empty()).count();
        let hide = |n: &Nav| n.pages[0].0 == GUIDE && !crate::guide::shown();
        let more = crate::support::shown() as usize; // SUPPORT under all of them: no page, it opens the browser
        let u = ((self.ht - HEAD - 16.0) / ((NAV.iter().filter(|n| !hide(n)).count() + more) as f32 + heads as f32 * 0.85)).min(ROW);
        let (mut y, mut v) = (HEAD + 8.0, vec![]);
        for (i, n) in NAV.iter().enumerate().filter(|(_, n)| !hide(n)) {
            if !n.group.is_empty() { v.push((y, u * 0.85, Err(n.group))); y += u * 0.85 }
            v.push((y, u, Ok(i)));
            y += u;
        }
        if more > 0 { v.push((y, u, Ok(NAV.len()))) }
        v
    }
    /// Where the part with the controls begins, and what is left free beside and under it: the first steps have no list on the left
    fn from(&self) -> f32 { if self.step.is_some() { crate::hello::SIDE } else { SIDE } }
    fn under(&self) -> f32 { if self.step.is_some() { crate::hello::FOOT } else { 10.0 } }
    /// The ? beside the cross: what this page is for
    fn ask(&self) -> bool { self.step.is_none() && self.sect != GUIDE && crate::guide::shown() && crate::guide::about(self.sect).is_some() }
    /// The pages above, and which one is open
    fn names(&self) -> (Vec<&'static str>, usize) {
        if self.step.is_some() { return (vec![], 0); }
        let l = tabs_of(self.sect);
        if !l.is_empty() { return (l.iter().map(|x| x.0).collect(), self.tab); }
        let l = NAV[nav_of(self.sect)].pages;
        if l.len() < 2 || l[1].0 == 22 && !crate::thanks::shown() { (vec![], 0) } else { (l.iter().map(|p| p.1).collect(), l.iter().position(|p| p.0 == self.sect).unwrap_or(0)) }
    }
    fn page(&self) -> usize { if self.sect == 24 { return 1000 + self.part; } self.sect * 8 + if tabs_of(self.sect).is_empty() { 0 } else { self.tab } }
    /// Where the part that scrolls begins: the pages stay above it
    fn top(&self) -> f32 { if self.step.is_some() { crate::hello::TOP } else if !self.names().0.is_empty() { HEAD + 42.0 } else { HEAD } }
    fn tabs(&self) -> impl Iterator<Item = Rect> {
        let l = self.names().0;
        let room = self.w - SIDE - 14.0;
        let even = (room / l.len().max(1) as f32).min(140.0);
        let all: f32 = l.iter().map(|s| s.len() as f32 + 2.5).sum(); // in a narrow window a long name gets more of it
        let mut x = SIDE;
        l.into_iter().map(move |s| {
            let w = if even < 105.0 { room * (s.len() as f32 + 2.5) / all } else { even };
            x += w;
            rect(x - w, HEAD + 2.0, w - 6.0, 30.0)
        })
    }
    /// From the right in Arabic: the whole window in a mirror, only words and pictures turned back
    unsafe fn stand(&self, f: f32) { if crate::ar::on() { self.root.matrix([-f, 0.0, 0.0, f, (self.w * self.k * f).round(), 0.0]) } else { self.root.scale(f, f) } }
    pub unsafe fn place(&self) { self.opts.at(self.slide.v * self.k, -self.scroll.v * self.k) }
    pub unsafe fn games_open(&self) -> bool { self.sect == 1 && self.tab == 5 && IsIconic(self.h) == 0 }
    pub unsafe fn backup_open(&self) -> bool { self.sect == 6 && IsIconic(self.h) == 0 && GetForegroundWindow() == self.h }
    pub unsafe fn overlay_open(&self) -> bool { self.sect == 1 && IsIconic(self.h) == 0 }
}

pub unsafe fn register(class: &[u16]) {
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(proc);
    (wc.hInstance, wc.lpszClassName, wc.hCursor) = (GetModuleHandleW(null()), class.as_ptr(), LoadCursorW(null_mut(), IDC_ARROW));
    RegisterClassW(&wc);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_NCCALCSIZE { return 0; }
    if crate::P.is_null() { return DefWindowProcW(h, m, wp, lp); }
    let p = &mut *crate::P;
    if p.set.as_ref().is_none_or(|x| x.h != h) { return DefWindowProcW(h, m, wp, lp); }
    let k = p.set.as_ref().map_or(1.0, |x| x.k);
    let (lx, ly) = ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32);
    let from = |x: f32| if crate::ar::on() { p.set.as_ref().map_or(0.0, |s| s.w) - x } else { x };
    let (x, y) = (from(lx as f32 / k), ly as f32 / k);
    match m {
        WM_NCHITTEST => {
            let mut r: RECT = zeroed();
            GetWindowRect(h, &mut r);
            let e = (7.0 * k) as i32;
            let near = |a: i32, b: i32| if a < e { 0 } else if b <= e { 2 } else { 1 };
            let z = [[HTTOPLEFT, HTTOP, HTTOPRIGHT], [HTLEFT, HTCLIENT, HTRIGHT], [HTBOTTOMLEFT, HTBOTTOM, HTBOTTOMRIGHT]][near(ly - r.top, r.bottom - ly)][near(lx - r.left, r.right - lx)];
            let (x, y) = (from((lx - r.left) as f32 / k), (ly - r.top) as f32 / k);
            return if z == HTCLIENT && y < HEAD && p.set_at(x, y) == Hit::None { HTCAPTION } else { z } as LRESULT;
        }
        WM_ENTERSIZEMOVE => p.pull_start(h),
        WM_SIZING if p.pull_to(h, wp as u32, &mut *(lp as *mut RECT)) => return 1,
        WM_SIZE if wp as u32 != SIZE_MINIMIZED && p.pulled(h).is_some() => if let (Some(x), Some(f)) = (&p.set, p.pulled(h)) { x.stand(f); p.g.commit() },
        WM_GETMINMAXINFO if p.pulled(h).is_some() => { let k = crate::scale(h) * crate::zoom::LEAST; (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (LEAST.0 * k) as i32, y: (LEAST.1 * k) as i32 } }
        WM_GETMINMAXINFO => (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (LEAST.0 * k) as i32, y: (LEAST.1 * k) as i32 },
        WM_SIZE => if wp as u32 != SIZE_MINIMIZED { p.set_layout() },
        WM_EXITSIZEMOVE => {
            if let (true, Some(x)) = (p.pull_end(h), &p.set) { x.stand(1.0) }
            p.set_scale();
            p.set_layout();
            p.set_save();
        }
        WM_DISPLAYCHANGE => { p.set_scale(); keep_on_screen(h); p.set_layout() }
        WM_MOUSEMOVE => {
            if let Some(x) = p.set.as_mut().filter(|x| !x.tracking) {
                x.tracking = true;
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            if let Some(Hit::Slide(i)) = p.set.as_ref().map(|x| x.down) { return { p.set_slide(i, x); 0 } }
            if let Some(c @ (Hit::CutAll | Hit::CutOne)) = p.set.as_ref().map(|x| x.down) { let x = p.set_across(x); p.cut_drag(c, x, false); return 0; }
            p.set_hover(p.set_at(x, y));
        }
        WM_MOUSELEAVE => { if let Some(x) = &mut p.set { x.tracking = false } p.set_hover(Hit::None) }
        WM_LBUTTONDOWN => {
            if p.catching.is_some() { p.catch(27) } // a click ends it
            p.set_hover(p.set_at(x, y));
            let Some(s) = &mut p.set else { return 0 };
            s.down = s.hit;
            let hit = s.hit;
            if let Hit::Slide(i) = hit { SetCapture(h); p.set_slide(i, x) }
            if matches!(hit, Hit::CutAll | Hit::CutOne) { SetCapture(h); let x = p.set_across(x); p.cut_drag(hit, x, true) }
        }
        WM_LBUTTONUP => {
            let Some(s) = &mut p.set else { return 0 };
            let (down, hit) = (std::mem::replace(&mut s.down, Hit::None), s.hit);
            if matches!(down, Hit::CutAll | Hit::CutOne) { ReleaseCapture(); p.cut_keep(); p.set_hover(p.set_at(x, y)); return 0; }
            if let Hit::Slide(_) = down { ReleaseCapture(); p.s.save(); p.set_hover(p.set_at(x, y)); return 0; }
            if down == hit { p.set_click(hit) }
        }
        WM_CAPTURECHANGED => if let Some(Hit::Slide(_)) = p.set.as_ref().map(|x| x.down) { if let Some(x) = &mut p.set { x.down = Hit::None } p.s.save() },
        WM_MOUSEWHEEL => {
            let most = p.set_most();
            if let Some(x) = &mut p.set { x.scroll.to = (x.scroll.to - (wp >> 16) as i16 as f32 / 120.0 * 100.0).clamp(0.0, most) }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if p.catching.is_some() => p.catch(wp as u32),
        WM_KEYDOWN if wp == 27 => p.set_close(),
        WM_KEYDOWN if wp == 13 && p.set.as_ref().is_some_and(|x| x.step.is_some()) => p.set_click(Hit::HelloNext),
        WM_SETFOCUS => p.progs_news(), // you may have opened something meanwhile
        WM_KILLFOCUS => p.catch(27),
        WM_CLOSE => p.set_close(),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

impl Panel {
    pub unsafe fn set_scale(&mut self) { if let Some(x) = &mut self.set { x.k = crate::zoom::k(&self.s, x.h, "z_set") } }
    pub fn set_h(&self) -> HWND { self.set.as_ref().map_or(self.h, |x| x.h) }
    /// Opens the settings at a part of them, or brings the open window to the front.
    pub unsafe fn settings(&mut self, sect: usize) {
        crate::thanks::SHOWN.store(self.s.on("thanks"), std::sync::atomic::Ordering::Relaxed);
        crate::support::show(self.s.on("support"));
        crate::guide::show(self.s.on("guide"));
        if self.set.is_none() {
            let c: Vec<i32> = self.s.text("set_win").split(' ').filter_map(|x| x.parse().ok()).collect();
            let class = wide(if self.testing { "DuskaydeSettingsTest" } else { "DuskaydeSettings" });
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW, class.as_ptr(), wide("Duskayde Settings").as_ptr(), WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX,
                0, 0, 900, 620, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            let g = &self.g;
            let v = || g.visual();
            let (root, bg, holder, opts, chrome) = (v(), v(), v(), v(), v());
            for x in [&bg, &holder, &chrome] { root.add(x) }
            holder.add(&opts);
            let k = crate::zoom::k(&self.s, h, "z_set");
            let x = SetWin { h, _target: g.attach(h, &root), root, bg, holder, opts, chrome, k, w: 0.0, ht: 0.0, sect, open: vec![], spot: 0, part: 0, topic: 0, painted: vec![], samples: vec![], sample_arts: vec![], sample_own: None, sample_key: String::new(), sample_turn: 0, sample_beat: 0, arts: vec![], hit: Hit::None, down: Hit::None, scroll: Glide::new(0.0), tab: 0, tracking: false, progs: vec![], step: None, slide: Glide::new(0.0) };
            self.set = Some(x);
            if let Some(t) = &self.tray { for i in 0..2 { SendMessageW(h, WM_SETICON, i, t.icon() as isize); } }
            let (w, t) = ((900.0 * k) as i32, (620.0 * k) as i32);
            let r = if c.len() == 4 { [c[0], c[1], c[2], c[3]] } else { [(GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - t) / 2, w, t] };
            SetWindowPos(h, null_mut(), r[0], r[1], r[2], r[3], SWP_NOZORDER | SWP_FRAMECHANGED);
            self.set_scale();
            keep_on_screen(h);
        }
        self.hello_over();
        if let Some(x) = &mut self.set { (x.sect, x.tab, x.scroll) = (sect, 0, Glide::new(0.0)) }
        self.find_progs();
        self.set_layout();
        let h = self.set_h();
        ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(h);
        self.look();
    }
    pub unsafe fn set_close(&mut self) {
        if self.catching.is_some() { self.catch(27) }
        self.set_save();
        self.hello_over();
        if let Some(x) = self.set.take() { DestroyWindow(x.h); }
        self.look();
    }
    unsafe fn looks_new(&mut self) { self.play(Ev::Tab); self.keep_keys(); self.look(); self.set_layout() }
    /// What a program is called: the game you play, one of this PC's programs, or its file
    pub fn exe_name(&self, exe: &str) -> String {
        if let (Some((pid, n)), false) = (self.playing(), exe.is_empty()) { if unsafe { crate::game::path_of(pid) }.to_lowercase().ends_with(&format!("\\{exe}")) { return n.into(); } }
        if let Some(p) = PROGS.lock().unwrap().iter().find(|p| p.1.iter().any(|e| e == exe)) { return p.0.clone(); }
        let n = exe.trim_end_matches(".exe").trim_end_matches("-shipping").trim_end_matches("-win64");
        n.chars().take(1).flat_map(char::to_uppercase).chain(n.chars().skip(1)).collect()
    }
    /// You picked a colour yourself: the background is out there
    unsafe fn auto_out(&mut self, k: &str) { if self.s.on(k) { self.s.flip(k); self.recolour(); self.set_layout() } }
    /// ALL LIKE THE BACKGROUND is on when every single one is
    /// The overlay follows every change at once.
    pub unsafe fn look(&mut self) { let f = game::front(); self.over_step(f.as_ref()) }
    /// From the window to the place where the settings begin
    fn set_across(&self, x: f32) -> f32 { x - SIDE }
    /// The slider follows the mouse.
    unsafe fn set_slide(&mut self, i: usize, px: f32) {
        let Some((_, r)) = self.controls().into_iter().find(|c| c.0 == Hit::Slide(i)) else { return };
        let n = &NUMS[i];
        let v = n.2 + ((px - SIDE - r.l - 8.0) / (r.r - r.l - 16.0)).clamp(0.0, 1.0) * (n.3 - n.2);
        self.set_num(i, (v / n.4).round() * n.4);
    }
    unsafe fn set_num(&mut self, i: usize, v: f32) {
        let n = &NUMS[i];
        let v = v.clamp(n.2, n.3);
        if v == self.s.num(n.0, n.5) { return; }
        self.s.set.insert(n.0.into(), v.to_string()); // saved when you let go
        if n.0.starts_with("bar_") { self.taskbar() }
        if matches!(n.0, "w_light" | "w_clear") { self.clock() }
        if matches!(n.0, "st_light" | "st_clear") { self.start_ready() }
        if n.0.starts_with("mods_") || n.0.starts_with("dl_") || matches!(n.0, "scene_light" | "scene_clear") { if n.0 == "dl_count" && self.listed() { self.list_load() } self.layout(); return; }
        self.look();
        self.set_redraw();
    }
    unsafe fn set_save(&mut self) {
        let (h, mut r) = (self.set_h(), zeroed::<RECT>());
        if h == self.h || IsIconic(h) != 0 { return; }
        GetWindowRect(h, &mut r);
        self.s.put("set_win", format!("{} {} {} {}", r.left, r.top, r.right - r.left, r.bottom - r.top));
    }
    unsafe fn set_hover(&mut self, hit: Hit) {
        let Some(x) = &mut self.set else { return };
        if x.hit != hit { x.hit = hit; self.set_redraw() }
    }
    pub unsafe fn set_redraw(&self) { self.set_opts(); self.set_chrome(); self.g.commit() }
    fn set_most(&self) -> f32 {
        let Some(x) = &self.set else { return 0.0 };
        (self.controls().iter().map(|c| c.1.b).fold(0.0, f32::max) + 14.0 - (x.ht - x.top() - x.under())).max(0.0)
    }
    /// After a resize or a change: everything in its place again.
    pub unsafe fn set_layout(&mut self) {
        self.cut_ready();
        self.samples_soon();
        let suit = self.suit();
        if let Some(x) = self.set.as_mut().filter(|x| (x.sect == 21 || x.step.is_some_and(|n| n > 0)) && x.arts.is_empty()) { x.arts = crate::themes::arts(&self.g, suit) }
        let Some(x) = &mut self.set else { return };
        let mut r: RECT = zeroed();
        GetClientRect(x.h, &mut r);
        if r.right == 0 { return; }
        (x.w, x.ht) = (r.right as f32 / x.k, r.bottom as f32 / x.k);
        let most = self.set_most();
        let (g, t, Some(x)) = (&self.g, self.t, &mut self.set) else { return };
        let (w, h, k) = (x.w, x.ht, x.k);
        (x.scroll.to, x.scroll.v) = (x.scroll.to.min(most), x.scroll.v.min(most));
        g.round_clip(&x.root, w * k, h * k, 12.0 * k);
        let top = x.top();
        x.holder.at(x.from() * k, top * k);
        x.holder.clip(rect(0.0, 0.0, (w - x.from()) * k, (h - top - x.under()) * k));
        x.stand(1.0);
        g.paint(&x.bg, w, h, k, |p| {
            p.fill(rect(0.0, 0.0, w, h), 0.0, t.bg);
            p.gradient(rect(0.0, 0.0, w, h), 0.0, (0.0, 0.0), (w, h), &[(0.0, t.red.a(0.16)), (0.55, t.red.a(0.02)), (1.0, t.steel.a(0.12))]);
            if x.step.is_none() { p.fill(rect(0.0, 0.0, SIDE - 14.0, h), 0.0, Color(0.0, 0.0, 0.0, 0.22)) }
        });
        x.place();
        self.set_redraw();
    }
    fn set_at(&self, px: f32, py: f32) -> Hit {
        let Some(x) = &self.set else { return Hit::None };
        if py < HEAD { return if px > x.w - 48.0 { Hit::Close } else if px > x.w - 84.0 && x.ask() { Hit::Ask } else { Hit::None }; }
        if x.step.is_some() { if let Some(hit) = x.hello_at(px, py) { return hit } } else if px < SIDE - 14.0 {
            return x.side().into_iter().find(|n| py >= n.0 && py < n.0 + n.1).and_then(|n| n.2.ok()).map_or(Hit::None, |i| NAV.get(i).map_or(Hit::Support, |n| Hit::Sect(n.pages[0].0)));
        }
        if py > x.ht - 10.0 { return Hit::None; }
        if py < x.top() { return x.tabs().position(|r| px >= r.l && px < r.r && py >= r.t && py < r.b).map_or(Hit::None, Hit::Tab2); }
        let (a, b) = (px - x.from(), py - x.top() + x.scroll.v);
        self.controls().into_iter().find(|(_, r)| a >= r.l && a < r.r && b >= r.t && b < r.b).map_or(Hit::None, |c| c.0)
    }
    /// The lines of the guide in your language, with your keys in them
    fn guide_lines(&self, a: &crate::guide::Topic) -> Vec<String> {
        let key = |k: &str| KEYS.iter().position(|x| x.0 == k).filter(|_| self.s.on(k)).and_then(|i| { let (m, k) = self.s.hotkey(i); key_name(m, k) });
        a.lines.iter().map(|l| crate::guide::fill(if crate::ar::on() { l.1 } else { l.0 }, key)).collect()
    }
    /// Opens this one in the guide and brings it up
    unsafe fn guide_at(&mut self, i: usize) {
        if let Some(x) = &mut self.set { x.topic = i }
        let y = self.controls().iter().find(|c| c.0 == Hit::Guide(i)).map_or(0.0, |c| c.1.t);
        let most = self.set_most();
        if let Some(x) = &mut self.set { let (from, room) = (x.scroll.v, x.ht - x.top() - 120.0); if y < from || y > from + room * 0.5 { x.scroll = Glide::new((y - 34.0).clamp(0.0, most)) } }
        self.set_layout()
    }
    /// The settings of the notch, where you choose what stands where
    pub unsafe fn notch_places(&mut self) { self.settings(17); if self.set.is_some() { self.set_click(Hit::Tab2(1)) } }
    /// Every control of this part and its place.
    pub fn controls(&self) -> Vec<(Hit, Rect)> {
        let Some(x) = &self.set else { return vec![] };
        if let Some(n) = x.step { return self.hello_controls(x, n); }
        let w = x.w - SIDE - 20.0;
        let many = (x.sect, x.tab) == (1, 1); // the long list of readings
        let n = ((w / if many { 290.0 } else { 330.0 }) as usize).clamp(1, 3);
        let cw = (w + 10.0) / n as f32;
        let (mut v, mut top) = (vec![], 2.0);
        let mut opts = SECTS[x.sect].opts;
        if x.sect == 1 {
            opts = OV_TABS[x.tab].1;
            if x.tab == 2 { // the styles, all alike, then what only the chosen one has
                v.push((Hit::Note(16), rect(4.0, 0.0, w, 20.0)));
                let m = if w >= 600.0 { 5 } else { 3 };
                let sw = (w + 8.0) / m as f32;
                for i in 0..STYLES.len() { v.push((Hit::Style(i), rect((i % m) as f32 * sw, 26.0 + (i / m) as f32 * 92.0, sw - 8.0, 84.0))) }
                top = 26.0 + STYLES.len().div_ceil(m) as f32 * 92.0 + 6.0;
                v.push((Hit::StyleName, rect(4.0, top, w, 24.0)));
                top += 34.0;
                opts = STYLES[style_of(&self.s)].opts;
            }
        }
        if x.sect == 17 { opts = NT_TABS[x.tab].1 }
        if x.sect == 17 && x.tab == 0 { // its look first
            let mut l = 150.0f32.min(w - PICKS[25].2.iter().map(|o| 40.0 + o.1.len() as f32 * 8.0).sum::<f32>() + 6.0).max(60.0);
            for (j, o) in PICKS[25].2.iter().enumerate() { let b = 34.0 + o.1.len() as f32 * 8.0; v.push((Hit::Choice(25, j), rect(l, 2.0, b, 32.0))); l += b + 6.0 }
            top = 46.0;
        }
        if x.sect == 4 { // the three shapes as pictures
            let sw = (w + 10.0) / 3.0;
            for j in 0..PICKS[SHAPE].2.len() { v.push((Hit::Choice(SHAPE, j), rect(j as f32 * sw, 2.0, sw - 10.0, 88.0))) }
            top = 102.0;
        }
        if x.sect == 24 { opts = if matches!(x.part, crate::paint::ALL | crate::paint::BAR | crate::paint::NOTCH | crate::paint::OVER | crate::paint::TR | crate::paint::EDGES) { &["+"] } else { &[] } }
        if x.sect == 12 || (x.sect, x.tab) == (17, 5) { opts = &[] } // they stand among the choices
        let (first, more) = opts.iter().position(|o| *o == "+").map_or((opts, None), |i| (&opts[..i], Some(&opts[i + 1..])));
        let (first, last) = first.iter().position(|o| *o == "|").map_or((first, &[][..]), |i| (&first[..i], &first[i + 1..]));
        // switches side by side, a heading begins a new row
        let grid = |v: &mut Vec<_>, y: &mut f32, l: &[&'static str]| {
            let mut c = 0;
            for key in l {
                if let Some(name) = key.strip_prefix('#') {
                    if c % n > 0 { *y += CARD + 10.0 }
                    if c > 0 { *y += 8.0 }
                    v.push((Hit::Head(name), rect(4.0, *y, w, 20.0)));
                    (*y, c) = (*y + 26.0, 0);
                    continue;
                }
                let Some(i) = OPTS.iter().position(|o| o.0 == *key) else { continue };
                let l = (c % n) as f32 * cw;
                let less = if x.sect == 0 { 44.0 } else { 0.0 }; // HOME: beside each one the way to its settings
                v.push((Hit::Opt(i), rect(l, *y, cw - 10.0 - less, CARD)));
                if x.sect == 0 { v.push((Hit::Go(gear(key)), rect(l + cw - 10.0 - 38.0, *y, 38.0, CARD))) }
                c += 1;
                if c % n == 0 { *y += CARD + 10.0 }
            }
            if c % n > 0 { *y += CARD + 10.0 }
        };
        let picks = |v: &mut Vec<_>, y: &mut f32, c: usize| {
            let mut l = 150.0;
            let names: Vec<&str> = if c < PICKS.len() { PICKS[c].2.iter().map(|o| o.1).collect() } else { WIN[c - PICKS.len()].l.iter().map(|o| o.1).collect() };
            if c == LOGO { // each with its picture
                let n = ((w - 150.0) / 108.0).max(1.0) as usize;
                for j in 0..names.len() { v.push((Hit::Choice(c, j), rect(150.0 + (j % n) as f32 * 108.0, *y + (j / n) as f32 * 68.0, 102.0, 62.0))) }
                *y += names.len().div_ceil(n) as f32 * 68.0 + 6.0;
                return;
            }
            for (j, o) in names.iter().enumerate() {
                let b = 24.0 + o.len() as f32 * 8.0;
                if l + b > w && l > 150.0 { l = 150.0; *y += 34.0 }
                v.push((Hit::Choice(c, j), rect(l, *y, b, 28.0)));
                l += b + 6.0;
            }
            *y += 40.0;
        };
        // the way to COLOURS: beside the one to the backgrounds, or under it
        let colours = |v: &mut Vec<_>, y: &mut f32, part: usize| { let side = w >= 560.0; v.push((Hit::Colours(part), if side { rect(280.0, *y, 270.0, 30.0) } else { rect(0.0, *y + 38.0, 270.0, 30.0) })); *y += if side { 42.0 } else { 80.0 } };
        let pieces = |v: &mut Vec<_>, y: &mut f32, from: usize, many: usize| {
            for i in 0..many {
                let (l, t) = ((i % n) as f32 * cw, *y + (i / n) as f32 * 46.0);
                v.push((Hit::Auto(from + i), rect(l + cw - 62.0, t + 5.0, 46.0, 28.0)));
                v.push((Hit::Colour(from + i), rect(l, t, cw - 10.0, 38.0)));
            }
            *y += many.div_ceil(n) as f32 * 46.0 + 8.0;
        };
        let mut y = top;
        if x.sect == 0 {
            if crate::guide::shown() && self.s.text("guided").is_empty() { v.push((Hit::Go(GUIDE), rect(0.0, y, w, 34.0))); y += 42.0 } // until it was opened once
            v.push((Hit::Go(21), rect(0.0, y, w, 34.0)));
            y += 46.0
        }
        if x.sect == 21 {
            v.push((Hit::Say("One click changes the look of your desktop. You can go back any time, nothing is lost."), rect(4.0, y, w, 20.0)));
            y += 28.0;
            let (m, high) = if w > 1160.0 { (4, 200.0) } else if w > 560.0 { (2, 214.0) } else { (1, 190.0) };
            let tw = (w + 10.0) / m as f32;
            for i in 0..crate::themes::COUNT { v.push((Hit::Card(i), rect((i % m) as f32 * tw, y + (i / m) as f32 * (high + 10.0), tw - 10.0, high))) }
            y += crate::themes::COUNT.div_ceil(m) as f32 * (high + 10.0) + 6.0;
            grid(&mut v, &mut y, &parts(self.suit(), 0, false));
            y += 10.0;
            let has = |k: &str| crate::mix::has(&self.s, k);
            if has("em_wall") { picks(&mut v, &mut y, 41) }
            if has("in_wall") || self.s.on("in") { picks(&mut v, &mut y, 50) }
            if has("in_wall") { picks(&mut v, &mut y, 42); picks(&mut v, &mut y, 43) }
            if has("sg_wall") { picks(&mut v, &mut y, 45); if self.s.text("sg_art") == "pic" { picks(&mut v, &mut y, 46) } picks(&mut v, &mut y, 44); if self.s.text("sg_ring") == "games" { picks(&mut v, &mut y, 49) } }
            if has("rt_wall") { picks(&mut v, &mut y, 47) }
            if has("gx_wall") { picks(&mut v, &mut y, 48) }
            if has("ag_wall") { picks(&mut v, &mut y, 66) }
            v.push((Hit::Colours(crate::paint::ALL), rect(0.0, y + 4.0, 270.0, 30.0)));
            y += 48.0;
        }
        if x.sect == 23 {
            v.push((Hit::Say("Every part out of the theme you like, also over your own wallpaper. Click one and look at your desktop."), rect(4.0, y, w, 20.0)));
            y += 32.0;
            let (cw, ch) = (((w - 108.0) / 8.0).clamp(96.0, 150.0), 106.0);
            let n = (((w - 108.0) / cw + 0.01) as usize).max(1);
            for i in 0..crate::mix::PIECES.len() {
                v.push((Hit::Mix(i, 98), rect(4.0, y, 104.0, ch - 8.0)));
                let l: Vec<usize> = crate::mix::offers(&self.s, i).into_iter().chain((!crate::mix::PIECES[i].key.is_empty()).then_some(99)).collect();
                for (m, j) in l.iter().enumerate() { v.push((Hit::Mix(i, *j), rect(108.0 + (m % n) as f32 * cw, y + (m / n) as f32 * ch, cw - 7.0, ch - 7.0))) }
                y += l.len().div_ceil(n) as f32 * ch + 5.0;
                if crate::mix::PIECES[i].id == "dial" { match crate::pixel::Pixel::shown(&self.s, crate::pixel::Kind::Dial) { // what is in it, under it
                    Some(crate::pixel::PANE) => { picks(&mut v, &mut y, 59); if self.s.text("dial_art") == "pic" { picks(&mut v, &mut y, 65) } picks(&mut v, &mut y, 60) }
                    Some(_) => { picks(&mut v, &mut y, 58); if self.s.text("dial_in") == "pic" { picks(&mut v, &mut y, 64) } picks(&mut v, &mut y, 63) }
                    None => {}
                } }
            }
            y += 6.0;
            if crate::mix::any(&self.s) { v.push((Hit::MixBack, rect(0.0, y, 330.0, 32.0))); y += 46.0 }
        }
        if x.sect == 3 && crate::pixel::Pixel::shown(&self.s, crate::pixel::Kind::Time).is_some() {
            v.push((Hit::Say("Your theme has its own boxes now: they stand in place of this clock."), rect(4.0, y, w, 20.0)));
            v.push((Hit::Go(21), rect(0.0, y + 26.0, 330.0, 30.0)));
            y += 70.0;
        }
        grid(&mut v, &mut y, first);
        if !first.is_empty() { y += 12.0 }
        let open = more.is_some() && x.open.contains(&x.page());
        let nums = |v: &mut Vec<_>, y: &mut f32, i: usize| {
            let end = (w - 64.0).min(560.0);
            v.push((Hit::Less(i), rect(150.0, *y, 28.0, 28.0)));
            v.push((Hit::Slide(i), rect(182.0, *y, end - 36.0 - 182.0, 28.0)));
            v.push((Hit::More(i), rect(end - 32.0, *y, 28.0, 28.0)));
            *y += 38.0;
        };
        let wide = w > 480.0; // a narrow window puts two buttons on their own line
        let key = |v: &mut Vec<_>, y: &mut f32, i: usize| { v.push((Hit::Key(i), rect(130.0, *y, 220.0, 28.0))); *y += 38.0 };
        // a key with its switch and what it does, two beside each other
        let mut side = false;
        let mut rows = |v: &mut Vec<_>, y: &mut f32, i: usize| {
            let two = w >= 640.0;
            let kw = (w + 10.0) / if two { 2.0 } else { 1.0 };
            let l = if side { kw } else { 0.0 };
            v.push((Hit::Key(i), rect(l + 14.0, *y + 54.0, 200.0, 30.0)));
            if !self.s.text(KEYS[i].1).is_empty() && self.s.hotkey(i) != KEYS[i].3 { v.push((Hit::KeyBack(i), rect(l + 222.0, *y + 54.0, 96.0, 30.0))) }
            v.push((Hit::KeyOn(i), rect(l + kw - 80.0, *y + 6.0, 62.0, 40.0)));
            v.push((Hit::KeyRow(i), rect(l, *y, kw - 10.0, 94.0)));
            side = two && !side;
            if !side { *y += 104.0 }
        };
        // one of many as a list that opens: the pages stay short
        let pull = |v: &mut Vec<_>, y: &mut f32, c: usize| { v.push((Hit::Pull(c), rect(150.0, *y, (w - 150.0).min(240.0), 30.0))); *y += 38.0 };
        match x.sect {
            0 => for i in 0..2 { v.push((Hit::Note(i), rect(4.0, y + i as f32 * 20.0, w, 20.0))) },
            15 => {
                v.push((Hit::TrSee, rect(0.0, y, w, 118.0)));
                y += 130.0;
                v.push((Hit::TrPut, rect(0.0, y, 300.0, 32.0)));
                v.push((Hit::TrTongue, rect(310.0, y, 230.0, 32.0)));
                y += 46.0;
                picks(&mut v, &mut y, 22);
                nums(&mut v, &mut y, 35);
            }
            17 => match x.tab {
                0 => { for i in [24, 36] { picks(&mut v, &mut y, i) } nums(&mut v, &mut y, 53) }
                1 => {
                    v.push((Hit::Note(25), rect(4.0, y, w, 20.0)));
                    y += 30.0;
                    for i in 27..30 { pull(&mut v, &mut y, i) }
                    y += 10.0;
                    v.push((Hit::Note(26), rect(4.0, y, w, 20.0)));
                    y += 30.0;
                    for i in 30..36 { pull(&mut v, &mut y, i) }
                }
                3 => for i in [57, 58] { nums(&mut v, &mut y, i) },
                4 => nums(&mut v, &mut y, 56),
                5 => for i in (15..25).chain(29..33).chain([41]) { rows(&mut v, &mut y, i) },
                7 => { picks(&mut v, &mut y, 67); nums(&mut v, &mut y, 61); for i in [40, 39] { rows(&mut v, &mut y, i) } }
                6 => {
                    for i in [39, 40] { picks(&mut v, &mut y, i) }
                    nums(&mut v, &mut y, 59);
                    key(&mut v, &mut y, 34);
                    v.push((Hit::Note(27), rect(4.0, y + 4.0, w, 20.0)));
                }
                _ => {}
            },
            1 if x.tab == 0 => { v.push((Hit::OvTest, rect(130.0, y, 220.0, 28.0))); y += 40.0 }
            1 if x.tab == 2 => {
                let st = &STYLES[style_of(&self.s)];
                for i in st.picks { picks(&mut v, &mut y, if *i == 2 && self.s.text("ov_dir") == "col" { 16 } else { *i }) }
                if st.id == "rings" { key(&mut v, &mut y, 5) }
                if matches!(st.id, "rings" | "lines") { // which ones, in which order
                    let lines = st.id == "lines";
                    let plain = lines && matches!(self.s.text("ov_lnfps"), "top" | "bottom"); // then the FPS has no place among the lines
                    for i in if lines { 17..19 } else { 2..3 } { v.push((Hit::Note(i), rect(4.0, y, w, 20.0))); y += 20.0 }
                    y += 8.0;
                    let b = ((w - 92.0 - 72.0) / 2.0).min(230.0);
                    let l = if lines { self.s.lines() } else { self.s.rings() };
                    for (i, k) in l.iter().enumerate() {
                        let fps = lines && k.id == "FPS";
                        v.push((Hit::Ring(i), rect(0.0, y, 84.0, 34.0)));
                        if fps { v.push((Hit::Note(if plain { 20 } else { 19 }), rect(102.0, y + 7.0, b * 2.0 - 16.0, 20.0))) } else {
                            v.push((Hit::RingMid(i), rect(92.0, y, b - 6.0, 34.0)));
                            v.push((Hit::RingUnder(i), rect(92.0 + b, y, b - 6.0, 34.0)));
                        }
                        if i > 0 && !(plain && fps) { v.push((Hit::RingUp(i), rect(92.0 + b * 2.0, y, 30.0, 34.0))) }
                        if i + 1 < l.len() && !(plain && fps) { v.push((Hit::RingDown(i), rect(126.0 + b * 2.0, y, 30.0, 34.0))) }
                        y += 42.0;
                    }
                    y += 8.0;
                }
                for i in st.nums { nums(&mut v, &mut y, *i) }
                if !matches!(st.id, "rings" | "lines") {
                    v.push((Hit::Note(3), rect(4.0, y + 4.0, 330.0, 20.0)));
                    if w < 500.0 { y += 28.0 } // a small window: under the words
                    v.push((Hit::Tab2(1), rect(if w < 500.0 { 0.0 } else { 340.0 }, y, 150.0, 28.0)));
                    y += 38.0;
                }
                v.push((Hit::RingReset, rect(0.0, y + 4.0, 250.0, 28.0)));
            }
            1 if x.tab == 3 => {
                for i in [3, 1] { picks(&mut v, &mut y, i) }
                for i in [0, 1, 2, 3, 5] { nums(&mut v, &mut y, i) }
            }
            1 if x.tab == 5 => {
                key(&mut v, &mut y, 10);
                key(&mut v, &mut y, 11);
                v.push((Hit::Note(23), rect(4.0, y + 4.0, w, 20.0)));
                y += 34.0;
                let m = if w > 640.0 { 2 } else { 1 };
                let gw = (w + 10.0) / m as f32;
                let l = self.s.looks();
                for i in 0..l.len() {
                    let (l, t) = ((i % m) as f32 * gw, y + (i / m) as f32 * 88.0);
                    let b = (gw - 38.0 - 16.0) / 20.0; // three buttons in one row
                    v.push((Hit::LookOff(i), rect(l + gw - 44.0, t + 8.0, 26.0, 26.0)));
                    v.push((Hit::LookStyle(i), rect(l + 14.0, t + 40.0, b * 9.0, 30.0)));
                    v.push((Hit::LookPlace(i), rect(l + 22.0 + b * 9.0, t + 40.0, b * 6.5, 30.0)));
                    v.push((Hit::LookSize(i), rect(l + 30.0 + b * 15.5, t + 40.0, b * 4.5, 30.0)));
                    v.push((Hit::Look(i), rect(l, t, gw - 10.0, 80.0)));
                }
                v.push((Hit::LookAdd, rect(0.0, y + l.len().div_ceil(m) as f32 * 88.0 + 4.0, 170.0, 32.0)));
            }
            2 => {
                let b = ((w - 140.0) / 2.0).min(220.0);
                for i in 0..2 { v.push((Hit::Regain(i), rect(130.0 + i as f32 * (b + 10.0), y, b, 28.0))) }
                v.push((Hit::RegainNote, rect(130.0, y + 32.0, w - 130.0, 18.0)));
                y += 62.0;
                v.push((Hit::Smaller, rect(130.0, y, 30.0, 28.0)));
                v.push((Hit::Bigger, rect(212.0, y, 30.0, 28.0)));
                y += 42.0;
                v.push((Hit::Go(12), rect(0.0, y, 270.0, 30.0)));
                colours(&mut v, &mut y, 1);
            }
            3 => { v.push((Hit::Go(12), rect(0.0, y, 270.0, 30.0))); colours(&mut v, &mut y, crate::paint::CLOCK) }
            24 => { // first what, then which colour
                let part = x.part;
                v.push((Hit::Head("1.  WHAT DO YOU WANT TO COLOUR?"), rect(4.0, y, w, 20.0)));
                y += 28.0;
                let m = ((w / 200.0) as usize).clamp(2, 5);
                let sw = (w + 10.0) / m as f32;
                let l = crate::paint::parts(&self.s);
                for i in l.clone() { v.push((Hit::PaintPart(i), rect((i % m) as f32 * sw, y + (i / m) as f32 * 72.0, sw - 10.0, 62.0))) }
                y += l.end.div_ceil(m) as f32 * 72.0 + 12.0;
                if part == crate::paint::ALL && crate::dusk::there(&self.s) { grid(&mut v, &mut y, &["ag_seen"]); y += 10.0 }
                if part == crate::paint::EDGES { grid(&mut v, &mut y, &["borders"]); y += 10.0 } // on and off, right here
                let off = if part == crate::paint::EDGES { vec![] } else { crate::paint::hides(&self.s, part) };
                if !off.is_empty() {
                    v.push((Hit::Say("You do not see its colour yet. Switch this first:"), rect(4.0, y, w, 20.0)));
                    y += 28.0;
                    grid(&mut v, &mut y, &off);
                    y += 10.0;
                }
                v.push((Hit::Head("2.  WHICH COLOUR?"), rect(4.0, y, w, 20.0)));
                y += 28.0;
                let m = ((w / 150.0) as usize).clamp(2, 6);
                let sw = (w + 10.0) / m as f32;
                let first = [(part != crate::paint::ALL).then_some(crate::paint::LIKE), (part != crate::paint::GROUND).then_some(crate::paint::WALL), Some(crate::paint::OWN)];
                for (i, c) in first.into_iter().flatten().chain(0..THEMES.len()).enumerate() { v.push((Hit::Paint(c), rect((i % m) as f32 * sw, y + (i / m) as f32 * 58.0, sw - 10.0, 48.0))) }
                y += (first.iter().flatten().count() + THEMES.len()).div_ceil(m) as f32 * 58.0 + 6.0;
                if !x.painted.is_empty() { v.push((Hit::PaintBack, rect(0.0, y, 230.0, 30.0))); y += 42.0 }
            }
            12 => { // first where, then which one, as pictures
                let sw = (w + 10.0) / 3.0;
                v.push((Hit::Head("1.  WHERE?"), rect(4.0, y, w, 20.0)));
                y += 28.0;
                for i in 0..3 { v.push((Hit::Spot(i), rect(i as f32 * sw, y, sw - 10.0, 38.0))) }
                y += 54.0;
                v.push((Hit::Head("2.  WHICH ONE?"), rect(4.0, y, w, 20.0)));
                y += 28.0;
                let (_, c, light, clear, _) = SPOTS[x.spot];
                if x.spot == 0 && crate::skin::look(&self.s).is_some() { picks(&mut v, &mut y, 61) }
                let m = ((w / 150.0) as usize).clamp(3, 6);
                let sw = (w + 10.0) / m as f32;
                let l = PICKS[c].2.len();
                for j in 0..l { v.push((Hit::Choice(c, j), rect((j % m) as f32 * sw, y + (j / m) as f32 * 92.0, sw - 10.0, 82.0))) }
                y += l.div_ceil(m) as f32 * 92.0 + 8.0;
                v.push((Hit::Head("3.  HOW STRONG?"), rect(4.0, y, w, 20.0)));
                y += 30.0;
                nums(&mut v, &mut y, light);
                nums(&mut v, &mut y, clear);
                y += 6.0;
                grid(&mut v, &mut y, if x.spot == 0 { &["anim", "scene_mouse"] } else { std::slice::from_ref(&SPOTS[x.spot].4) });
                y += 10.0;
                v.push((Hit::Note(14), rect(4.0, y, w, 20.0)));
                y += 28.0;
                nums(&mut v, &mut y, 8);
                picks(&mut v, &mut y, 6);
            }
            4 => {
                v.push((Hit::Colours(crate::paint::BAR), rect(0.0, y, 270.0, 30.0)));
                y += 44.0;
                // Windows' own colour behind the icons goes only with that program: nothing is put into Windows by us
                if let Some(h) = self.s.on("bar_clear").then(|| unsafe { crate::bar::help() }).flatten() {
                    v.push((Hit::Say(h.0), rect(4.0, y, w, 20.0)));
                    if !h.1.is_empty() { v.push((Hit::Clearer, rect(0.0, y + 26.0, 230.0, 28.0))); y += 36.0 }
                    y += 30.0;
                }
                if self.s.on("bar_logo") { picks(&mut v, &mut y, LOGO); picks(&mut v, &mut y, 17) }
                if self.s.on("bar_wave") { picks(&mut v, &mut y, 51) }
                if self.s.on("bar_mini") { picks(&mut v, &mut y, 57); for (i, k) in [(52, "bar_mini_use"), (53, "bar_song"), (54, "bar_clock"), (55, "bar_mic")] { if self.s.on(k) { picks(&mut v, &mut y, i) } } }
                v.push((Hit::Head("WINDOWS' OWN TASKBAR"), rect(4.0, y, w, 20.0)));
                y += 28.0;
                for i in 0..BAR_WIN { picks(&mut v, &mut y, PICKS.len() + i) }
                v.push((Hit::WinBack, rect(0.0, y, 230.0, 28.0)));
                y += 42.0;
            }
            11 => {
                picks(&mut v, &mut y, 9);
                if self.s.text("snd") == "mine" {
                    let long = (w - 14.0).min(760.0);
                    v.push((Hit::CutPick, rect(0.0, y, 170.0, 28.0)));
                    if self.cut.is_some() { v.push((Hit::CutHear, rect(180.0, y, 100.0, 28.0))) }
                    v.push((Hit::CutNote, rect(if self.cut.is_some() { 294.0 } else { 184.0 }, y, w - 300.0, 28.0)));
                    y += 38.0;
                    if self.cut.is_some() {
                        v.push((Hit::CutAll, rect(0.0, y, long, 44.0)));
                        v.push((Hit::CutOne, rect(0.0, y + 54.0, long, 110.0)));
                        v.push((Hit::CutHow, rect(4.0, y + 170.0, w, 20.0)));
                        y += 206.0;
                    }
                }
                nums(&mut v, &mut y, 22);
                y += 10.0;
            }
            7 => for i in [16, 17] { nums(&mut v, &mut y, i) },
            8 => nums(&mut v, &mut y, 18),
            9 => {
                for i in [7, 8] { picks(&mut v, &mut y, i) }
                nums(&mut v, &mut y, 19);
                y += 4.0;
                v.push((Hit::Go(12), rect(0.0, y, 270.0, 30.0)));
                colours(&mut v, &mut y, 5);
            }
            14 => {
                v.push((Hit::Go(PANEL), rect(0.0, y, 230.0, 32.0)));
                y += 46.0;
                if !self.s.on("panel") && self.s.on("pages") && self.s.on("k_apps") { key(&mut v, &mut y, 2) }
                for (i, s) in [7, 8, 10].into_iter().enumerate() { v.push((Hit::Go(s), if wide { rect(i as f32 * (w / 3.0), y + 6.0, w / 3.0 - 8.0, 28.0) } else { rect(0.0, y + 6.0 + i as f32 * 36.0, 230.0, 28.0) })) }
            }
            13 => { let all = crate::news::versions(); let line = all.iter().position(|x| crate::news::beta(x.0)); for (n, (_, l)) in all.into_iter().enumerate() {
                if line == Some(n) { v.push((Hit::NewsLine, rect(4.0, y, w - 8.0, 30.0))); y += 44.0 }
                v.push((Hit::NewsHead(n), rect(4.0, y, w, 26.0)));
                y += 32.0;
                for i in l { v.push((Hit::News(i), rect(0.0, y, w, 54.0))); y += 60.0 }
                y += 10.0;
            } }
            GUIDE => for (i, a) in crate::guide::TOPICS.iter().enumerate() {
                if !a.group.is_empty() { if i > 0 { y += 12.0 } v.push((Hit::Head(a.group), rect(4.0, y, w, 20.0))); y += 28.0 }
                let mut high = 54.0;
                if x.topic == i {
                    high += self.guide_lines(a).iter().map(|s| unsafe { self.g.para_height(s, 13.5, false, crate::ar::on(), w - 92.0) } + 10.0).sum::<f32>() + 8.0;
                    if a.to.is_some() { v.push((Hit::GuideGo(i), rect(56.0, y + high, 150.0, 30.0))); high += 44.0 }
                }
                v.push((Hit::Guide(i), rect(0.0, y, w, high)));
                y += high + 6.0;
            },
            22 => {
                v.push((Hit::ThanksTop, rect(0.0, y, w, 104.0)));
                y += 116.0;
                let all = crate::thanks::NAMES.len();
                let n = if w >= 540.0 && all % 3 != 1 { 3 } else { 2 }; // never one alone in the last row
                let q = (w + 10.0) / n as f32;
                for i in 0..all { v.push((Hit::Thanks(i), rect((i % n) as f32 * q, y + (i / n) as f32 * 72.0, q - 10.0, 62.0))) }
                y += all.div_ceil(n) as f32 * 72.0;
                v.push((Hit::Thanks(all), rect(0.0, y, w, 62.0)));
                y += 84.0;
                v.push((Hit::Head("THEY HELPED TOO"), rect(4.0, y, w, 20.0)));
                v.push((Hit::Say("They tried Duskayde and gave ideas or repairs"), rect(4.0, y + 22.0, w, 20.0)));
                y += 52.0;
                for i in 0..crate::thanks::HELPED.len() { v.push((Hit::Thanks(all + 1 + i), rect((i % n) as f32 * q, y + (i / n) as f32 * 72.0, q - 10.0, 62.0))) }
                y += crate::thanks::HELPED.len().div_ceil(n) as f32 * 72.0;
            }
            16 => { // every key Duskayde has, in one place
                v.push((Hit::Deck, rect(0.0, y, 230.0, 30.0)));
                v.push((Hit::DeckNote, if w > 560.0 { rect(242.0, y, w - 242.0, 30.0) } else { rect(4.0, y + 34.0, w, 18.0) }));
                y += if w > 560.0 { 44.0 } else { 64.0 };
                for i in (0..KEYS.len()).filter(|i| !KEYS[*i].0.is_empty()) { rows(&mut v, &mut y, i) }
            }
            5 => {
                if extra::button(&self.s).is_some() { v.push((Hit::Extra, rect(130.0, y, 112.0, 28.0))); y += 38.0 }
                v.push((Hit::Recap, rect(130.0, y, 220.0, 28.0)));
                y += 42.0;
            }
            6 => {
                picks(&mut v, &mut y, 62);
                if self.s.on("zoom") { for i in [37, 38] { picks(&mut v, &mut y, i) } }
                if crate::selfup::on() { v.push((Hit::Update, rect(130.0, y, 220.0, 28.0))); y += 40.0 }
                v.push((Hit::HelloAgain, rect(130.0, y, 220.0, 28.0)));
                y += 40.0;
                for i in 0..3 { v.push((Hit::Backup(i), if w > 560.0 { rect(130.0 + i as f32 * 142.0, y, 134.0, 28.0) } else { rect(i as f32 * (w / 3.0), y + 26.0, w / 3.0 - 8.0, 28.0) })) }
                if w <= 560.0 { y += 26.0 }
                y += 32.0;
                v.push((Hit::BackupNote, rect(if w > 560.0 { 130.0 } else { 4.0 }, y, w - if w > 560.0 { 130.0 } else { 4.0 }, 18.0)));
                y += 32.0;
            }
            _ => {}
        }
        if !last.is_empty() { grid(&mut v, &mut y, last); y += 12.0 }
        if x.sect == 11 { for i in [10, 11, 12] { picks(&mut v, &mut y, i) } }
        if let Some(more) = more {
            v.push((Hit::Fold, rect(0.0, y + 4.0, w, 34.0)));
            y += 52.0;
            if open {
                if x.sect == 21 { grid(&mut v, &mut y, &parts(self.suit(), crate::mix::wall(&self.s), true)); y += 8.0 }
                grid(&mut v, &mut y, more);
                y += if more.is_empty() { 0.0 } else { 12.0 };
                match (x.sect, x.tab) {
                    (2, _) => { for i in [23, 24, 25] { nums(&mut v, &mut y, i) } for i in [2, 1, 4] { key(&mut v, &mut y, i) } }
                    (3, _) => key(&mut v, &mut y, 3),
                    (23, _) => if self.s.on("k_mix") { key(&mut v, &mut y, 38) },
                    (4, _) => {
                        for i in 10..16 { nums(&mut v, &mut y, i) }
                        if self.s.on("k_clear") { key(&mut v, &mut y, 37) }
                    }
                    (5, _) => if self.s.on("k_recap") { key(&mut v, &mut y, 9) },
                    (6, _) => if self.s.on("k_save") { key(&mut v, &mut y, 12) },
                    (9, _) => {
                        for i in [20, 60] { nums(&mut v, &mut y, i) }
                        v.push((Hit::Note(6), rect(4.0, y + 8.0, w, 20.0)));
                        y += 38.0;
                        for i in BAR_WIN..WIN.len() { picks(&mut v, &mut y, PICKS.len() + i) }
                        v.push((Hit::WinBack, rect(0.0, y + 4.0, 230.0, 28.0)));
                    }
                    (15, _) => {
                        picks(&mut v, &mut y, 23);
                        for i in [36, 37] { nums(&mut v, &mut y, i) }
                        v.push((Hit::Colours(crate::paint::TR), rect(0.0, y, 270.0, 30.0)));
                        y += 44.0;
                        v.push((Hit::Note(22), rect(4.0, y, w, 20.0)));
                        y += 28.0;
                        for i in 38..41 { nums(&mut v, &mut y, i) }
                        for i in [6, 14, 7, 8] { key(&mut v, &mut y, i) }
                        v.push((Hit::TrReset, rect(0.0, y + 4.0, 230.0, 28.0)));
                    }
                    (17, 0) => {
                        picks(&mut v, &mut y, 26);
                        v.push((Hit::Colours(crate::paint::NOTCH), rect(0.0, y, 270.0, 30.0)));
                        y += 44.0;
                        for i in 54..56 { nums(&mut v, &mut y, i) }
                    }
                    (18, _) => for (o, i) in [("k_mic", 25), ("k_micv", 33), ("k_micn", 26), ("k_micx", 27)] { if self.s.on(o) { key(&mut v, &mut y, i) } },
                    (20, _) => for i in [35, 36] { key(&mut v, &mut y, i) },
                    (24, _) => match x.part {
                        crate::paint::ALL => grid(&mut v, &mut y, &["tint"]),
                        crate::paint::EDGES => { v.push((Hit::BdLess, rect(130.0, y, 30.0, 28.0))); v.push((Hit::BdMore, rect(212.0, y, 30.0, 28.0))) }
                        i => {
                            v.push((Hit::Note(4), rect(4.0, y, w, 20.0)));
                            y += 28.0;
                            match i {
                                crate::paint::BAR => pieces(&mut v, &mut y, OV_COLOURS, 3), crate::paint::NOTCH => pieces(&mut v, &mut y, NT_COLOURS, 4), crate::paint::TR => pieces(&mut v, &mut y, TR_COLOURS, 3),
                                _ => { pieces(&mut v, &mut y, 0, OV_COLOURS); v.push((Hit::ColourReset, rect(0.0, y, 180.0, 28.0))) }
                            }
                        }
                    },
                    (1, 0) => { key(&mut v, &mut y, 0); key(&mut v, &mut y, 13); y += 8.0 }
                    _ => {}
                }
            }
        }
        if (x.sect, x.tab) == (1, 0) { // the programs it stays away from
            v.push((Hit::Note(8), rect(4.0, y, 200.0, 32.0)));
            v.push((Hit::Pick, rect(w - 170.0, y, 170.0, 32.0)));
            y += 36.0;
            let m = if w > 560.0 { 2 } else { 1 };
            let bw = (w + 8.0) / m as f32;
            let mut part = |v: &mut Vec<_>, note: usize, none: Option<usize>, want: &dyn Fn(&Prog) -> bool| {
                let l: Vec<usize> = (0..x.progs.len()).filter(|i| want(&x.progs[*i])).collect();
                if l.is_empty() && none.is_none() { return; }
                v.push((Hit::Note(note), rect(4.0, y, w, 20.0)));
                y += 27.0;
                if let Some(n) = none.filter(|_| l.is_empty()) { v.push((Hit::Note(n), rect(4.0, y, w, 20.0))); y += 26.0 }
                for (n, i) in l.iter().enumerate() { v.push((Hit::Block(*i), rect((n % m) as f32 * bw, y + (n / m) as f32 * 52.0, bw - 8.0, 46.0))) }
                y += l.len().div_ceil(m) as f32 * 52.0 + 12.0;
            };
            part(&mut v, 9, Some(10), &|q| q.runs && !self.prog_off(q));
            part(&mut v, 11, Some(13), &|q| self.prog_off(q));
            if self.s.on("ov_all") { part(&mut v, 12, None, &|q| !q.runs && !self.prog_off(q)) }
        }
        v
    }

    unsafe fn set_chrome(&self) {
        let Some(x) = &self.set else { return };
        let (w, h, t) = (x.w, x.ht, self.t);
        self.g.flip.set(crate::ar::on());
        self.g.paint(&x.chrome, w, h, x.k, |p| {
            p.gradient(rect(0.0, 0.0, w, 2.0), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
            p.stroke(rect(0.0, 0.0, w, h), 12.0, WHITE.a(0.1), 1.0);
            p.text("DUSKAYDE", rect(18.0, 8.0, 130.0, 32.0), 16.0, true, t.red, Al::L);
            if x.step.is_none() { p.text(SECTS[x.sect].title, rect(SIDE, 8.0, 300.0, 32.0), 17.0, true, t.text, Al::L) }
            if x.ask() { p.icon('\u{E897}', rect(w - 80.0, 8.0, 32.0, 30.0), 16.0, if x.hit == Hit::Ask { t.red } else { t.dim }) }
            p.icon('\u{E8BB}', rect(w - 44.0, 8.0, 34.0, 30.0), 12.0, if x.hit == Hit::Close { t.red } else { t.dim });
            if let Some(n) = x.step { return self.hello_chrome(p, x, n); }
            let (names, now) = x.names();
            for (i, r) in x.tabs().enumerate() {
                let (me, hot) = (i == now, x.hit == Hit::Tab2(i));
                p.fill(r, 8.0, if me { t.red.a(0.22) } else { WHITE.a(if hot { 0.09 } else { 0.04 }) });
                if me { p.fill(rect(r.l + 12.0, r.b - 3.0, r.r - r.l - 24.0, 2.0), 1.0, t.red) }
                p.text(names[i], r, if r.r - r.l < 98.0 { 11.0 } else { 12.0 }, true, if me || hot { t.text } else { t.dim }, Al::C);
            }
            for (y, high, what) in x.side() {
                let i = match what { Ok(i) => i, Err(name) => { p.text(name, rect(18.0, y, SIDE - 50.0, high), 10.5, true, t.red.a(0.85), Al::L); continue } };
                let (name, glyph, to) = NAV.get(i).map_or(("SUPPORT", crate::support::GLYPH, Hit::Support), |n| (n.name, n.glyph, Hit::Sect(n.pages[0].0)));
                let (me, hot) = (i == nav_of(x.sect), x.hit == to);
                if me || hot { p.fill(rect(8.0, y, SIDE - 30.0, high - 4.0), 9.0, if me { t.red.a(0.2) } else { WHITE.a(0.06) }) }
                if me { p.fill(rect(8.0, y + (high - 4.0) / 2.0 - (ROW - 26.0) / 2.0, 3.0, ROW - 26.0), 1.5, t.red) }
                let c = if me || hot { t.text } else { t.dim };
                p.icon(glyph, rect(16.0, y, 28.0, high - 4.0), 16.0, if me { t.red } else { c });
                p.text(name, rect(50.0, y, SIDE - 70.0, high - 4.0), 13.0, true, c, Al::L);
            }
        });
        self.g.flip.set(false);
    }

    unsafe fn set_opts(&self) {
        let Some(x) = &self.set else { return };
        let (c, t) = (self.controls(), self.t);
        let h = c.iter().map(|c| c.1.b).fold(0.0, f32::max) + 10.0;
        let looks = self.s.looks();
        self.g.flip.set(crate::ar::on());
        self.g.paint(&x.opts, x.w - x.from() - 16.0, h, x.k, |p| {
            if let Some(n) = x.step { for (hit, r) in &c { self.hello_draw(p, x, n, *hit, *r) } return; }
            let rings = match (x.sect, x.tab, STYLES[style_of(&self.s)].id) { (1, 2, "rings") => self.s.rings(), (1, 2, "lines") => self.s.lines(), _ => vec![] };
            let colour = |s: &str| u32::from_str_radix(s, 16).ok().map(hex);
            let main = crate::overlay::own_colour(&self.s).unwrap_or(self.tt[crate::panel::OVERLAY].red);
            let mut l: Vec<_> = c.iter().collect();
            l.sort_by_key(|c| (matches!(c.0, Hit::Auto(_)), !matches!(c.0, Hit::KeyRow(_) | Hit::Look(_) | Hit::Guide(_)))); // a button on a card comes over it
            for (hit, r) in l {
                let hot = *hit == x.hit || (*hit == x.down && matches!(hit, Hit::Slide(_)));
                let button = |s: &str, on: bool| { p.fill(*r, 7.0, if hot || on { t.red } else { WHITE.a(0.09) }); p.text(s, *r, 12.5, true, t.text, Al::C) };
                match *hit {
                    Hit::NewsHead(n) => {
                        let v = crate::news::versions()[n].0;
                        let name = crate::news::title(v);
                        p.text(&name, *r, 15.0, true, if n == 0 { t.red } else { t.steel }, Al::L);
                        let w = p.g().width(&name, 15.0, true) + 16.0;
                        p.text(&crate::news::day(v), rect(r.l + w, r.t + 1.0, 200.0, r.b - r.t), 13.0, false, t.dim, Al::L); // the day it came
                    }
                    Hit::NewsLine => { // from here on down it was not official yet
                        let s = "THE BETA  \u{b7}  BEFORE 1.0";
                        let (w, m, y) = (p.g().width(s, 12.5, true) / 2.0 + 16.0, (r.l + r.r) / 2.0, (r.t + r.b) / 2.0);
                        p.gradient(Rect { l: r.l, t: y - 0.8, r: m - w, b: y + 0.8 }, 0.0, (r.l, 0.0), (m - w, 0.0), &[(0.0, t.steel.a(0.0)), (1.0, t.steel)]);
                        p.gradient(Rect { l: m + w, t: y - 0.8, r: r.r, b: y + 0.8 }, 0.0, (m + w, 0.0), (r.r, 0.0), &[(0.0, t.steel), (1.0, t.steel.a(0.0))]);
                        p.text(s, *r, 12.5, true, t.steel, Al::C);
                    }
                    Hit::ThanksTop => {
                        p.fill(*r, 14.0, WHITE.a(0.05));
                        p.gradient(*r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(0.42)), (0.6, t.red.a(0.08)), (1.0, t.steel.a(0.22))]);
                        p.stroke(*r, 14.0, t.red.a(0.6), 1.2);
                        p.icon('\u{EB52}', rect(r.l + 14.0, r.t, 70.0, r.b - r.t), 38.0, WHITE);
                        p.text("THANK YOU", rect(r.l + 96.0, r.t + 24.0, r.r - r.l - 110.0, 32.0), 25.0, true, t.text, Al::L);
                        p.text("To my friends. Your ideas made Duskayde better", rect(r.l + 96.0, r.t + 57.0, r.r - r.l - 110.0, 20.0), 13.0, false, t.dim, Al::L);
                    }
                    Hit::Thanks(i) => {
                        let last = i == crate::thanks::NAMES.len();
                        let name = crate::thanks::name(i);
                        let s = rect(r.l + 11.0, r.t + 11.0, 40.0, 40.0);
                        p.fill(*r, 12.0, WHITE.a(if hot { 0.1 } else { 0.05 }));
                        if last { p.gradient(*r, 12.0, (r.l, r.t), (r.r, r.t), &[(0.0, t.red.a(0.26)), (1.0, t.steel.a(0.10))]) }
                        p.stroke(*r, 12.0, if hot { t.red.a(0.9) } else { WHITE.a(0.09) }, 1.0);
                        p.gradient(s, 11.0, (s.l, s.t), (s.r, s.b), &[(0.0, t.red), (1.0, t.red.a(0.35))]);
                        if last || hot { p.icon('\u{EB52}', s, 18.0, WHITE) } else { p.text(&crate::thanks::first(name), s, 19.0, true, WHITE, Al::C) }
                        p.text(name, rect(s.r + 13.0, r.t, r.r - s.r - 20.0, r.b - r.t), 15.0, true, t.text, Al::L);
                    }
                    Hit::News(i) => {
                        let (_, sign, name, what, to) = crate::news::ITEMS[i];
                        let hot = hot && to.is_some();
                        p.fill(*r, 10.0, WHITE.a(if hot { 0.1 } else { 0.05 }));
                        if hot { p.stroke(*r, 10.0, t.red.a(0.8), 1.0) }
                        p.icon(sign, rect(r.l + 8.0, r.t, 40.0, 54.0), 19.0, t.red);
                        p.text(name, rect(r.l + 56.0, r.t + 7.0, r.r - r.l - 96.0, 20.0), 13.5, true, t.text, Al::L);
                        p.text(what, rect(r.l + 56.0, r.t + 27.0, r.r - r.l - 96.0, 18.0), 12.0, false, t.dim, Al::L);
                        if to.is_some() { p.icon('\u{E76C}', rect(r.r - 36.0, r.t, 28.0, 54.0), 11.0, if hot { t.red } else { t.dim }) }
                    }
                    Hit::Guide(i) => {
                        let a = &crate::guide::TOPICS[i];
                        let (open, ar) = (x.topic == i, crate::ar::on());
                        p.fill(*r, 10.0, WHITE.a(if hot { 0.1 } else { 0.05 }));
                        if open || hot { p.stroke(*r, 10.0, t.red.a(if open { 0.55 } else { 0.8 }), 1.0) }
                        p.icon(a.sign, rect(r.l + 8.0, r.t, 40.0, 54.0), 19.0, t.red);
                        p.text(a.name, rect(r.l + 56.0, r.t + 7.0, r.r - r.l - 96.0, 20.0), 13.5, true, t.text, Al::L);
                        p.text(if ar { a.what.1 } else { a.what.0 }, rect(r.l + 56.0, r.t + 27.0, r.r - r.l - 96.0, 18.0), 12.5, false, t.dim, Al::L);
                        p.icon(if open { '\u{E70E}' } else { '\u{E70D}' }, rect(r.r - 36.0, r.t, 28.0, 54.0), 11.0, if hot { t.red } else { t.dim });
                        let (mut y, wide) = (r.t + 58.0, r.r - r.l - 92.0);
                        if open { for s in self.guide_lines(a) {
                            let high = self.g.para_height(&s, 13.5, false, ar, wide);
                            p.fill(rect(r.l + 60.0, y + 6.0, 5.0, 5.0), 2.5, t.red);
                            p.para(&s, rect(r.l + 76.0, y, wide, high + 2.0), 13.5, false, t.text, ar);
                            y += high + 10.0;
                        } }
                    }
                    Hit::GuideGo(_) => button("TAKE ME THERE  \u{203A}", false),
                    Hit::Go(_) if r.r - r.l < 60.0 => {
                        p.fill(*r, 10.0, if hot { t.red } else { WHITE.a(0.045) });
                        p.icon('\u{E713}', *r, 15.0, if hot { WHITE } else { t.dim });
                    }
                    Hit::Go(i) => button(&match i {
                        GUIDE => "NEW HERE? THE GUIDE EXPLAINS EVERYTHING  \u{203A}".into(),
                        12 => "CHANGE THE BACKGROUND  \u{203A}".to_string(), PANEL => "OPEN IT NOW  \u{203A}".into(),
                        21 => format!("THEME: {}   \u{b7}   CHANGE THE LOOK  \u{203A}", crate::themes::name(self.suit())),
                        _ => format!("{} SETTINGS  \u{203A}", SECTS[i].name),
                    }, false),
                    Hit::Colours(_) => button("CHANGE THE COLOURS  \u{203A}", false),
                    Hit::PaintBack => button("\u{2039}  TAKE IT BACK", false),
                    Hit::PaintPart(i) => self.paint_part(p, i, *r, i == x.part, hot),
                    Hit::Paint(i) => self.paint_choice(p, x.part, i, *r, hot),
                    Hit::Head(s) => p.text(s, *r, 12.5, true, t.steel, Al::L),
                    Hit::Say(s) => p.text(s, *r, 12.5, false, t.dim, Al::L),
                    Hit::Fold => {
                        let open = x.open.contains(&x.page());
                        p.fill(*r, 9.0, WHITE.a(if hot { 0.10 } else { 0.03 }));
                        p.stroke(*r, 9.0, if hot { t.red.a(0.8) } else { WHITE.a(0.12) }, 1.0);
                        let s = if open { "FEWER OPTIONS" } else { "MORE OPTIONS" };
                        p.text(s, *r, 12.5, true, if hot { t.text } else { t.dim }, Al::C);
                        let e = (r.l + r.r) / 2.0 + self.g.width(s, 12.5, true) / 2.0 + 10.0;
                        p.icon(if open { '\u{E70E}' } else { '\u{E70D}' }, rect(e, r.t, 16.0, r.b - r.t), 9.0, if hot { t.text } else { t.dim });
                    }
                    Hit::Pull(c) => {
                        let (key, name, l) = PICKS[c];
                        let now = crate::notch::usual(key, self.s.text(key));
                        p.text(name, rect(4.0, r.t, 144.0, 30.0), 13.5, true, t.text, Al::L);
                        p.fill(*r, 7.0, if hot { t.red } else { WHITE.a(0.09) });
                        p.text(l.iter().find(|o| o.0 == now).unwrap_or(&l[0]).1, rect(r.l + 12.0, r.t, 190.0, 30.0), 12.5, true, t.text, Al::L);
                        p.icon('\u{E70D}', rect(r.r - 28.0, r.t, 18.0, 30.0), 9.0, t.text);
                    }
                    Hit::Mix(i, 98) => p.text(crate::mix::PIECES[i].name, *r, 13.5, true, t.text, Al::L),
                    Hit::Mix(i, j) => { let now = crate::mix::now(&self.s, i); 
                        let on = if j == 99 { now.is_none() } else { now == Some(j) };
                        p.fill(*r, 9.0, if on { t.red.a(0.22) } else { WHITE.a(if hot { 0.11 } else { 0.05 }) });
                        let b = rect(r.l + 4.0, r.t + 4.0, r.r - r.l - 8.0, r.b - r.t - 27.0);
                        if j == 99 { p.icon('\u{E711}', b, 20.0, if on { t.text } else { t.dim }) }
                        else if let Some(q) = x.samples.iter().find(|q| (q.i, q.suit) == (i, j) && q.w > 0.0) {
                            let z = ((b.r - b.l) / (q.w / x.k)).min((b.b - b.t) / (q.h / x.k)); // whole, in the middle
                            let (w, h) = (q.w / x.k * z, q.h / x.k * z);
                            p.image(&q.pic, rect((b.l + b.r - w) / 2.0, (b.t + b.b - h) / 2.0, w, h), 1.0)
                        }
                        p.stroke(*r, 9.0, if on { t.red } else if hot { t.red.a(0.7) } else { WHITE.a(0.10) }, if on { 2.0 } else { 1.0 });
                        p.text(if j == 99 { "OFF" } else { crate::mix::says(i, j) }, rect(r.l + 2.0, r.b - 23.0, r.r - r.l - 4.0, 20.0), if r.r - r.l < 100.0 { 10.5 } else { 11.5 }, true, if on || hot { t.text } else { t.dim }, Al::C)
                    }
                    Hit::MixBack => button("ALL OUT OF MY THEME AGAIN", false),
                    Hit::Spot(i) => button(SPOTS[i].0, i == x.spot),
                    Hit::Card(i) => {
                        let me = i == self.suit();
                        p.fill(*r, 12.0, if me { t.red.a(0.16) } else { WHITE.a(if hot { 0.10 } else { 0.045 }) });
                        { let b = rect(r.l + 10.0, r.t + 10.0, r.r - r.l - 20.0, r.b - r.t - 66.0); p.straight(b, || crate::themes::art(p, i, b, t, &x.arts, me)) }
                        p.stroke(*r, 12.0, if me { t.red } else if hot { t.red.a(0.7) } else { WHITE.a(0.1) }, if me { 2.0 } else { 1.0 });
                        p.text(crate::themes::name(i), rect(r.l + 14.0, r.b - 50.0, 200.0, 22.0), 15.5, true, t.text, Al::L);
                        p.text(crate::themes::say(i), rect(r.l + 14.0, r.b - 28.0, r.r - r.l - 110.0, 18.0), 11.5, false, t.dim, Al::L);
                        let b = rect(r.r - 90.0, r.b - 43.0, 76.0, 26.0);
                        p.fill(b, 13.0, if me || hot { t.red } else { WHITE.a(0.12) });
                        p.text(if me { "ON NOW" } else { "USE IT" }, b, 11.5, true, t.text, Al::C);
                    }
                    Hit::Choice(c @ (5 | 13 | 14), j) => {
                        let (key, _, l) = PICKS[c];
                        let now = self.s.text(key);
                        let on = l.iter().position(|o| o.0 == now).or(now.is_empty().then_some(0)) == Some(j) && !(c == 5 && crate::skin::own(&self.s));
                        let b = rect(r.l, r.t, r.r - r.l, r.b - r.t - 22.0);
                        p.straight(b, || crate::themes::scene(p, l[j].0, b, t));
                        p.stroke(b, 8.0, if on { t.red } else if hot { WHITE.a(0.6) } else { WHITE.a(0.12) }, if on { 2.5 } else { 1.0 });
                        p.text(l[j].1, rect(r.l, r.b - 19.0, r.r - r.l, 18.0), 10.5, true, if on { t.red } else if hot { t.text } else { t.dim }, Al::C);
                    }
                    Hit::Note(i) => if i == 8 { p.text(NOTES[i], *r, 14.5, true, t.text, Al::L) } else if matches!(i, 9 | 11 | 12) { p.text(NOTES[i], *r, 12.5, true, t.steel, Al::L) } else { p.text(NOTES[i], *r, 12.5, false, t.dim, Al::L) },
                    Hit::Choice(c, j) if c >= PICKS.len() => {
                        let i = c - PICKS.len();
                        if j == 0 { p.text(WIN[i].name, rect(4.0, r.t, 144.0, 28.0), 13.5, true, t.text, Al::L) }
                        button(WIN[i].l[j].1, win_now(i, self.testing) == j);
                    }
                    Hit::Clearer => button(crate::bar::help().map_or("", |h| h.1), false),
                    Hit::WinBack => button("AS BEFORE DUSKAYDE", false),
                    Hit::CutPick => button(if self.cut.is_some() { "ANOTHER SOUND" } else { "CHOOSE A SOUND" }, false),
                    Hit::CutHear => button("PLAY IT", false),
                    Hit::CutNote => p.text(&if !self.cut_note.is_empty() { self.cut_note.to_string() } else { self.cut.as_ref().map_or("A sound or video of yours. Then you cut out the piece".into(), |c| c.says()) }, *r, 12.5, false, t.dim, Al::L),
                    Hit::CutAll | Hit::CutOne => if let Some(c) = &self.cut { c.draw(p, *r, *hit == Hit::CutAll, t) },
                    Hit::CutHow => p.text("Above: the whole sound, click where it is. Below: pull the white ends. You hear it when you let go.", *r, 12.5, false, t.dim, Al::L),
                    Hit::Choice(SHAPE, j) => { // a small screen with this taskbar
                        let on = PICKS[SHAPE].2[j].0 == self.s.text("bar_shape");
                        p.fill(*r, 10.0, if on { t.red.a(0.16) } else { WHITE.a(if hot { 0.10 } else { 0.045 }) });
                        let b = rect(r.l + 10.0, r.t + 10.0, r.r - r.l - 20.0, 48.0);
                        p.gradient(b, 5.0, (b.l, b.t), (b.r, b.b), &[(0.0, t.steel.a(0.35)), (1.0, t.red.a(0.35))]);
                        let (wide, dark) = (b.r - b.l, t.bg.a(0.9));
                        let bar = |x: f32, w: f32, y: f32, h: f32, round: f32| { p.fill(rect(x, y, w, h), round, dark); if round > 0.0 { p.stroke(rect(x, y, w, h), round, t.red, 1.2) } else { p.fill(rect(x, y, w, 1.4), 0.0, t.red) } };
                        let y = b.b - 17.0;
                        match j { 0 => { bar(b.l + 5.0, wide * 0.24, y, 13.0, 4.0); bar(b.l + wide * 0.35, wide * 0.3, y, 13.0, 4.0); bar(b.r - wide * 0.18 - 5.0, wide * 0.18, y, 13.0, 4.0) } 1 => bar(b.l, wide, b.b - 14.0, 14.0, 0.0), _ => bar(b.l + 5.0, wide - 10.0, y, 13.0, 4.0) }
                        let m = if j == 1 { b.b - 7.0 } else { b.b - 10.5 };
                        for i in 0..5 { p.fill(rect(b.l + wide / 2.0 - 27.0 + i as f32 * 11.0, m - 3.0, 6.0, 6.0), 2.0, [t.text, t.steel, t.red, t.steel, t.text][i]) }
                        for x in [b.l + 12.0, b.l + 26.0, b.r - 24.0] { p.fill(rect(x, m - 1.0, 9.0, 2.0), 1.0, t.dim) }
                        p.stroke(*r, 10.0, if on { t.red } else if hot { t.red.a(0.7) } else { WHITE.a(0.1) }, if on { 2.0 } else { 1.0 });
                        p.text(PICKS[SHAPE].2[j].1, rect(r.l, r.b - 25.0, r.r - r.l, 18.0), 12.0, true, if on || hot { t.text } else { t.dim }, Al::C);
                    }
                    Hit::Choice(c, j) => {
                        let (key, name, l) = PICKS[c];
                        let now = crate::notch::usual(key, self.s.text(key));
                        let on = l.iter().position(|o| o.0 == now).or(now.is_empty().then_some(0)) == Some(j);
                        if j == 0 { p.text(name, rect(4.0, r.t, 144.0, 28.0), 13.5, true, t.text, Al::L) }
                        if c == LOGO {
                            p.fill(*r, 8.0, if on { t.red.a(0.22) } else { WHITE.a(if hot { 0.12 } else { 0.05 }) });
                            if on { p.stroke(*r, 8.0, t.red, 1.5) }
                            let (x, y, s) = ((r.l + r.r) / 2.0 - 16.0, r.t + 7.0, 32.0);
                            if l[j].0 == "pic" { p.icon('\u{EB9F}', rect(x, y, s, s), 24.0, t.steel) } else {
                                let f: Vec<Vec<[f32; 2]>> = crate::logo::shape(l[j].0).iter().map(|f| f.iter().map(|q| [x + q[0] * s, y + q[1] * s]).collect()).collect();
                                let (a, b, g) = crate::logo::shades(l[j].0, t.steel, t.red, (x, y), s);
                                p.straight(*r, || p.polys(&f, a, b, &g));
                            }
                            p.text(l[j].1, rect(r.l, r.b - 20.0, r.r - r.l, 16.0), 10.5, true, if on { t.text } else { t.dim }, Al::C);
                            continue;
                        }
                        if c != 4 { button(l[j].1, on); continue; }
                        p.fill(*r, 7.0, WHITE.a(if hot { 0.14 } else { 0.06 }));
                        if on { p.stroke(*r, 7.0, t.text, 1.5) }
                        p.text(l[j].1, *r, 12.0, true, colour(l[j].0).unwrap_or(t.red), Al::C);
                    }
                    Hit::Less(_) => button("\u{2212}", false),
                    Hit::More(i) => {
                        button("+", false);
                        p.text(&format!("{} {}", self.s.num(NUMS[i].0, NUMS[i].5), NUMS[i].6), rect(r.r + 8.0, r.t, 70.0, 28.0), 13.5, true, t.steel, Al::L);
                    }
                    Hit::Slide(i) => {
                        let n = &NUMS[i];
                        p.text(n.1, rect(4.0, r.t, 144.0, 28.0), 13.5, true, t.text, Al::L);
                        let (l, wide) = (r.l + 8.0, r.r - r.l - 16.0);
                        let at = (self.s.num(n.0, n.5) - n.2) / (n.3 - n.2) * wide;
                        p.fill(rect(l, r.t + 12.0, wide, 4.0), 2.0, WHITE.a(0.14));
                        p.fill(rect(l, r.t + 12.0, at, 4.0), 2.0, t.red);
                        let d = if hot { 16.0 } else { 13.0 };
                        p.fill(rect(l + at - d / 2.0, r.t + 14.0 - d / 2.0, d, d), d / 2.0, WHITE);
                    }
                    Hit::Ring(i) => { let k = &rings[i]; p.fill(*r, 8.0, if k.on { t.red.a(if hot { 0.8 } else { 0.55 }) } else { WHITE.a(if hot { 0.14 } else { 0.06 }) }); p.text(&format!("{}  {}", if k.on { '\u{2713}' } else { '\u{00d7}' }, k.id), *r, 13.0, true, if k.on { t.text } else { t.dim }, Al::C) }
                    Hit::RingMid(i) | Hit::RingUnder(i) => {
                        let k = &rings[i];
                        p.fill(*r, 7.0, WHITE.a(if hot { 0.16 } else { 0.07 }));
                        p.text(metric_name(if matches!(hit, Hit::RingMid(_)) { &k.mid } else { &k.under }), rect(r.l + 10.0, r.t, r.r - r.l - 32.0, 34.0), 12.5, true, if k.on { t.text } else { t.dim }, Al::L);
                        p.icon('\u{E70D}', rect(r.r - 24.0, r.t, 18.0, 34.0), 9.0, t.dim);
                    }
                    Hit::RingUp(_) | Hit::RingDown(_) => { p.fill(*r, 7.0, if hot { t.red } else { WHITE.a(0.07) }); p.icon(if matches!(hit, Hit::RingUp(_)) { '\u{E70E}' } else { '\u{E70D}' }, *r, 11.0, t.text) }
                    Hit::RingReset => button(&format!("{} AS AT FIRST", STYLES[style_of(&self.s)].name), false),
                    Hit::Tab2(_) => button("READINGS  \u{203A}", false),
                    Hit::StyleName => {
                        let s = &STYLES[style_of(&self.s)];
                        let e = self.g.width(s.name, 15.0, true);
                        p.text(s.name, *r, 15.0, true, t.red, Al::L);
                        p.text(s.what, rect(r.l + e + 14.0, r.t + 1.0, r.r - r.l - e - 14.0, 24.0), 12.5, false, t.dim, Al::L);
                    }
                    Hit::Style(i) => {
                        let me = i == style_of(&self.s);
                        p.fill(*r, 10.0, if me { t.red.a(0.20) } else { WHITE.a(if hot { 0.10 } else { 0.045 }) });
                        p.stroke(*r, 10.0, if me { t.red } else if hot { t.red.a(0.7) } else { WHITE.a(0.07) }, if me { 1.6 } else { 1.0 });
                        { let b = rect(r.l + 4.0, r.t + 11.0, r.r - r.l - 8.0, 42.0); p.straight(b, || style_art(p, i, b, t)) }
                        p.text(STYLES[i].name, rect(r.l, r.b - 25.0, r.r - r.l, 20.0), 12.0, true, if me || hot { t.text } else { t.dim }, Al::C);
                    }
                    Hit::ColourReset => button("RESET ALL COLOURS", false),
                    Hit::TrPut => button("SHOW IT WHERE THE SUBTITLES ARE  \u{203A}", self.tr_seen.is_some()),
                    Hit::TrTongue => button("CHANGE THE LANGUAGE  \u{203A}", false),
                    Hit::TrReset => button("LOOK AND READING AS AT FIRST", false),
                    Hit::TrSee => { // a bright and a dark half, as games have them
                        p.gradient(*r, 12.0, (r.l, r.t), (r.r, r.b), &[(0.0, hex(0x6FA8C9)), (0.5, hex(0x5B6B52)), (1.0, hex(0x14161F))]);
                        p.stroke(*r, 12.0, WHITE.a(0.15), 1.0);
                        p.straight(*r, || crate::trwin::sample(&self.g, p, &self.s, self.tt[crate::panel::TR], *r));
                    }
                    Hit::Colour(i) => {
                        let (key, name, own) = COLOURS[i];
                        p.fill(*r, 9.0, WHITE.a(if hot { 0.09 } else { 0.045 }));
                        p.text(name, rect(r.l + 46.0, r.t, r.r - r.l - 104.0, 38.0), 13.0, true, t.text, Al::L);
                        let c = colour(self.s.text(&colour_key(&self.s, i))).or(colour(own)).unwrap_or(match key { "fps" => WHITE, "bar_c1" => t.steel, "bar_c2" => t.red, "bar_c3" => t.bg, "tr_c2" => Color(t.bg.0 * 0.8, t.bg.1 * 0.8, t.bg.2 * 0.8, 1.0), "tr_c3" => t.red, "nt_edge" | "nt_mid" | "nt_in" | "nt_press" => crate::notch::at_first(&self.s, self.tt[NOTCH], i - NT_COLOURS), _ => main });
                        p.fill(rect(r.l + 10.0, r.t + 8.0, 26.0, 22.0), 6.0, c);
                        p.stroke(rect(r.l + 10.0, r.t + 8.0, 26.0, 22.0), 6.0, WHITE.a(0.3), 1.0);
                    }
                    Hit::Auto(i) => { let on = self.s.text(&colour_key(&self.s, i)).is_empty(); p.text("AUTO", *r, 11.0, true, if on { t.red } else if hot { t.text } else { t.dim }, Al::C) }
                    Hit::KeyRow(i) => {
                        p.fill(*r, 10.0, WHITE.a(0.045));
                        p.stroke(*r, 10.0, WHITE.a(0.07), 1.0);
                        let tw = r.r - r.l - 90.0;
                        p.text(KEY_NAMES[i], rect(r.l + 14.0, r.t + 8.0, tw, 20.0), 13.5, true, if self.s.on(KEYS[i].0) { t.text } else { t.dim }, Al::L);
                        // what it does; or why it does nothing
                        let (say, bad) = if self.catching == Some(i) { (if self.key_note.is_empty() { "Press the new keys now, Esc keeps the old ones" } else { self.key_note }.to_string(), !self.key_note.is_empty()) }
                            else { self.key_state(i).filter(|s| s.0 != "Off").unwrap_or_else(|| (OPTS.iter().find(|o| o.0 == KEYS[i].0).map_or("", |o| o.2).to_string(), false)) };
                        p.text(&say, rect(r.l + 14.0, r.t + 28.0, tw + 10.0, 18.0), 11.5, bad, if bad { t.red } else { t.dim }, Al::L);
                    }
                    Hit::KeyOn(i) => {
                        let (on, s) = (self.s.on(KEYS[i].0), rect(r.r - 46.0, r.t + 6.0, 42.0, 22.0));
                        p.fill(s, 11.0, if on { t.red } else { WHITE.a(if hot { 0.22 } else { 0.13 }) });
                        p.fill(rect(if on { s.r - 19.0 } else { s.l + 3.0 }, s.t + 3.0, 16.0, 16.0), 8.0, if on { WHITE } else { t.dim });
                    }
                    Hit::KeyBack(_) => button("AS AT FIRST", false),
                    Hit::Regain(i) => { if i == 0 { p.text("YOUR APPS", rect(4.0, r.t, 124.0, 28.0), 13.5, true, t.text, Al::L) } button(["BACK TO THE DESKTOP", "BACK TO THE PANEL"][i], false) }
                    Hit::RegainNote => { let said = &self.back_said; p.text(if said.is_empty() { "Desktop: only what was there before. The panel loses nothing" } else { said }, *r, 12.0, false, if said.is_empty() { t.dim } else { t.steel }, Al::L) }
                    Hit::Recap => button("SHOW THE LAST SUMMARY", false),
                    Hit::Deck => button("STREAM DECK BUTTONS", false),
                    Hit::DeckNote => p.text("Makes a file for every key. Those work in every game", *r, 12.0, false, t.dim, Al::L),
                    Hit::Backup(i) => {
                        if i == 0 { p.text("BACKUP", rect(4.0, r.t - if r.l < 100.0 { 27.0 } else { 0.0 }, 124.0, 28.0), 13.5, true, t.text, Al::L) }
                        button(["SAVE ONE NOW", "BRING ONE BACK", "OPEN FOLDER"][i], false)
                    }
                    Hit::BackupNote => {
                        let said = crate::keep::SAID.lock().unwrap().1.clone();
                        p.text(if said.is_empty() { "All your settings, icons and apps in one file, in Documents" } else { &said }, *r, 12.0, false, if said.is_empty() { t.dim } else { t.steel }, Al::L)
                    }
                    Hit::Look(i) => {
                        let Some(g) = looks.get(i) else { continue };
                        p.fill(*r, 10.0, WHITE.a(0.045));
                        p.stroke(*r, 10.0, WHITE.a(0.07), 1.0);
                        p.text(&g.name, rect(r.l + 14.0, r.t + 9.0, r.r - r.l - 70.0, 22.0), 14.0, true, t.text, Al::L);
                    }
                    Hit::LookOff(_) => { p.fill(*r, 7.0, if hot { t.red } else { WHITE.a(0.07) }); p.icon('\u{E8BB}', *r, 9.0, t.text) }
                    Hit::LookStyle(i) | Hit::LookPlace(i) | Hit::LookSize(i) => {
                        let Some(g) = looks.get(i) else { continue };
                        let (now, said) = match hit {
                            Hit::LookStyle(_) => (&g.style, STYLES.iter().find(|x| x.id == g.style).map_or("USUAL STYLE".to_string(), |x| x.name.into())),
                            Hit::LookPlace(_) => (&g.place, g.place.parse::<usize>().map_or("USUAL CORNER".to_string(), |i| PLACES[i.min(3)].into())),
                            _ => (&g.size, if g.size.is_empty() { "USUAL".into() } else { format!("{} %", g.size) }),
                        };
                        p.fill(*r, 7.0, WHITE.a(if hot { 0.18 } else { 0.08 }));
                        p.text(&said, rect(r.l + 9.0, r.t, r.r - r.l - 28.0, 30.0), 11.5, true, if now.is_empty() { t.dim } else { t.text }, Al::L);
                        p.icon('\u{E70D}', rect(r.r - 20.0, r.t, 14.0, 30.0), 8.0, t.dim);
                    }
                    Hit::LookAdd => button("+  ADD A GAME", false),
                    Hit::HelloAgain => button("THE FIRST STEPS AGAIN", false),
                    Hit::Opt(i) => {
                        let (key, name, what, _) = OPTS[i];
                        let on = self.s.on(key);
                        p.fill(*r, 10.0, WHITE.a(if hot { 0.09 } else { 0.045 }));
                        p.stroke(*r, 10.0, if hot { t.red.a(0.7) } else { WHITE.a(0.07) }, 1.0);
                        let tw = r.r - r.l - 80.0;
                        p.text(name, rect(r.l + 14.0, r.t + 10.0, tw, 20.0), 13.5, true, if on { t.text } else { t.dim }, Al::L);
                        p.text(what, rect(r.l + 14.0, r.t + 30.0, tw, 18.0), 11.5, false, t.dim, Al::L);
                        let s = rect(r.r - 56.0, r.t + 18.0, 42.0, 22.0);
                        p.fill(s, 11.0, if on { t.red } else { WHITE.a(0.13) });
                        p.fill(rect(if on { s.r - 19.0 } else { s.l + 3.0 }, s.t + 3.0, 16.0, 16.0), 8.0, if on { WHITE } else { t.dim });
                    }
                    Hit::Block(i) => {
                        let Some(q) = x.progs.get(i) else { continue };
                        let off = self.prog_off(q);
                        p.fill(*r, 10.0, WHITE.a(if hot { 0.09 } else { 0.045 }));
                        p.stroke(*r, 10.0, if hot { t.red.a(0.7) } else { WHITE.a(0.07) }, 1.0);
                        p.text(&q.name, rect(r.l + 14.0, r.t + 5.0, r.r - r.l - 124.0, 19.0), 13.5, true, if off { t.dim } else { t.text }, Al::L);
                        p.text(&if q.open { "Open now".into() } else if q.runs { "Runs in the background".into() } else if q.exes.len() > 1 { format!("{} files", q.exes.len()) } else { q.exes[0].clone() }, rect(r.l + 14.0, r.t + 24.0, r.r - r.l - 124.0, 16.0), 11.0, q.open, if q.open { t.steel } else { t.dim }, Al::L);
                        let b = rect(r.r - 100.0, r.t + 9.0, 88.0, 28.0);
                        p.fill(b, 14.0, if off { t.red } else { WHITE.a(0.10) });
                        p.text(if off { "BLOCKED" } else { "BLOCK" }, b, 11.5, true, t.text, Al::C);
                    }
                    Hit::Update | Hit::OvTest | Hit::Key(_) | Hit::Extra | Hit::Pick => {
                        let on = (*hit == Hit::OvTest && self.over.as_ref().is_some_and(|o| o.test)) || self.catching.is_some_and(|i| *hit == Hit::Key(i));
                        p.fill(*r, 7.0, if hot || on { t.red } else { WHITE.a(0.09) });
                        let s = match *hit {
                            Hit::Update => self.up_text().unwrap_or_else(|| match crate::selfup::now() { crate::selfup::State::Looking => "LOOKING...", crate::selfup::State::Newest => "YOU HAVE THE NEWEST", _ => "LOOK FOR UPDATES" }.into()),
                            Hit::OvTest => if on { "STOP TEST" } else { "SHOW IT OVER ANY WINDOW" }.to_string(),
                            Hit::Key(_) if on => "PRESS THE KEYS  ·  ESC".into(),
                            Hit::Extra => extra::button(&self.s).unwrap_or("").into(),
                            Hit::Key(i) => { let (m, k) = self.s.hotkey(i); key_name(m, k).unwrap_or_default() }
                            _ => "+  ANOTHER FILE".into(),
                        };
                        if x.sect == 16 || (x.sect, x.tab) == (17, 5) { p.text(&s, *r, 12.5, true, t.text, Al::C); continue; } // its row says the rest
                        let name = match *hit { Hit::Key(i) => KEYS[i].2, Hit::Extra => extra::BUTTON, Hit::OvTest => "TEST", Hit::Update => { let v = format!("VERSION {}", crate::selfup::name(crate::selfup::VERSION)); p.text(&v, rect(4.0, r.t, 124.0, 28.0), 13.5, true, t.text, Al::L); if let crate::selfup::State::Failed(e) = crate::selfup::now() { p.text(&e, rect(r.r + 12.0, r.t, 340.0, 28.0), 12.0, false, t.red, Al::L) } "" } _ => "" };
                        p.text(name, rect(4.0, r.t, 124.0, 28.0), 13.5, true, t.text, Al::L);
                        if on && matches!(hit, Hit::Key(_)) { p.text(self.key_note, rect(r.r + 12.0, r.t, 300.0, 28.0), 12.0, false, t.red, Al::L) }
                        p.text(&s, *r, 12.5, true, t.text, Al::C);
                    }
                    Hit::BdLess | Hit::BdMore => {
                        p.fill(*r, 7.0, if hot { t.red } else { WHITE.a(0.09) });
                        p.text(if *hit == Hit::BdLess { "\u{2212}" } else { "+" }, *r, 17.0, true, t.text, Al::C);
                        if *hit == Hit::BdLess {
                            p.text("WINDOW EDGES", rect(4.0, r.t, 124.0, 28.0), 13.5, true, t.text, Al::L);
                            p.text(&format!("{:.0}%", self.s.num("bd_part", 100.0)), rect(r.r, r.t, 52.0, 28.0), 14.0, true, t.steel, Al::C);
                        }
                    }
                    Hit::Smaller | Hit::Bigger => {
                        p.fill(*r, 7.0, if hot { t.red } else { WHITE.a(0.09) });
                        p.text(if *hit == Hit::Smaller { "\u{2212}" } else { "+" }, *r, 17.0, true, t.text, Al::C);
                        if *hit == Hit::Smaller {
                            p.text("ICON SIZE", rect(4.0, r.t, 120.0, 28.0), 13.5, true, t.text, Al::L);
                            p.text(&format!("{:.0}", self.size), rect(r.r, r.t, 52.0, 28.0), 14.0, true, t.steel, Al::C);
                        }
                    }
                    _ => {}
                }
            }
        });
        self.g.flip.set(false);
    }

    /// A list to pick from, under a button.
    unsafe fn set_list(&self, hit: Hit, l: &[&str], now: Option<usize>) -> Option<usize> {
        let x = self.set.as_ref()?;
        let r = self.controls().into_iter().find(|c| c.0 == hit)?.1;
        let mn = CreatePopupMenu();
        for (i, s) in l.iter().enumerate() { AppendMenuW(mn, MF_STRING | if now == Some(i) { MF_CHECKED } else { 0 }, i + 1, crate::ar::wide(s).as_ptr()); }
        let mut w: RECT = zeroed();
        GetWindowRect(x.h, &mut w);
        let c = TrackPopupMenu(mn, TPM_RETURNCMD, w.left + ((if crate::ar::on() { x.w - SIDE - r.r } else { SIDE + r.l }) * x.k) as i32, w.top + ((x.top() + r.b + 2.0 - x.scroll.v) * x.k) as i32, 0, x.h, null());
        DestroyMenu(mn);
        (c as usize).checked_sub(1)
    }

    fn prog_off(&self, q: &Prog) -> bool { q.exes.iter().any(|e| self.s.blocked().any(|b| b == e)) }
    /// Looks for the programs of this PC, when their page opens
    unsafe fn find_progs(&mut self) {
        if !self.set.as_ref().is_some_and(|x| x.sect == 1) { return; }
        if !PROGS.lock().unwrap().is_empty() { self.progs_show() } // those of last time at once
        let s = self.s.clone();
        std::thread::spawn(move || unsafe {
            let own = co_start();
            let l = crate::game::every(&s);
            if own { co_stop() }
            *PROGS.lock().unwrap() = l;
            crate::updates::tell(12);
        });
    }
    pub unsafe fn progs_news(&mut self) { if self.set.as_ref().is_some_and(|x| x.sect == 1) { self.progs_show(); self.set_layout() } }
    /// What has a window comes first, then all by name. It stays in this order while you click.
    unsafe fn progs_show(&mut self) {
        let mut open: Vec<String> = self.over.iter().map(|o| o.last.clone()).filter(|e| !e.is_empty()).collect();
        for e in crate::game::opened() { if !open.contains(&e) { open.push(e) } }
        let run: Vec<String> = crate::game::running().into_iter().map(|p| p.1).collect();
        let mut l: Vec<Prog> = PROGS.lock().unwrap().iter().map(|p| Prog { name: p.0.clone(), exes: p.1.clone(), open: p.1.iter().any(|e| open.contains(e)), runs: p.1.iter().any(|e| open.contains(e) || run.contains(&e.trim_end_matches(".exe").to_string())) }).collect();
        for (e, o) in open.iter().map(|e| (e.as_str(), true)).chain(self.s.blocked().map(|b| (b, false))) {
            if l.iter().any(|p| p.exes.iter().any(|x| x == e)) { continue; }
            let n = e.trim_end_matches(".exe");
            l.push(Prog { name: n.chars().take(1).flat_map(char::to_uppercase).chain(n.chars().skip(1)).collect(), exes: vec![e.into()], open: o, runs: o });
        }
        l.sort_by_key(|p| (!p.open, p.name.to_lowercase()));
        if let Some(x) = &mut self.set { x.progs = l }
    }
    unsafe fn set_click(&mut self, hit: Hit) {
        match hit {
            Hit::Close => self.set_close(),
            Hit::HelloNext | Hit::HelloBack | Hit::HelloAgain => self.hello_click(hit),
            Hit::Support => crate::support::open(),
            Hit::Ask => {
                let at = self.set.as_ref().and_then(|x| crate::guide::about(x.sect)).unwrap_or(0);
                self.set_click(Hit::Sect(GUIDE));
                self.guide_at(at)
            }
            Hit::Guide(i) => { self.play(Ev::Tab); if self.set.as_ref().is_some_and(|x| x.topic == i) { if let Some(x) = &mut self.set { x.topic = usize::MAX } self.set_layout() } else { self.guide_at(i) } }
            Hit::GuideGo(i) => if let Some((s, tab)) = crate::guide::TOPICS[i].to {
                self.set_click(Hit::Sect(s));
                if !tabs_of(s).is_empty() { self.set_click(Hit::Tab2(tab)) }
            },
            Hit::Sect(i) => {
                if i == GUIDE && self.s.text("guided").is_empty() { self.s.put("guided", "1".into()) }
                self.play(Ev::Tab);
                if let Some(x) = &mut self.set { (x.sect, x.tab, x.scroll) = (i, if x.sect == 17 || i == 17 { 0 } else { x.tab }, Glide::new(0.0)) }
                self.find_progs();
                self.set_layout();
                self.look();
            }
            Hit::News(i) => if let Some((s, tab)) = crate::news::ITEMS[i].4 {
                self.set_click(Hit::Sect(s));
                if !tabs_of(s).is_empty() { self.set_click(Hit::Tab2(tab)) }
            },
            Hit::Go(PANEL) => { if !self.s.on("pages") { self.s.flip("pages"); self.keep_keys(); self.set_redraw() } self.play(Ev::Open); self.pages_open() }
            Hit::Go(i) => {
                if let (12, Some(x)) = (i, &mut self.set) { x.spot = match x.sect { 3 => 1, 9 => 2, _ => 0 } }
                self.set_click(Hit::Sect(i))
            }
            Hit::Pull(c) => {
                let l = PICKS[c].2;
                let now = crate::notch::usual(PICKS[c].0, self.s.text(PICKS[c].0)).to_string();
                let Some(j) = self.set_list(hit, &l.iter().map(|o| o.1).collect::<Vec<_>>(), l.iter().position(|o| o.0 == now)) else { return };
                self.set_click(Hit::Choice(c, j));
            }
            Hit::Spot(i) => { self.play(Ev::Tab); if let Some(x) = &mut self.set { x.spot = i } self.set_layout() }
            Hit::Fold => {
                self.play(Ev::Tab);
                if let Some(x) = &mut self.set { let n = x.page(); if x.open.contains(&n) { x.open.retain(|o| *o != n) } else { x.open.push(n) } }
                self.set_layout();
            }
            Hit::Mix(_, 98) => {}
            Hit::Mix(i, 99) => { self.play(Ev::Tab); let p = &crate::mix::PIECES[i]; if self.s.on(p.key) { self.s.flip(p.key) } self.remix() }
            Hit::Mix(i, j) => self.mixed(i, j),
            Hit::MixBack => { self.play(Ev::Tab); for p in &crate::mix::PIECES { crate::mix::choose(&mut self.s, p.id, None) } self.remix() }
            Hit::Choice(61, j) => { self.s.put("skin_sc", PICKS[61].2[j].0.into()); self.play(Ev::Tab); self.layout(); self.set_layout() }
            Hit::Choice(c @ (58..=60 | 63..=65), j) => {
                let (key, _, l) = PICKS[c];
                if l[j].0 == "pic" && (self.s.text("dial_pic").is_empty() || self.s.text(key) == "pic") { let h = self.set_h(); return self.dial_picture(h); }
                self.s.put(key, l[j].0.into());
                self.play(Ev::Tab);
                self.lake();
                self.clock();
                self.set_layout()
            }
            Hit::Card(i) => { self.play(Ev::On); self.theme_pick(i) }
            Hit::CutPick => { let h = self.set_h(); self.cut_pick(h) }
            Hit::CutHear => self.cut_hear(),
            Hit::Tab2(i) if self.set.as_ref().is_some_and(|x| tabs_of(x.sect).is_empty()) => { let s = self.set.as_ref().map_or(0, |x| NAV[nav_of(x.sect)].pages[i].0); self.set_click(Hit::Sect(s)) }
            Hit::Tab2(4) if self.set.as_ref().is_some_and(|x| x.sect == 1) => self.set_click(Hit::Colours(crate::paint::OVER)), // all colours are on one page
            Hit::Tab2(i) => { if let Some(x) = &mut self.set { (x.tab, x.scroll) = (i, Glide::new(0.0)) } self.set_layout() }
            Hit::Choice(c, j) if c >= PICKS.len() => {
                if !win_set(&mut self.s, c - PICKS.len(), j, self.testing) { if let Some(t) = &mut self.tray { t.say("Windows did not allow it", "Change this one in Windows' own settings") } }
                self.set_redraw();
            }
            Hit::Clearer => if let Some(h) = crate::bar::help().filter(|h| !h.2.is_empty()) { crate::shell::run(h.2); self.set_redraw() },
            Hit::WinBack => { win_back(&mut self.s, if self.set.as_ref().is_some_and(|x| x.sect == 4) { 0..BAR_WIN } else { BAR_WIN..WIN.len() }, self.testing); self.set_redraw() }
            Hit::Choice(c, j) if matches!(c, 5 | 13 | 14) => { let h = self.set_h(); self.look_pick(PICKS[c].0, PICKS[c].2[j].0, h) }
            Hit::Choice(c, j) if PICKS[c].0 == "bar_logoshape" && PICKS[c].2[j].0 == "pic" => { // your own picture: picked now, kept as a copy
                if let Some(f) = crate::shell::pick_image(self.set_h(), "Picture or GIF for the Windows button") {
                    let to = self.s.dir.join(format!("logo-picture.{}", f.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase()));
                    if std::fs::copy(&f, &to).is_ok() { self.s.put("bar_logopic", to.to_string_lossy().into()); }
                }
                if !self.s.text("bar_logopic").is_empty() { self.s.put("bar_logoshape", "pic".into()) }
                self.play(Ev::Tab); self.taskbar(); self.set_redraw()
            }
            Hit::Choice(c @ (41..=50 | 66), j) => { // the eclipse, the sun; your own picture: picked now, kept as a copy
                let at = &PICKS[c].0[..2];
                let own = format!("{at}_pic");
                if PICKS[c].2[j].0 == "pic" {
                    if let Some(f) = crate::shell::pick_image(self.set_h(), "Your picture for it") {
                        let to = self.s.dir.join(format!("eclipse-{at}{}.{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), f.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase()));
                        if std::fs::copy(&f, &to).is_ok() { let old = self.s.text(&own).to_string(); if old.contains("eclipse-") && std::path::Path::new(&old).parent() == Some(&self.s.dir) { let _ = std::fs::remove_file(&old); } self.s.put(&own, to.to_string_lossy().into()) }
                    }
                    if self.s.text(&own).is_empty() { return self.set_redraw(); }
                }
                self.s.put(PICKS[c].0, PICKS[c].2[j].0.into());
                self.play(Ev::Tab);
                self.lake();
                self.set_redraw()
            }
            Hit::Choice(SHAPE, j) => { // it comes with the taskbar
                self.s.put("bar_shape", PICKS[SHAPE].2[j].0.into());
                if !self.s.on("bar") { self.s.flip("bar") }
                self.play(Ev::Tab);
                self.taskbar();
                self.set_layout()
            }
            Hit::Choice(62, j) => { self.s.put("lang", PICKS[62].2[j].0.into()); self.play(Ev::Tab); self.language() }
            Hit::Choice(c @ (37 | 38), j) => { self.s.put(PICKS[c].0, PICKS[c].2[j].0.into()); self.play(Ev::Tab); self.zoomed(); self.set_redraw() }
            Hit::Choice(c, j) => { if c == 19 { self.s.set.remove("ov_lines"); } if c == 20 { self.s.set.insert("ov_fps".into(), "1".into()); } self.s.put(PICKS[c].0, PICKS[c].2[j].0.into()); if PICKS[c].0 == "ov_color" { self.auto_out("au_ov") } if PICKS[c].0.starts_with("bar_") { self.taskbar() } if PICKS[c].0.starts_with("notch_") { self.notch_colours() } if c == 9 { self.play(Ev::Open) } else { self.play(Ev::Tab) } if c == 11 && self.page == Page::Tab { self.open(Page::Tab, self.tab) } self.look(); self.layout(); self.tick() }
            Hit::Less(i) | Hit::More(i) => {
                let n = &NUMS[i];
                self.set_num(i, self.s.num(n.0, n.5) + if hit == Hit::More(i) { n.4 } else { -n.4 });
                self.s.save();
                if i == 22 { self.play(Ev::Open) } else { self.play(Ev::Tab) }
            }
            Hit::Colour(i) => {
                let (key, own) = (colour_key(&self.s, i), COLOURS[i].2);
                let now = [self.s.text(&key), own, if i < OV_COLOURS { self.s.text("ov_color") } else { "" }].iter().find_map(|s| u32::from_str_radix(s, 16).ok()).map_or(self.t.red, hex);
                if let Some(c) = extras::pick_colour(self.set_h(), now) { self.s.put(&key, format!("{c:06x}")); if i >= NT_COLOURS { self.notch_colours() } else if i >= OV_COLOURS { self.taskbar() } self.look(); self.set_redraw() }
            }
            Hit::Auto(i) => { self.s.put(&colour_key(&self.s, i), String::new()); if i >= NT_COLOURS { self.notch_colours() } else if i >= OV_COLOURS { self.taskbar() } self.look(); self.set_redraw() }
            Hit::ColourReset => { self.s.set.retain(|k, _| !k.starts_with("ovc_") && k != "ov_color"); self.s.save(); self.look(); self.set_redraw() }
            Hit::RingReset => {
                for k in STYLES[style_of(&self.s)].keys { self.s.set.remove(*k); }
                self.s.save();
                self.play(Ev::Tab);
                self.look();
                self.set_layout();
            }
            Hit::Style(i) => { self.s.put("ov_style", STYLES[i].id.into()); self.play(Ev::Tab); self.keep_keys(); self.look(); self.layout(); self.tick() }
            Hit::Ring(i) | Hit::RingUp(i) | Hit::RingDown(i) | Hit::RingMid(i) | Hit::RingUnder(i) => {
                let lines = STYLES[style_of(&self.s)].id == "lines";
                let mut l = if lines { self.s.lines() } else { self.s.rings() };
                match hit {
                    Hit::Ring(_) => l[i].on = !l[i].on,
                    Hit::RingUp(_) => l.swap(i, i - 1),
                    Hit::RingDown(_) => l.swap(i, i + 1),
                    _ => {
                        let mid = hit == Hit::RingMid(i);
                        let mut can = match (lines, mid) { (true, true) => line_can(&l[i].id), (true, _) => line_more(&l[i].id), _ => ring_can(&l[i].id) };
                        if !mid { can.push("") }
                        let to = if mid { &mut l[i].mid } else { &mut l[i].under };
                        let Some(c) = self.set_list(hit, &can.iter().map(|k| metric_name(k)).collect::<Vec<_>>(), can.iter().position(|k| k == to)) else { return };
                        *to = can[c].into();
                    }
                }
                if lines { self.s.put_lines(&l) } else { self.s.put_rings(&l) }
                self.look();
                self.set_redraw();
            }
            Hit::Opt(i) => {
                self.s.flip(OPTS[i].0);
                if matches!(OPTS[i].0, "panel" | "pages" | "dl" | "opt" | "pc" | "conv" | "tr" | "mic" | "ear" | "notch" | "ov") { crate::start::wrote(&self.s.dir, &format!("switch {} {} in the settings", OPTS[i].0, if self.s.on(OPTS[i].0) { "on" } else { "off" })) }
                if OPTS[i].0 == "endstuck" { crate::leftover::ON.store(self.s.on("endstuck"), std::sync::atomic::Ordering::Relaxed) }
                if matches!(OPTS[i].0, "notch" | "notch_copy") && !self.s.on(OPTS[i].0) { crate::pocket::clip_clear() } // off = forgotten
                if OPTS[i].0 == "vault_pic" { self.vault_picture() }
                self.play(if self.s.on(OPTS[i].0) { Ev::On } else { Ev::Off });
                DragAcceptFiles(self.h, self.s.on("drop") as i32);
                if OPTS[i].0 == "widget" || OPTS[i].0.starts_with("w_") || OPTS[i].0.starts_with("px") || OPTS[i].0 == "dk" || whose(OPTS[i].0).is_some() {
                    // what it needs comes with it
                    if matches!(OPTS[i].0, "px_wx" | "px_pc" | "px_games" | "px_todo" | "px_again" | "px_disc" | "px_fire") && self.s.on(OPTS[i].0) && crate::pixel::Pixel::shown(&self.s, crate::pixel::Kind::Todo).is_none() && !self.s.on(crate::themes::boxes(self.suit())) {
                        let k = crate::themes::boxes(self.suit());
                        if !self.s.on(k) { self.s.flip(k) }
                    }
                    if (OPTS[i].0 == "px_bar" || OPTS[i].0.ends_with("_bar") && whose(OPTS[i].0).is_some()) && self.s.on(OPTS[i].0) && !self.s.on("bar") { self.s.flip("bar") }
                    if OPTS[i].0 == "px_wall_all" && self.s.on("px_wall_all") { let k = crate::themes::wall(self.suit()); if !self.s.on(k) { self.s.flip(k) } }
                    if OPTS[i].0.starts_with("px_wall") || OPTS[i].0.len() > 2 && whose(OPTS[i].0).is_some() && !OPTS[i].0.ends_with("_bar") { self.lake(); if OPTS[i].0 == "em_move" { self.clock() } } else if OPTS[i].0.ends_with("_bar") { self.taskbar() } else { self.clock() }
                    self.keep_keys();
                }
                if matches!(OPTS[i].0, "mix" | "skin" | "tint") { self.remix() }
                if OPTS[i].0 == "ag_seen" { self.dusk_news() }
                if OPTS[i].0.starts_with("ov") { self.overlay(); self.look() }
                if OPTS[i].0 == "bar_clear" && self.s.on("bar_clear") && !self.s.on("bar") { self.s.flip("bar") }
                if OPTS[i].0 == "bar_mini" && self.s.on("bar_mini") && !self.s.on("bar") { self.s.flip("bar") } // it is one of the boxes
                if matches!(OPTS[i].0, "bar_song" | "bar_clock" | "bar_mic") && self.s.on(OPTS[i].0) { for k in ["bar", "bar_mini"] { if !self.s.on(k) { self.s.flip(k) } } }
                if OPTS[i].0 == "bar_mini_all" && self.s.on("bar_mini_all") && !self.s.on("bar_all") { self.s.flip("bar_all") }
                if OPTS[i].0.starts_with("bar") { self.taskbar() }
                if OPTS[i].0.starts_with("notch") { self.notch_step(None) }
                if OPTS[i].0 == "zoom" { self.zoomed(); self.set_layout() }
                if OPTS[i].0 == "borders" { self.edges() }
                if OPTS[i].0 == "boost" && !self.s.on("boost") { extras::boost(&self.s.dir, false); }
                if matches!(OPTS[i].0, "panel" | "pages" | "pages_pin" | "dl" | "opt" | "pc" | "conv" | "tr" | "mic" | "ear") { self.panel_on() }
                if matches!(OPTS[i].0, "mic_voices" | "mic_same" | "mic_meter") { self.mic_page() }
                if OPTS[i].0 == "mic_pres" { self.keep_keys(); self.mic_again(); self.mic_page() }
                if OPTS[i].0 == "mic_keep" { self.mic_guard(); if self.listed() && self.tab == crate::panel::MIC { self.mic_load(); self.list_show() } }
                if OPTS[i].0 == "guide" { crate::guide::show(self.s.on("guide")) }
                if OPTS[i].0 == "support" { crate::support::show(self.s.on("support")) }
                if OPTS[i].0 == "thanks" { crate::thanks::SHOWN.store(self.s.on("thanks"), std::sync::atomic::Ordering::Relaxed) }
                if OPTS[i].0 == "eq_move" { self.hear_page(); self.mic_page() }
                if OPTS[i].0 == "tr_log" { self.tr_news() }
                if OPTS[i].0 == "conv_menu" { crate::convert::menu(self.s.on("conv_menu") && crate::convert::tool().is_some()) }
                if OPTS[i].0.starts_with("mods_") || OPTS[i].0.starts_with("dl_") || OPTS[i].0.starts_with("opt_") { self.drawn = (0.0, 0.0); self.reload() }
                if matches!(OPTS[i].0, "st" | "st_mouse") { self.start_menu() }
                self.keep_keys();
                self.tray_icon();
                self.layout();
                self.tick();
            }
            Hit::TrPut => { self.play(Ev::Tab); if !self.places_ask(0) { if let Some(x) = &mut self.tray { x.say("Open your game first", "Then come back here, or press the keys in the game") } } }
            Hit::TrTongue => { self.li.tongues = true; self.go_page(Some(crate::panel::TRANS)) }
            Hit::TrReset => { self.s.set.retain(|k, _| !matches!(k.as_str(), "tr_where" | "tr_font" | "tr_size" | "tr_dark" | "tr_round" | "tr_c1" | "tr_c2" | "tr_c3" | "tr_every" | "tr_calm" | "tr_hold" | "tr_edge" | "tr_both" | "tr_tint")); self.s.save(); self.play(Ev::Tab); self.set_layout() }
            Hit::Colours(i) => { if let Some(x) = &mut self.set { x.part = i } self.set_click(Hit::Sect(24)) }
            Hit::PaintPart(i) => { self.play(Ev::Tab); if let Some(x) = &mut self.set { x.part = i } self.set_layout() }
            Hit::Paint(i) => { let part = self.set.as_ref().map_or(0, |x| x.part); self.paint_give(part, i) }
            Hit::PaintBack => self.paint_back(),
            Hit::OvTest => { if let Some(o) = &mut self.over { o.test = !o.test } self.look(); self.set_redraw() }
            Hit::KeyOn(i) => if let Some(n) = OPTS.iter().position(|o| o.0 == KEYS[i].0) { self.set_click(Hit::Opt(n)); self.keep_keys(); self.set_redraw() },
            Hit::KeyBack(i) => { self.drop_key(i); self.catching = None; self.s.put(KEYS[i].1, String::new()); self.keep_keys(); self.set_layout() }
            Hit::Key(i) => {
                self.drop_key(i); // so you can press the same ones again
                (self.catching, self.key_note) = (Some(i), "");
                if let Some(x) = &self.set { SetFocus(x.h); }
                self.set_redraw();
            }
            Hit::BdLess | Hit::BdMore => {
                let v = self.s.num("bd_part", 100.0) + if hit == Hit::BdMore { 10.0 } else { -10.0 };
                self.s.put("bd_part", v.clamp(0.0, 100.0).to_string());
                self.edges();
                self.set_redraw();
            }
            Hit::Regain(i) => { self.regain(i == 0); self.set_redraw() }
            Hit::Recap => self.recap_show(false),
            Hit::Deck => { self.play(Ev::Tab); deck_files(self.testing) }
            Hit::Backup(0) => { self.play(Ev::Tab); self.save_now() }
            Hit::Backup(1) => {
                let Some(z) = shell::pick_of(self.set_h(), "Backups of Duskayde\0*.zip\0", "Pick a backup of Duskayde").into_iter().next() else { return };
                let name = z.file_name().unwrap_or_default().to_string_lossy().to_string();
                if self.sure(&format!("Bring back this backup?\n\n{name}\n\nAll settings of Duskayde become as they were then. What you have now is saved first, and Duskayde starts again.")) { self.bring_back(z) }
            }
            Hit::Backup(_) => { let d = crate::keep::folder(); let _ = std::fs::create_dir_all(&d); shell::run(&d.to_string_lossy()); }
            Hit::LookOff(i) => { let mut l = self.s.looks(); if i < l.len() { l.remove(i); self.s.put_looks(&l); self.dress.clear() } self.looks_new() }
            Hit::LookStyle(i) | Hit::LookPlace(i) | Hit::LookSize(i) => {
                let mut l = self.s.looks();
                let Some(g) = l.get_mut(i) else { return };
                let (at, can, names): (&mut String, Vec<String>, Vec<String>) = match hit {
                    Hit::LookStyle(_) => (&mut g.style, STYLES.iter().map(|x| x.id.into()).collect(), STYLES.iter().map(|x| x.name.into()).collect()),
                    Hit::LookPlace(_) => (&mut g.place, (0..4).map(|i| i.to_string()).collect(), PLACES.iter().map(|x| x.to_string()).collect()),
                    _ => { let v = [50, 60, 70, 80, 90, 100, 115, 130, 150, 175, 200]; (&mut g.size, v.iter().map(|x| x.to_string()).collect(), v.iter().map(|x| format!("{x} %")).collect()) }
                };
                let now = can.iter().position(|x| x == at).map_or(0, |x| x + 1);
                let Some(c) = self.set_list(hit, &["AS USUAL"].into_iter().chain(names.iter().map(|x| x.as_str())).collect::<Vec<_>>(), Some(now)) else { return };
                *at = if c == 0 { String::new() } else { can[c - 1].clone() };
                self.dress.clone_from(&g.exe);
                self.s.put_looks(&l);
                self.looks_new()
            }
            Hit::LookAdd => {
                let have: Vec<String> = self.s.looks().into_iter().map(|l| l.exe).collect();
                let open = crate::game::opened();
                let games: Vec<String> = ["Games", "Vault"].into_iter().flat_map(|v| self.s.apps(v)).map(|a| a.name.to_lowercase()).collect();
                let mut l: Vec<(String, String)> = vec![]; // name, exe: what is open, games it was over before, your games
                let mut add = |n: String, e: String| if !have.contains(&e) && !self.s.blocked().any(|b| b == e) && l.iter().all(|x| x.1 != e) { l.push((n, e)) };
                if let Some(x) = &self.set { for p in x.progs.iter().filter(|p| p.open) { if let Some(e) = p.exes.iter().find(|e| open.contains(e)).or(p.exes.first()) { add(p.name.clone(), e.clone()) } } }
                for e in self.s.text("ov_found").split('|').filter(|e| !e.is_empty()) { add(self.exe_name(e), e.into()) }
                if let Some(x) = &self.set { for p in x.progs.iter().filter(|p| games.contains(&p.name.to_lowercase())) { if let Some(e) = p.exes.first() { add(p.name.clone(), e.clone()) } } }
                l.truncate(40);
                let Some(c) = self.set_list(hit, &l.iter().map(|x| x.0.as_str()).chain(["ANOTHER FILE..."]).collect::<Vec<_>>(), None) else { return };
                let (name, exe) = match l.get(c) { Some(x) => x.clone(), None => {
                    let Some(f) = shell::pick(self.set_h()).into_iter().next() else { return };
                    let s = f.to_string_lossy().to_lowercase();
                    let s = if s.ends_with(".lnk") { shell::link_target(&f).to_lowercase() } else { s };
                    let e = s.rsplit('\\').next().unwrap_or("").to_string();
                    if !e.ends_with(".exe") || have.contains(&e) { return; }
                    (self.exe_name(&e), e)
                } };
                let mut all = self.s.looks();
                self.dress.clone_from(&exe);
                all.push(Look { exe, name, ..Look::default() });
                self.s.put_looks(&all);
                self.looks_new()
            }
            Hit::Update => self.up_click(),
            Hit::Extra => { extra::press(&mut self.s); self.set_redraw() }
            Hit::Pick => {
                for f in shell::pick(self.set_h()) {
                    let s = f.to_string_lossy().to_lowercase();
                    let s = if s.ends_with(".lnk") { shell::link_target(&f).to_lowercase() } else { s };
                    let n = s.rsplit('\\').next().unwrap_or("").to_string();
                    if n.ends_with(".exe") && !self.s.blocked().any(|b| b == n) { self.s.block(&n) }
                }
                self.progs_show();
                self.layout();
            }
            Hit::Block(i) => {
                let Some((l, off)) = self.set.as_ref().and_then(|x| x.progs.get(i)).map(|q| (q.exes.clone(), self.prog_off(q))) else { return };
                self.play(if off { Ev::On } else { Ev::Off });
                for e in l { if self.s.blocked().any(|b| b == e) == off { self.s.block(&e) } }
                if let (false, Some(o)) = (off, &mut self.over) { o.test = false } // TEST shows it over everything
                self.layout();
            }
            Hit::Smaller => self.resize_icons(-8.0),
            Hit::Bigger => self.resize_icons(8.0),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_switch_has_a_place() {
        let all: Vec<&str> = SECTS[1..].iter().flat_map(|s| s.opts).chain(OV_TABS.iter().chain(NT_TABS).flat_map(|s| s.1)).chain(STYLES.iter().flat_map(|s| s.opts)).copied().filter(|k| !k.starts_with(['#', '+', '|'])).collect(); // HOME shows some of them once more
        for o in OPTS { assert_eq!(all.iter().filter(|k| **k == o.0).count(), 1, "{}", o.0) }
        assert_eq!(all.len(), OPTS.len());
        for k in SECTS[0].opts.iter().filter(|k| !k.starts_with('#')) { assert!(all.contains(k), "{k}") }
    }
    /// Every page can be reached from the left, each one once
    #[test]
    fn every_page_has_a_way() {
        let mut l: Vec<usize> = NAV.iter().flat_map(|n| n.pages).map(|p| p.0).collect();
        l.sort();
        assert_eq!(l, (0..SECTS.len()).filter(|i| *i != 20).collect::<Vec<_>>()); // 20 stands on THEMES
        for more in [false, true] { for k in SECTS[20].opts.split(|o| *o == "+").nth(more as usize).unwrap() { assert!((0..crate::themes::COUNT).any(|i| parts(i, i, more).contains(k)), "{k}") } }
        assert!(NAV.iter().all(|n| (n.pages.len() == 1) == n.pages[0].1.is_empty()));
    }
    /// The styles stand in the list of choices too, and "as at first" takes back all that a style page changes
    #[test]
    fn every_style_is_whole() {
        assert_eq!(STYLES.iter().map(|s| (s.id, s.name)).collect::<Vec<_>>(), PICKS[0].2.to_vec());
        for s in &STYLES {
            assert!(s.nums.len() + s.picks.len() > 2, "{}", s.name);
            for k in s.nums.iter().map(|i| NUMS[*i].0).chain(s.picks.iter().map(|i| PICKS[*i].0)).chain(s.opts.iter().copied().filter(|k| *k != "ov_flip")) { assert!(s.keys.contains(&k), "{} {k}", s.name) }
        }
        let mut all: Vec<&str> = STYLES.iter().flat_map(|s| s.keys).copied().collect();
        all.sort();
        let n = all.len();
        all.dedup();
        assert_eq!(n, all.len(), "two styles share a setting");
    }
}

/// For a Stream Deck and the like: a shortcut for every key, and how to use them. A button that opens one talks to Duskayde itself, no game can keep that away.
unsafe fn deck_files(testing: bool) {
    let d = crate::tune::test().map_or_else(|| crate::docs().join("Duskayde Stream Deck"), |d| d.with_extension("deck"));
    let (Ok(exe), Ok(())) = (std::env::current_exe(), std::fs::create_dir_all(&d)) else { return };
    let mut t = format!("STREAM DECK, STREAM DOCK AND OTHERS\r\n\r\nUse System > Open on a button, not Hotkey.\r\n\r\nIf it has a field for Arguments:\r\n  App:        {}\r\n  Arguments:  one of the lines below\r\n\r\nIf it has none: pick one of the shortcuts in this folder.\r\nDuskayde has to be running.\r\n\r\n", exe.display());
    for i in 0..KEYS.len() {
        let w = crate::store::KEY_WORDS[i];
        if w.is_empty() || w.ends_with('2') { continue; } // the second keys do the same
        let name: String = KEY_NAMES[i].replace(": ", " - ").replace(" / ", " ");
        t += &format!("--key {w:<12}{name}\r\n");
        shell::make_link_with(&exe, &format!("--key {w}"), &d.join(format!("{name}.lnk")));
    }
    let _ = std::fs::write(d.join("HOW TO.txt"), t);
    if !testing { shell::run(&d.to_string_lossy()); }
}
