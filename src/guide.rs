//! GUIDE: what everything in Duskayde is and how to use it, in plain words, in English and in Arabic. A page of the settings; the ? at the top
//! of every other page opens it at that place. {k_...} in a text becomes your own key for it, as it is now.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
static SHOWN: AtomicBool = AtomicBool::new(true);
pub fn shown() -> bool { SHOWN.load(Relaxed) }
pub fn show(on: bool) { SHOWN.store(on, Relaxed) }

/// A line in both languages
pub type Line = (&'static str, &'static str);
/// group = the group it begins; name and what go through ar.txt; lines = step by step; to = the part of the settings (and its page) it is about
pub struct Topic { pub group: &'static str, pub sign: char, pub name: &'static str, pub what: Line, pub lines: &'static [Line], pub to: Option<(usize, usize)> }
/// Which one tells about this part of the settings
pub fn about(sect: usize) -> Option<usize> {
    let s = match sect { 20 | 12 => 21, 22 => 13, s => s }; // the pictures behind belong to THEMES
    TOPICS.iter().position(|t| t.to.is_some_and(|x| x.0 == s))
}
/// A line as it is read: with your keys in it. off = what stands there when a key is switched off
pub fn fill(s: &str, key: impl Fn(&str) -> Option<String>) -> String {
    let mut o = String::new();
    let mut l = s;
    while let Some((a, b)) = l.split_once('{') {
        let (k, rest) = b.split_once('}').unwrap_or((b, ""));
        o += a;
        o += &key(k).unwrap_or_else(|| if crate::ar::on() { "(زره مطفي)" } else { "(its key is off)" }.into());
        l = rest;
    }
    o + l
}

const fn t(group: &'static str, sign: char, name: &'static str, what: Line, to: Option<(usize, usize)>, lines: &'static [Line]) -> Topic { Topic { group, sign, name, what, lines, to } }
pub const TOPICS: &[Topic] = &[
    // ---------------------------------------------------------------- BEGIN HERE
    t("NEW HERE?", '\u{E734}', "THE FIRST FIVE MINUTES", ("What Duskayde is, and where to begin", "وش هو Duskayde، ومن وين تبدأ"), Some((0, 0)), &[
        ("Duskayde gives your desktop one look: a panel with your games, a clock, and if you like a taskbar, a notch and a start menu of its own.",
         "Duskayde يعطي سطح مكتبك شكل واحد: لوحة فيها ألعابك، وساعة، وإذا حبيت شريط مهام ونوتش وقائمة ابدأ خاصة فيه."),
        ("First open HOME. Every part has one switch there. Turn on what you want, leave the rest off: what is off does not run.",
         "أول شي افتح «الرئيسية». كل جزء له زر واحد هناك. شغّل اللي تبيه وخلّ الباقي مطفي: المطفي ما يشتغل أبدًا."),
        ("Then pick a look in THEMES. One click changes the whole desktop, and you can go back any time.",
         "بعدها اختر شكل من «الثيمات». ضغطة وحدة تغيّر سطح المكتب كله، وترجع متى ما تبي."),
        ("The settings open from the D at the bottom of the panel, or from the icon by the clock of Windows (behind the small arrow).",
         "الإعدادات تفتحها من حرف D تحت في اللوحة، أو من الأيقونة جنب ساعة ويندوز (ورا السهم الصغير)."),
        ("Nothing of Windows is deleted. Switch a part off and Windows' own is back.",
         "ما ينحذف شي من ويندوز. طفّ أي جزء ويرجع حق ويندوز مكانه."),
    ]),
    t("", '\u{E897}', "WHERE IS WHAT", ("The small signs you see everywhere", "العلامات الصغيرة اللي تشوفها في كل مكان"), None, &[
        ("The gear beside a switch on HOME goes to the settings of that part.", "الترس جنب أي زر في «الرئيسية» يوديك لإعدادات ذاك الجزء."),
        ("MORE OPTIONS at the end of a page shows what you rarely need.", "«خيارات أكثر» في آخر الصفحة فيها الأشياء اللي نادر تحتاجها."),
        ("The ? at the top of a page opens this guide at the right place.", "علامة ؟ فوق في أي صفحة تفتح لك الشرح على نفس المكان."),
        ("A right click works almost everywhere: on a game, on a task, on the notch.", "كليك يمين يشتغل تقريبًا في كل مكان: على لعبة، على مهمة، على النوتش."),
    ]),
    // ---------------------------------------------------------------- THE DESKTOP
    t("THE DESKTOP", '\u{E7FC}', "GAMES PANEL", ("Your games and apps in one place", "ألعابك وبرامجك في مكان واحد"), Some((2, 0)), &[
        ("One click on a game starts it. CONTINUE at the top is the game you played last.", "ضغطة على اللعبة تشغّلها. «أكمل اللعب» فوق هي آخر لعبة لعبتها."),
        ("To add something press +, or drop a file or shortcut from Windows on the panel.", "عشان تضيف شي اضغط +، أو اسحب ملف أو اختصار من ويندوز وأفلته على اللوحة."),
        ("Pull an icon to move it, or onto a tab on the side to put it there.", "اسحب الأيقونة عشان تغيّر مكانها، أو فوق تبويب في الجنب عشان تنقلها له."),
        ("Right click a game for its name, its picture and the rest. Rest the mouse on it for the hours you played.", "كليك يمين على اللعبة لاسمها وصورتها والباقي. ووقّف الماوس عليها تشوف ساعات لعبك."),
        ("VAULT, the first picture, is a page of its own for games you want apart. They stay out of TOP GAMES and the notch.", "«الخزنة»، أول صورة، صفحة لحالها للألعاب اللي تبيها بعيد عن الباقي. ما تطلع في أكثر الألعاب ولا في النوتش."),
        ("Pull a corner of the panel to make everything bigger, an edge for more room.", "اسحب زاوية اللوحة يكبر كل شي، واسحب الطرف تزيد المساحة."),
        ("{k_apps} hides and shows it.", "{k_apps} يخفيها ويظهرها."),
    ]),
    t("", '\u{E90F}', "MODS", ("The mods of your games, and the tools for them", "مودات ألعابك، والأدوات حقتها"), Some((7, 0)), &[
        ("Each program with the mods it has. You see which are on and which are off.", "كل برنامج ومعه موداته، وتشوف الشغّال منها والمطفي."),
        ("Your mod tools without mods of their own stand below.", "وأدوات المودات اللي ما لها مودات خاصة تلقاها تحت."),
    ]),
    t("", '\u{E896}', "DOWNLOADS", ("New files, updates, and CONVERT", "الملفات الجديدة والتحديثات والتحويل"), Some((8, 0)), &[
        ("The newest files of your Downloads folder, one click away.", "آخر الملفات اللي نزّلتها، قدامك بضغطة."),
        ("It also looks for newer drivers, programs and Windows updates. It only looks: you decide what gets installed.", "ويدوّر لك تحديثات التعريفات والبرامج وويندوز. بس يدوّر: أنت اللي تقرر وش يتركب."),
        ("CONVERT: drop a picture, sound or video and pick the new format. Your old file stays as it is.", "«التحويل»: أفلت صورة أو صوت أو فيديو واختر الصيغة الجديدة. ملفك القديم يبقى مثل ما هو."),
    ]),
    t("", '\u{EC4A}', "OPTIMIZE + MY PC", ("Clean up, switches for games, and what is in your PC", "تنظيف، وأزرار للألعاب، ووش داخل جهازك"), Some((10, 0)), &[
        ("Nothing there runs by itself. Each thing happens only when you press it.", "ما فيه شي يشتغل لحاله. كل شي يصير بس لما تضغطه."),
        ("The i beside each one says what it does, whether there is a risk, and how to undo it. Read it first.", "علامة i جنب كل واحد تقول لك وش يسوي، وهل فيه خطر، وكيف ترجعه. اقرأها أول."),
        ("MY PC shows your parts, heat and free space.", "«جهازي» يوريك قطع جهازك والحرارة والمساحة الفاضية."),
    ]),
    t("", '\u{E823}', "CLOCK AND BOXES", ("The time, readings, tasks, weather and more", "الوقت وقراءات الجهاز والمهام والطقس وغيرها"), Some((3, 0)), &[
        ("Drag the clock and every box to where you like. They stay there.", "اسحب الساعة وأي مربع للمكان اللي يعجبك، ويثبت هناك."),
        ("Which boxes you see is chosen in THEMES: tasks, repeats, top games, weather, turntable, big circle.", "المربعات اللي تظهر تختارها من «الثيمات»: المهام والمتكررات وأكثر الألعاب والطقس والقرص الدوّار والدائرة الكبيرة."),
        ("TO DO: {k_todo} writes a new task from anywhere. Click = done, right click = delete.", "«المهام»: {k_todo} يكتب مهمة جديدة من أي مكان. ضغطة = خلصت، كليك يمين = حذف."),
        ("REPEAT: write \"Gym 3\" and it comes back every 3 days.", "«المتكررات»: اكتب «نادي 3» وترجع لك كل 3 أيام."),
        ("{k_clock} hides and shows the clock.", "{k_clock} يخفي الساعة ويظهرها."),
    ]),
    t("", '\u{E771}', "THEMES AND MIX", ("Eight looks, or one of your own", "ثمانية أشكال، أو شكل تركّبه أنت"), Some((21, 0)), &[
        ("USE IT puts a theme on: boxes, clock, panel. Nothing is lost, each theme keeps how you left it.", "«استخدمه» يلبّس سطح المكتب الثيم: المربعات والساعة واللوحة. ما يضيع شي، كل ثيم يتذكر كيف خلّيته."),
        ("Its background and its taskbar have switches under the two pictures.", "خلفيته وشريط مهامه لهم أزرار تحت الصورتين."),
        ("MIX takes each part from another theme: the clock of one, the taskbar of another.", "«الخلطة» تاخذ كل جزء من ثيم: ساعة من هذا وشريط مهام من ذاك."),
        ("If it is too much for an older PC, turn IT MOVES off: then nothing in the background moves.", "لو جهازك قديم وحسّيت إنه كثير عليه، طفّ الحركة حقت الخلفية وتصير ثابتة."),
    ]),
    t("", '\u{E790}', "COLOURS", ("Everything in your colour, on one page", "كل شي بلونك، من صفحة وحدة"), Some((24, 0)), &[
        ("First pick the part, then the colour. EVERYTHING changes all at once.", "أول اختر الجزء، بعدها اللون. «كل شيء» يغيّرها كلها مرة وحدة."),
        ("COLOURS FROM YOUR WALLPAPER takes them from your picture by itself, and changes with it.", "«ألوان من خلفيتك» ياخذها من صورة خلفيتك لحاله، وتتغير معها."),
    ]),
    t("", '\u{E90E}', "TASKBAR", ("Dark boxes, a logo of yours, a thin strip", "مربعات داكنة وشعار لك وشريط رفيع"), Some((4, 0)), &[
        ("It lies over the taskbar of Windows. Yours stays there and works as always.", "يجي فوق شريط مهام ويندوز. حقك موجود تحته ويشتغل مثل العادة."),
        ("The Windows button can get another shape, or your own picture or GIF.", "زر ويندوز تقدر تغيّر شكله، أو تحط له صورتك أو GIF."),
        ("THIN STRIP shows readings and downloads in the free place.", "«الشريط الرفيع» يوريك قراءات الجهاز والتنزيلات في المكان الفاضي."),
        ("{k_clear} makes it see-through: only the icons stay.", "{k_clear} يخلّيه شفاف: تبقى الأيقونات بس."),
    ]),
    t("", '\u{E90D}', "NOTCH", ("A small black shape at the top that opens", "شكل أسود صغير فوق الشاشة ينفتح"), Some((17, 0)), &[
        ("Point the mouse at the top middle and it opens: what plays, your last games, batteries, timer.", "ودّ الماوس فوق في نص الشاشة وينفتح: اللي شغّال الحين وآخر ألعابك والبطاريات والمؤقت."),
        ("FILE SHELF: drag files in, and drag them out later somewhere else.", "«رف الملفات»: اسحب ملفات جواه، وبعدها طلّعها في مكان ثاني."),
        ("The mouse wheel over it changes the loudness. In SOUND each program has its own.", "عجلة الماوس فوقه ترفع الصوت وتخفضه. وفي «الصوت» كل برنامج له مستوى لحاله."),
        ("{k_notch} opens it, {k_nmic} silences your microphone, {k_nmix} shows the loudness of every program over your game.", "{k_notch} يفتحه، و{k_nmic} يكتم المايك، و{k_nmix} يطلع لك صوت كل برنامج فوق اللعبة."),
    ]),
    t("", '\u{E8FC}', "START MENU", ("On the Windows key, in the look of your theme", "على زر ويندوز، بشكل ثيمك"), Some((9, 0)), &[
        ("Press the Windows key and type: it finds programs, settings and folders. Nothing from the web.", "اضغط زر ويندوز واكتب: يلقى البرامج والإعدادات والمجلدات. بدون نتائج من الإنترنت."),
        ("Drag programs or files in to keep them there.", "اسحب برامج أو ملفات جواها عشان تثبت هناك."),
        ("You want the one of Windows for a moment? Ctrl + Esc.", "تبي قائمة ويندوز الأصلية شوي؟ Ctrl + Esc."),
    ]),
    // ---------------------------------------------------------------- WHILE YOU PLAY
    t("WHILE YOU PLAY", '\u{E9D9}', "OVERLAY", ("FPS, heat and more over your game", "الفريمات والحرارة وغيرها فوق اللعبة"), Some((1, 0)), &[
        ("It comes by itself when a game runs. Nothing goes into the game itself.", "يطلع لحاله لما تشتغل لعبة. وما يدخل أي شي داخل اللعبة نفسها."),
        ("STYLES changes its shape, READINGS what it shows, PLACE + SIZE the corner.", "«الأشكال» تغيّر شكله، و«قراءات الجهاز» وش يعرض، و«المكان + الحجم» الزاوية."),
        ("{ov_key} takes it off the game you play. Again: back.", "{ov_key} يشيله من اللعبة اللي تلعبها. مرة ثانية يرجع."),
        ("{k_look} changes the style and {k_spot} the corner while you play. Each game remembers its own.", "{k_look} يغيّر الشكل و{k_spot} يغيّر الزاوية وأنت تلعب. وكل لعبة تتذكر حقها."),
    ]),
    t("", '\u{E8C1}', "TRANSLATE", ("English games in your language, while you play", "الألعاب الإنجليزية بلغتك وأنت تلعب"), Some((15, 0)), &[
        ("Once: pick your language in TOOLS and download it. After that it needs no internet.", "مرة وحدة: اختر لغتك من «الأدوات» ونزّلها. بعدها ما يحتاج إنترنت."),
        ("In the game press {k_tr}. It finds the subtitles and writes the translation over them.", "داخل اللعبة اضغط {k_tr}. يلقى الترجمة المكتوبة ويكتب العربي فوقها."),
        ("{k_trall} translates the whole screen: menus, notes, quests. Press it again to end that.", "{k_trall} يترجم الشاشة كاملة: القوائم والرسائل والمهمات. اضغطه مرة ثانية يوقف."),
        ("It reads the wrong place? {k_trput}, then draw a box around the subtitles.", "يقرأ من مكان غلط؟ اضغط {k_trput} وارسم مربع حول الترجمة المكتوبة."),
    ]),
    t("", '\u{E768}', "PLAYING", ("Play time, save backups, a summary", "وقت اللعب ونسخ الحفظات وملخص"), Some((5, 0)), &[
        ("It counts how long you play each game, and shows a small card when you close one.", "يحسب كم لعبت كل لعبة، ويطلع لك بطاقة صغيرة لما تسكرها."),
        ("SAVE BACKUP copies the saves of a game when you start it.", "«نسخ الحفظات احتياطياً» ينسخ حفظة اللعبة لما تشغّلها."),
        ("END STUCK GAMES ends a game that closed but still sits in memory.", "ولعبة تسكّرت وباقية معلّقة في الذاكرة، ينهيها لك."),
    ]),
    // ---------------------------------------------------------------- SOUND
    t("SOUND", '\u{E720}', "MIC FILTER", ("Takes noise and shouting out of your voice", "يشيل الإزعاج والصراخ من صوتك"), Some((18, 0)), &[
        ("Open TOOLS in the panel, then MIC FILTER, and press START. Speak as it asks you to.", "افتح «الأدوات» من اللوحة، بعدها «فلتر المايك»، واضغط «ابدأ». وتكلم مثل ما يطلب منك."),
        ("It builds a filter for your own voice. Hear yourself before and after, and keep it if you like it.", "يسوي لك فلتر على صوتك أنت. اسمع نفسك قبل وبعد، وخلّه إذا عجبك."),
        ("It works for every program by itself: Discord, games, recordings.", "ويشتغل لحاله في كل البرامج: ديسكورد والألعاب والتسجيل."),
        ("{k_mic} turns it on and off.", "{k_mic} يشغّله ويطفيه."),
    ]),
    t("", '\u{E7F6}', "HEADPHONES", ("An equalizer for all you hear", "معادل لكل شي تسمعه"), Some((19, 0)), &[
        ("Also in TOOLS. Drag the points up or down, or use the quick buttons like + BASS.", "برضه في «الأدوات». اسحب النقاط فوق وتحت، أو استخدم الأزرار السريعة مثل «+ جهير»."),
        ("Each headset or speaker keeps its own. {k_ear} turns it on and off.", "كل سماعة لها حقها لحالها. {k_ear} يشغّله ويطفيه."),
    ]),
    t("", '\u{E767}', "SOUND + MOTION", ("The small sounds and movements", "الأصوات الصغيرة والحركات"), Some((11, 0)), &[
        ("Too much? Here you switch off the clicks, the waves of light and the smooth motion, each by itself.", "تحسها كثيرة؟ من هنا تطفي أصوات الضغط وموجات الضوء والحركة الناعمة، كل وحدة لحالها."),
    ]),
    // ---------------------------------------------------------------- THE PROGRAM
    t("THE PROGRAM", '\u{E765}', "HOTKEYS", ("Every key on one page", "كل الأزرار في صفحة وحدة"), Some((16, 0)), &[
        ("You can change every one: click it and press the new keys. Or switch it off.", "تقدر تغيّر أي واحد: اضغط عليه واضغط الأزرار الجديدة. أو طفّه."),
        ("Most begin with CTRL + ALT, so they do not get in the way of your games.", "أغلبها تبدأ بـ CTRL + ALT عشان ما تتعارض مع ألعابك."),
        ("They work with a Stream Deck too: the button at the top makes a shortcut for each.", "وتشتغل مع Stream Deck: الزر اللي فوق يسوي اختصار لكل وحدة."),
    ]),
    t("", '\u{E713}', "GENERAL", ("Start with Windows, updates, backup", "التشغيل مع ويندوز والتحديثات والنسخة الاحتياطية"), Some((6, 0)), &[
        ("START WITH WINDOWS opens Duskayde by itself when the PC starts.", "«يعمل مع ويندوز» يفتح Duskayde لحاله لما يشتغل الجهاز."),
        ("New versions show up here. It installs one only when you press UPDATE.", "النسخ الجديدة تطلع لك هنا. وما يتركب شي إلا لما تضغط تحديث."),
        ("BACKUP keeps all your settings in one file. Good before a new Windows.", "«نسخة احتياطية» تحفظ كل إعداداتك في ملف واحد. مفيدة قبل ما تفرمت."),
    ]),
    t("", '\u{E9CE}', "SOMETHING IS WRONG?", ("What to try first", "وش تجرب أول"), None, &[
        ("A part is gone: look on HOME whether its switch is on. {k_apps} or {k_clock} may have hidden it.", "جزء اختفى: شوف زره في «الرئيسية» شغّال والّا لا. ويمكن انخفى بـ {k_apps} أو {k_clock}."),
        ("A key does nothing in a game: some games keep keys for themselves. Pick another one in HOTKEYS.", "زر ما يشتغل داخل لعبة: بعض الألعاب تحجز الأزرار. غيّره من «الاختصارات»."),
        ("The overlay does not come: open OVERLAY, then GAMES, and see whether the game is blocked.", "العداد ما يطلع: افتح «العداد» بعدها «الألعاب» وشوف اللعبة محظورة والّا لا."),
        ("The PC feels slower: switch off the moving backgrounds first, they need the most.", "تحس الجهاز أبطأ: طفّ الخلفيات المتحركة أول، هي أكثر شي ياخذ."),
    ]),
];

#[test]
fn every_page_is_told() {
    // all parts of the settings but WHAT'S NEW, NO GAMES, the guide itself and those that stand on THEMES lead somewhere
    for s in 0..crate::settings::SECTS.len() { assert!(about(s).is_some() || [13, 14, 22, 23, 25].contains(&s), "{s}") }
    let ids: Vec<&str> = crate::store::KEYS.iter().map(|k| k.0).collect();
    for t in TOPICS {
        assert!(t.to.is_none_or(|(s, p)| s < crate::settings::SECTS.len() && p < 7) && !t.lines.is_empty(), "{}", t.name);
        for l in t.lines.iter().chain([&t.what]) {
            assert!(l.1.contains(crate::ar::is_arabic) && !l.0.contains(crate::ar::is_arabic), "{}", l.0);
            for s in [l.0, l.1] { fill(s, |k| { assert!(ids.contains(&k), "{k}"); None }); assert_eq!(s.matches('{').count(), s.matches('}').count()); }
            for bad in ["أغاني", "أغنية", "موسيق"] { assert!(!l.1.contains(bad)) }
        }
    }
    assert_eq!(fill("a {k_x} b", |_| Some("F1".into())), "a F1 b");
}
