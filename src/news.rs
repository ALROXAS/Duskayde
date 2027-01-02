//! WHAT'S NEW: what every version brought. Opens once after an update, and from the settings.
/// Version, sign, name, what it is, where you find it: (part of the settings, page of the overlay)
pub type Item = (u32, char, &'static str, &'static str, Option<(usize, usize)>);
#[cfg(all(private, not(plus)))] pub use crate::extra::news::{ITEMS, WHEN};
#[cfg(any(not(private), plus))] pub const ITEMS: &[Item] = &[
    (102, '\u{E734}', "FIRST STEPS", "A few pages with pictures to pick what you want. They come once, GENERAL opens them again", Some((6, 0))),
    (102, '\u{E90D}', "THE NOTCH IN YOUR GAMES", "Let it stay there while you play, without its dark background if you like", Some((17, 0))),
    (102, '\u{E7FC}', "HOME CLOSES THE REST", "HOME on your controller: Big Picture, Xbox and Game Bar that came up with it go away", Some((17, 0))),
    (102, '\u{E823}', "THE CLOCK ALONE", "In MIX the clock can be off while the boxes and the big circle stay", Some((23, 0))),
    (102, '\u{E720}', "THE FILTER ON THE WAY OUT", "Removing Duskayde asks whether the sound filter goes with it or stays", Some((18, 0))),
    (101, '\u{E706}', "NEW THEME: AFTERGLOW", "Soft glass with the last light of the day, in the colours of your own background", Some((21, 0))),
    (101, '\u{E790}', "SOFTER COLOURS", "Another background: all colours go over to the new ones softly and together", Some((24, 0))),
    (101, '\u{E897}', "GUIDE", "What everything is and how to use it, and a ? on every page", None),
    (100, '\u{E734}', "THE FIRST ONE", "Duskayde 1.0. Everything in it can be switched on and off in HOME", Some((0, 0))),
    (100, '\u{E7FC}', "GAMES PANEL", "Your games and apps in one place on the desktop, with the hours you played", Some((2, 0))),
    (100, '\u{E771}', "THEMES", "Seven looks for the whole desktop, and MIX to put your own together", Some((21, 0))),
    (100, '\u{E90E}', "TASKBAR, NOTCH, START MENU", "Each in the look of your theme. Windows' own stay where they are", Some((4, 0))),
    (100, '\u{E9D9}', "OVERLAY", "FPS and readings over your game", Some((1, 0))),
    (100, '\u{E774}', "TRANSLATE", "English games in your language, while you play, on your own PC", Some((15, 0))),
    (100, '\u{E720}', "MIC FILTER", "Measured from your own voice. Takes noise and shouting away", Some((18, 0))),
];
/// The day each of them came: year, month, day. A new version needs its line here too
#[cfg(any(not(private), plus))] pub const WHEN: &[(u32, u32)] = &[(102, 20270102), (101, 20270102), (100, 20270101)];
/// "1 January 2027"
pub fn day(v: u32) -> String {
    const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    WHEN.iter().find(|x| x.0 == v).map_or(String::new(), |x| format!("{} {} {}", x.1 % 100, M[(x.1 / 100 % 100).clamp(1, 12) as usize - 1], x.1 / 10000))
}
/// 2.09 to 3.30 came before the official 1.0: they are the beta
pub fn beta(v: u32) -> bool { (209..=330).contains(&v) }
/// Which is newer: 1.0 comes after the whole beta. 0 = never saw any
pub fn order(v: u32) -> u32 { if v == 0 || beta(v) { v } else { v + 1000 } }
/// "DUSKAYDE 1.1", "DUSKAYDE 3.30 BETA"
pub fn title(v: u32) -> String { format!("DUSKAYDE {}{}", crate::selfup::name(v), if beta(v) { " BETA" } else { "" }) }
pub const NEWEST: u32 = ITEMS[0].0;
/// The versions, newest first, each with its places in the list
pub fn versions() -> Vec<(u32, std::ops::Range<usize>)> {
    let mut v: Vec<(u32, std::ops::Range<usize>)> = vec![];
    for (i, x) in ITEMS.iter().enumerate() { match v.last_mut() { Some(l) if l.0 == x.0 => l.1.end = i + 1, _ => v.push((x.0, i..i + 1)) } }
    v
}
#[test]
fn newest_first_and_every_link_leads_somewhere() {
    let v = versions();
    assert!(v.windows(2).all(|w| order(w[0].0) > order(w[1].0)));
    assert!(order(100) > order(330) && order(330) > order(329) && order(110) > order(100) && order(209) > order(0) && order(100) > order(0));
    assert_eq!([title(110), title(330)], ["DUSKAYDE 1.10", "DUSKAYDE 3.30 BETA"]);
    assert_eq!(v.iter().map(|x| x.1.len()).sum::<usize>(), ITEMS.len());
    assert!(v.iter().all(|x| !day(x.0).is_empty()) && WHEN.windows(2).all(|w| order(w[0].0) > order(w[1].0) && w[0].1 >= w[1].1), "every version has its day, in order");
    assert_eq!(day(100).is_empty() || day(100) == "1 January 2027", true);
    assert!(ITEMS.iter().all(|x| x.4.is_none_or(|(s, t)| s < crate::settings::SECTS.len() && t < 8) && x.3.len() < 100));
}
