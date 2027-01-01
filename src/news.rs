//! WHAT'S NEW: what every version brought. Opens once after an update, and from the settings.
/// Version, sign, name, what it is, where you find it: (part of the settings, page of the overlay)
pub type Item = (u32, char, &'static str, &'static str, Option<(usize, usize)>);
#[cfg(all(private, not(plus)))] pub use crate::extra::news::ITEMS;
#[cfg(any(not(private), plus))] pub const ITEMS: &[Item] = &[
    (100, '\u{E734}', "THE FIRST ONE", "Duskayde 1.0. Everything in it can be switched on and off in HOME", Some((0, 0))),
    (100, '\u{E7FC}', "GAMES PANEL", "Your games and apps in one place on the desktop, with the hours you played", Some((2, 0))),
    (100, '\u{E771}', "THEMES", "Seven looks for the whole desktop, and MIX to put your own together", Some((21, 0))),
    (100, '\u{E90E}', "TASKBAR, NOTCH, START MENU", "Each in the look of your theme. Windows' own stay where they are", Some((4, 0))),
    (100, '\u{E9D9}', "OVERLAY", "FPS and readings over your game", Some((1, 0))),
    (100, '\u{E774}', "TRANSLATE", "English games in your language, while you play, on your own PC", Some((15, 0))),
    (100, '\u{E720}', "MIC FILTER", "Measured from your own voice. Takes noise and shouting away", Some((18, 0))),
];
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
    assert!(v.windows(2).all(|w| w[0].0 > w[1].0));
    assert_eq!(v.iter().map(|x| x.1.len()).sum::<usize>(), ITEMS.len());
    assert!(ITEMS.iter().all(|x| x.4.is_none_or(|(s, t)| s < crate::settings::SECTS.len() && t < 7) && x.3.len() < 100));
}
