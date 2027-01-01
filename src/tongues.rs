//! The languages TRANSLATE can speak. Each is a model of its own, some 110 MB: only those you pick are on the PC.
use std::{fs, path::{Path, PathBuf}, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

/// token: what the model wants to hear first, when it knows several languages. files: how big, and what they must be to the byte
pub struct Tongue { pub id: &'static str, pub name: &'static str, pub repo: &'static str, pub rev: &'static str, pub token: &'static str, pub sample: &'static str, pub files: [(u64, &'static str); 4] }
pub const FILES: [&str; 4] = ["source.spm", "vocab.json", "encoder_model_quantized.onnx", "decoder_model_merged_quantized.onnx"];
pub const NOTE: &str = "WHERE THIS IS FROM.txt";
pub const RUNTIME: &str = "onnxruntime.dll";
pub const ALL: [Tongue; 10] = [
    Tongue { id: "ar", name: "ARABIC", repo: "ar", rev: "034a684356c19021a187cda4d7f823298b913921", token: ">>ara<<", sample: "أيها المحقق، ما رأيك بالمصنع؟", files: [(801074, "81ac8f4d4ee271f4109eac67560a31f9c2d555463ba5eb95c32c6deee8ae819d"), (2243581, "8b74af9e4c1ec122b8d06362db6c38795e10ca2b0156b2110cf08d4716744b76"), (51773854, "53c354d87ced44b39085fe8a46a25f09ea4578d442dbce9663f3977228f8a04e"), (59078120, "c0e553b0c26611780c70417c9b4c1ca7169e9cdb18ba9e649197efb017af9f02")] },
    Tongue { id: "es", name: "SPANISH", repo: "es", rev: "4b002a4c7edd54a7ced58877258b87f7efd3f892", token: "", sample: "Detective, ¿qué opinas de la fábrica?", files: [(801636, "4dd547c24816a335e7b0b2e63376a8f1b3cbfc671eda5ab808dd44fdadaa8791"), (1720044, "b074b4cca0036ade5a39ea97faabd534e1015482c480fc2cb02c6481983eb163"), (52899742, "03434edd1147e6c49e22066e9dc5888235e99cc35a6711d1c4ea5b06455d5da9"), (60212804, "58ee5ddd6e22d1693d8722b90c1486afb93700a4376cf28fd74175052ad530ae")] },
    Tongue { id: "fr", name: "FRENCH", repo: "fr", rev: "28726206f80896b90035bd99cccd5cc1e151f916", token: "", sample: "Inspecteur, que pensez-vous de l'usine ?", files: [(778395, "173e9f493a668fe396d599e28d414a201193094e6ffd7a4678e5aab0f6d3d838"), (1458196, "f2ba9c69ae20f96b8bd821239a9152be422394f980350b77907cffc183db5f2d"), (50090398, "0a81bdba62f53223740a8c6c6f58e716eba8ea1f92dfa569caf27ed5e3b6a0f7"), (57381512, "333b244bce16023df04541c8cf9fd60aec9b0569da393c4b831d561897b0bda8")] },
    Tongue { id: "de", name: "GERMAN", repo: "de", rev: "1ca130c44c4c5441ef16d48aae521a424ab644f7", token: "", sample: "Detective, was halten Sie von der Fabrik?", files: [(768489, "678f2a1177d8389f67b66299762dcc4fc567e89b07e212ba91b0c56daecf47ce"), (1389436, "d5acea957b265a78554999144459c5e391e0df525864edc8287bc090290baa44"), (49366942, "15834b45fabd2dfb8c6c029b3ca3e7289aeefd90ece798ce42bcf548d1bd3b8d"), (56652404, "8b46a825964cdd182fe47cc780f0fb87d357eae1f47cf20aa63c1c09be5b510c")] },
    Tongue { id: "it", name: "ITALIAN", repo: "it", rev: "075406e3c8c2c30634d4a1bd8f00c21d9e162011", token: "", sample: "Detective, cosa ne pensa della fabbrica?", files: [(789468, "2efff2c37e51842c2817a6770280979b5dd803cebbe2928e576d42a888f89537"), (2511647, "40c98ffc0013f2f09ed9127418131738ad9c2de4d8f7f52d52532332bb2bf78c"), (60597150, "b51c5110c7ba356ef01ee400d427afe162e657de1d7a2e9a40deedd811b49e6f"), (67970348, "f9db146ed7665ea7d437dc4df564e3af5df923366de4d52aaf2c4b4e3e4ae4f1")] },
    Tongue { id: "pt", name: "PORTUGUESE", repo: "ROMANCE", rev: "9d2ba69ac80c8e8453c3d9a1e2323a0e7b8ca3cd", token: ">>pt_BR<<", sample: "Detetive, o que você acha da fábrica?", files: [(779155, "b1f89e7b05828846baf19109a61029a36838f1c4f3defc218e6aee0ee2787864"), (1587364, "d9c3b6b01d3a9c9403befa60fd17e4a50dc4929698e3d6b9c2e7f066a9d1f041"), (52899742, "b4ddfd9338ba3d7c6b9c2d1410ed94fb7e06741226918cef6148031101bbd019"), (60212804, "b5f6d442da7fa69f9d500df90373d2fdca4f799c43696b41888353b5c3c8eb13")] },
    Tongue { id: "ru", name: "RUSSIAN", repo: "ru", rev: "e050376e960175e8ddc5cff85025dc8436cddd68", token: "", sample: "Детектив, что вы думаете о фабрике?", files: [(802781, "16bebef1389a0b8ab452772c4e35b9e605e5713f8ac7baa71ca701394eaa086d"), (2726796, "5cf0d95d930d8d3e783c9e2f46a72f08b43a18060dab4ddefbcb66a733efedcb"), (51628446, "97f28d8295d231b7da721ded06fa8c034787df2122cd8f85b904abdc4d15bd53"), (58931576, "7efefcd793a5663bc204224a92a123524f3dfe2ffad59e5f73d6734d1b11ad04")] },
    Tongue { id: "zh", name: "CHINESE", repo: "zh", rev: "046f55aec303cdee3e0318604406d4df20f1e8ea", token: ">>cmn_Hans<<", sample: "侦探，你觉得这家工厂怎么样？", files: [(806435, "5775ddc9e3ff2fae91554da56468ad35ff56edaba870fea74447bc7234bfdaa8"), (1747795, "22c957348eed495ee925afc40a36da3e387c8a34a734c8486967c2dca271613e"), (52899742, "d3b7912bf6a9bd27e4c074c2df91d4ff3d5b4bc5f7f6c8d7cc9c805c98fbafee"), (60212804, "023be4f841f4c47cd65fffcbaa81c0d99d7f7e0138f7ba0e03fa220a4e688aff")] },
    Tongue { id: "hi", name: "HINDI", repo: "hi", rev: "7aad72006a1588a9c3485ed6203aed99eebbc872", token: "", sample: "जासूस, आप इस कारखाने के बारे में क्या सोचते हैं?", files: [(812240, "fd4e951487aed00bae6a6c2ee4ef5d8d1db05fd098b19b608046c9334b58d24d"), (2221738, "be02f5dfb85054d4f25089f6b347b69d32e98ed4c3d181ed0c789904eb1e3d3b"), (51337630, "3045cd6eaf06db96cff853204d6f0ffeb0c5af238a4f5a87a19fcaa94f7493c4"), (58638488, "8baba43a14b15ca4543d30ab36e7d34f2e516fb9af7e0b83b77a5e6a6f66d198")] },
    Tongue { id: "id", name: "INDONESIAN", repo: "id", rev: "b3b41f654c2fb3286d007dee1da7b0f47fd27d82", token: "", sample: "Detektif, bagaimana menurutmu pabrik itu?", files: [(795925, "e88300911c2c573ec5526777a1e84bae698d20925b82dcef9c7248bb0e537ed0"), (1366984, "cda834905a5d478c54a73abc98cc9155dc58217baa130cdf165411265b760d6b"), (47674781, "9bfc9cf0f400f86ec11da24b2f56380fcfabab17fb2dbcf7bb4c1754b7076e24"), (54947023, "0a59ebfe85137a21055d9f73d9f83a59487f0cff31db452c7db3b6cdeca8e7c2")] },
];
static NOW: AtomicUsize = AtomicUsize::new(0);
/// The one you picked; true = it is another one now
pub fn set(s: &crate::store::Store) -> bool { let i = ALL.iter().position(|t| t.id == s.text("tr_lang")).unwrap_or(0); NOW.swap(i, Relaxed) != i }
pub fn at() -> usize { NOW.load(Relaxed) }
pub fn now() -> &'static Tongue { &ALL[at()] }
/// Read from the right
pub fn right() -> bool { at() == 0 }

/// Arabic was first and lies beside the runtime, every other one in a folder of its own
pub fn dir(root: &Path, i: usize) -> PathBuf { if i == 0 { root.to_path_buf() } else { root.join(ALL[i].id) } }
pub fn root() -> Option<PathBuf> { Some(std::env::current_exe().ok()?.with_file_name("tools").join("translate")) }
/// Where the runtime and this language are; None = not here
pub fn find(i: usize) -> Option<PathBuf> {
    std::env::var("DUSKAYDE_MT").ok().map(PathBuf::from).into_iter().chain(root()).find(|d| d.join(RUNTIME).is_file() && FILES.iter().all(|f| dir(d, i).join(f).is_file()))
}
pub fn here(i: usize) -> bool { find(i).is_some() }
/// Was it ever brought to this PC? Asked only while the translator is switched off
pub fn ever() -> bool { std::env::var("DUSKAYDE_MT").ok().map(PathBuf::from).into_iter().chain(root()).any(|d| d.join(RUNTIME).is_file()) }
/// MB to bring for it
pub fn size(i: usize) -> u64 { ALL[i].files.iter().map(|f| f.0).sum::<u64>() / 1_000_000 }
/// Off the PC again: its four files, nothing else
pub fn forget(i: usize) -> bool {
    let Some(r) = root() else { return false };
    let d = dir(&r, i);
    let ok = FILES.iter().fold(true, |ok, f| { let f = d.join(f); (!f.exists() || fs::remove_file(f).is_ok()) && ok });
    if i > 0 { let _ = fs::remove_file(d.join(NOTE)); let _ = fs::remove_dir(&d); } // only when it is empty
    ok
}
/// The marks a sentence of the game ends with, as this language writes them
pub fn ends(i: usize, s: &str) -> String {
    match ALL[i].id { "ar" => s.replace('?', "\u{61f}"), "zh" => s.replace("...", "\u{2026}").replace('?', "\u{ff1f}").replace('!', "\u{ff01}").replace('.', "\u{3002}"), "hi" if s == "." => "\u{964}".into(), _ => s.into() }
}
/// Chinese leaves the blanks and small commas to the others; the numbers and names keep theirs
pub fn neat(i: usize, s: String) -> String {
    if ALL[i].id != "zh" { return s; }
    let l: Vec<char> = s.chars().collect();
    let big = |k: Option<&char>| k.is_some_and(|c| ('\u{4e00}'..='\u{9fff}').contains(c));
    l.iter().enumerate().map(|(k, c)| if matches!(c, ',' | ' ') && k > 0 && big(l.get(k - 1)) && big(l.get(k + 1)) { '\u{ff0c}' } else { *c }).collect()
}
/// Between two sentences
pub fn gap(i: usize) -> &'static str { if ALL[i].id == "zh" { "" } else { " " } }

#[test]
fn they_are_whole() {
    for (i, t) in ALL.iter().enumerate() {
        assert!(t.rev.len() == 40 && t.files.iter().all(|f| f.1.len() == 64) && (90..150).contains(&size(i)), "{}", t.id);
        assert!(ALL.iter().skip(i + 1).all(|o| o.id != t.id));
    }
    assert_eq!((ends(0, "?!"), ends(7, "...?"), ends(1, "?")), ("\u{61f}!".into(), "\u{2026}\u{ff1f}".into(), "?".into()));
    assert_eq!((neat(7, "\u{4fa6},\u{4f60} X 1,5".into()), neat(1, "a, b".into())), ("\u{4fa6}\u{ff0c}\u{4f60} X 1,5".into(), "a, b".into()));
    assert!(dir(Path::new("a"), 0).ends_with("a") && dir(Path::new("a"), 2).ends_with("fr"));
}
