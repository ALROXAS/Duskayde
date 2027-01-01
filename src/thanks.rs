//! SPECIAL THANKS: who helps with Duskayde. The names as they write them themselves, never a picture or anything else about them.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
pub const NAMES: [&str; 10] = ["Al6yar", "Mr.PoPo", "Ali QTR", "aligmgm", "DoDoX", "eyadw", "Ziyad Gamer", "Shiro", "MEDO", "abanakin"];
/// Who tried Duskayde and gave ideas or repairs, without being one of the friends: below, under a line of their own
pub const HELPED: [&str; 1] = ["Da Pan"];
/// What stands on card i: the friends, the last one, then who helped
pub fn name(i: usize) -> &'static str { NAMES.get(i).copied().unwrap_or_else(|| if i == NAMES.len() { LAST } else { HELPED[i - NAMES.len() - 1] }) }
/// The last card, over the whole width. No names here, on purpose
pub const LAST: &str = "My two sisters";
/// The switch SPECIAL THANKS: off = the page is not there
pub static SHOWN: AtomicBool = AtomicBool::new(true);
pub fn shown() -> bool { SHOWN.load(Relaxed) }
/// The sign on a card: its first letter
pub fn first(n: &str) -> String { n.chars().next().map_or(String::new(), |c| c.to_uppercase().collect()) }
#[test]
fn everyone_once() {
    let all = [&NAMES[..], &HELPED[..]].concat();
    let mut l: Vec<String> = all.iter().map(|n| n.to_lowercase()).collect();
    l.sort();
    l.dedup();
    assert!(l.len() == all.len() && name(NAMES.len()) == LAST && name(NAMES.len() + 1) == HELPED[0] && all.iter().all(|n| n.len() < 16 && !first(n).is_empty()));
}
