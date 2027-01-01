//! What Windows itself has, for the search of the start menu: its settings, its old panels, its folders. In English and Arabic,
//! and everything Windows' own search knows about its settings, in the language of Windows. Nothing from the web.
use crate::gfx::wide;
use std::{collections::HashSet, fs, path::Path, sync::{Arc, Mutex}};

/// name, what opens it ("run:" = a program and its options), sign, other words for it
const OWN: &[(&str, &str, char, &str)] = &[
    ("Display", "ms-settings:display", '\u{E7F4}', "screen monitor resolution scale brightness orientation الشاشة الدقة السطوع مقياس العرض دقة"),
    ("Refresh rate", "ms-settings:display-advanced", '\u{E7F4}', "advanced display hz hertz 144 165 240 تحديث الشاشة هرتز معدل التحديث"),
    ("HDR", "ms-settings:display-hdr", '\u{E7F4}', "high dynamic range auto hdr ألوان"),
    ("Night light", "ms-settings:nightlight", '\u{E708}', "blue light warm الضوء الليلي ضوء ازرق ليلي"),
    ("Graphics settings", "ms-settings:display-advancedgraphics", '\u{E7F4}', "gpu graphics card preference hardware scheduling hags vrr كرت الشاشة رسومات جرافيكس"),
    ("Sound", "ms-settings:sound", '\u{E767}', "audio volume speaker headset headphones output input الصوت سماعة سماعات مايك"),
    ("Volume mixer", "ms-settings:apps-volume", '\u{E767}', "app volume mixer مكبر الصوت خالط مستوى الصوت"),
    ("Sound control panel", "mmsys.cpl", '\u{E767}', "playback recording devices classic old sound الصوت القديم تسجيل اجهزة الصوت"),
    ("Notifications", "ms-settings:notifications", '\u{EA8F}', "alerts toast do not disturb الاشعارات الإشعارات تنبيهات عدم الازعاج"),
    ("Focus", "ms-settings:quiethours", '\u{E708}', "focus assist quiet do not disturb تركيز"),
    ("Power and sleep", "ms-settings:powersleep", '\u{E7E8}', "screen off sleep energy battery الطاقة السكون النوم بطارية"),
    ("Power options", "powercfg.cpl", '\u{E7E8}', "power plan high performance ultimate خطة الطاقة الاداء العالي"),
    ("Storage", "ms-settings:storagesense", '\u{EDA2}', "disk space clean temporary files التخزين المساحة القرص تنظيف"),
    ("Disks and volumes", "ms-settings:disksandvolumes", '\u{EDA2}', "partition drive letter القرص بارتشن"),
    ("Multitasking", "ms-settings:multitasking", '\u{E7C4}', "snap windows alt tab virtual desktop تعدد المهام"),
    ("About this PC", "ms-settings:about", '\u{E946}', "system specs pc name rename version ram processor device مواصفات الجهاز اسم الجهاز حول الاصدار"),
    ("Windows Update", "ms-settings:windowsupdate", '\u{E895}', "update check for updates upgrade تحديث ويندوز تحديثات التحديثات"),
    ("Windows Update history", "ms-settings:windowsupdate-history", '\u{E81C}', "uninstall updates kb سجل التحديثات"),
    ("Optional updates", "ms-settings:windowsupdate-optionalupdates", '\u{E895}', "driver updates تعريفات تحديثات اختيارية"),
    ("Recovery", "ms-settings:recovery", '\u{E81C}', "reset this pc advanced startup safe mode bios uefi format فورمات استرداد اعادة ضبط استعادة الوضع الامن"),
    ("Troubleshoot", "ms-settings:troubleshoot", '\u{E90F}', "fix problems troubleshooter حل المشاكل اصلاح"),
    ("Activation", "ms-settings:activation", '\u{E8D7}', "product key license تفعيل ويندوز مفتاح"),
    ("For developers", "ms-settings:developers", '\u{E943}', "developer mode sudo المطورين مطور"),
    ("Clipboard", "ms-settings:clipboard", '\u{F0E3}', "copy paste history الحافظة نسخ لصق"),
    ("Remote desktop", "ms-settings:remotedesktop", '\u{E8AF}', "rdp سطح المكتب البعيد"),
    ("Project to this PC", "ms-settings:project", '\u{E7F4}', "cast wireless display عرض الشاشة"),
    ("Bluetooth and devices", "ms-settings:bluetooth", '\u{E702}', "bluetooth pair add device controller بلوتوث اقتران جهاز"),
    ("Printers and scanners", "ms-settings:printers", '\u{E749}', "print scanner طابعة الطابعات سكانر"),
    ("Mouse", "ms-settings:mousetouchpad", '\u{E962}', "pointer speed sensitivity dpi scroll cursor الماوس الفارة سرعة المؤشر"),
    ("Mouse properties", "main.cpl", '\u{E962}', "pointer precision acceleration classic cursor scheme خصائص الماوس تسارع"),
    ("Touchpad", "ms-settings:devices-touchpad", '\u{EFA5}', "gestures لوحة اللمس"),
    ("Typing", "ms-settings:typing", '\u{E765}', "keyboard autocorrect suggestions input الكتابة الكيبورد لوحة المفاتيح تصحيح"),
    ("Camera settings", "ms-settings:camera", '\u{E722}', "webcam كاميرا"),
    ("USB", "ms-settings:usb", '\u{E88E}', "usb يو اس بي"),
    ("AutoPlay", "ms-settings:autoplay", '\u{E768}', "usb cd تشغيل تلقائي"),
    ("Phone Link settings", "ms-settings:mobile-devices", '\u{E8EA}', "android iphone mobile الجوال هاتف"),
    ("Network and internet", "ms-settings:network-status", '\u{E774}', "internet connection ip الشبكة الانترنت النت اتصال"),
    ("Wi-Fi", "ms-settings:network-wifi", '\u{E701}', "wireless internet wlan واي فاي وايفاي الواي فاي"),
    ("Ethernet", "ms-settings:network-ethernet", '\u{E839}', "lan cable ip dns كيبل ايثرنت سلكي"),
    ("VPN", "ms-settings:network-vpn", '\u{E705}', "vpn في بي ان"),
    ("Proxy", "ms-settings:network-proxy", '\u{E774}', "proxy بروكسي"),
    ("Mobile hotspot", "ms-settings:network-mobilehotspot", '\u{E88A}', "share internet tethering نقطة اتصال هوت سبوت"),
    ("Airplane mode", "ms-settings:network-airplanemode", '\u{E709}', "flight وضع الطيران"),
    ("Advanced network settings", "ms-settings:network-advancedsettings", '\u{E968}', "adapter reset network اعادة ضبط الشبكة"),
    ("Data usage", "ms-settings:datausage", '\u{E774}', "metered استهلاك البيانات"),
    ("Network connections", "ncpa.cpl", '\u{E968}', "adapters ipv4 dns change adapter options محول الشبكة دي ان اس"),
    ("Personalization", "ms-settings:personalization", '\u{E771}', "customize look تخصيص شكل"),
    ("Wallpaper", "ms-settings:personalization-background", '\u{E91B}', "background desktop picture الخلفية خلفية سطح المكتب"),
    ("Colors", "ms-settings:colors", '\u{E790}', "dark mode light mode accent transparency الالوان الوضع الداكن داكن لون"),
    ("Themes", "ms-settings:themes", '\u{E771}', "theme desktop icons السمات ثيم ثيمات ايقونات سطح المكتب"),
    ("Lock screen", "ms-settings:lockscreen", '\u{E72E}', "lock screen شاشة القفل"),
    ("Start settings", "ms-settings:personalization-start", '\u{E8FC}', "start menu قائمة ابدأ ستارت"),
    ("Taskbar", "ms-settings:taskbar", '\u{E90E}', "taskbar tray icons alignment شريط المهام التاسك بار"),
    ("Fonts", "ms-settings:fonts", '\u{E8D2}', "font install الخطوط خط"),
    ("Dynamic lighting", "ms-settings:personalization-lighting", '\u{E706}', "rgb led اضاءة"),
    ("Screen saver", "run:%windir%\\system32\\rundll32.exe shell32.dll,Control_RunDLL desk.cpl,screensaver,@screensaver", '\u{E7F4}', "screensaver شاشة التوقف"),
    ("Installed apps", "ms-settings:appsfeatures", '\u{E71D}', "uninstall remove apps features programs add or remove حذف البرامج ازالة إلغاء تثبيت برنامج التطبيقات المثبتة"),
    ("Programs and Features", "appwiz.cpl", '\u{E71D}', "uninstall classic add or remove programs حذف برنامج ازالة"),
    ("Default apps", "ms-settings:defaultapps", '\u{E737}', "default browser file type open with التطبيقات الافتراضية المتصفح الافتراضي"),
    ("Optional features", "ms-settings:optionalfeatures", '\u{E71D}', "features ميزات اختيارية"),
    ("Windows features", "OptionalFeatures.exe", '\u{E71D}', "turn windows features on or off hyper-v wsl sandbox net framework ميزات ويندوز"),
    ("Startup apps", "ms-settings:startupapps", '\u{E768}', "startup autostart boot programs بدء التشغيل برامج الاقلاع تلقائي"),
    ("Your account", "ms-settings:yourinfo", '\u{E77B}', "account picture profile user حسابي صورة الحساب المستخدم"),
    ("Sign-in options", "ms-settings:signinoptions", '\u{E8D7}', "password pin face fingerprint hello تسجيل الدخول كلمة المرور الرمز بصمة الباسورد"),
    ("Other users", "ms-settings:otherusers", '\u{E77B}', "add user account family مستخدمين اضافة مستخدم"),
    ("User accounts", "run:%windir%\\system32\\control.exe /name Microsoft.UserAccounts", '\u{E77B}', "account type administrator حسابات المستخدمين"),
    ("User Account Control", "UserAccountControlSettings.exe", '\u{E83D}', "uac admin prompt التحكم بحساب المستخدم"),
    ("Windows Backup settings", "ms-settings:backup", '\u{E753}', "sync onedrive نسخ احتياطي مزامنة"),
    ("Date and time", "ms-settings:dateandtime", '\u{E823}', "clock time zone sync timezone الوقت التاريخ الساعة المنطقة الزمنية"),
    ("Language and region", "ms-settings:regionlanguage", '\u{F2B7}', "keyboard layout arabic english country language اللغة اللغات لغة العربية المنطقة الكيبورد عربي"),
    ("Region", "intl.cpl", '\u{E774}', "format locale non-unicode المنطقة تنسيق"),
    ("Speech", "ms-settings:speech", '\u{E720}', "voice microphone الكلام"),
    ("Game Mode", "ms-settings:gaming-gamemode", '\u{E7FC}', "gaming performance وضع الالعاب اللعب"),
    ("Game Bar settings", "ms-settings:gaming-gamebar", '\u{E7FC}', "xbox controller شريط الالعاب"),
    ("Captures", "ms-settings:gaming-gamedvr", '\u{E7FC}', "record gameplay dvr recording screen تسجيل اللعب"),
    ("Game controllers", "joy.cpl", '\u{E7FC}', "joystick gamepad test calibrate يد التحكم الجيمباد يد البلايستيشن"),
    ("Accessibility", "ms-settings:easeofaccess", '\u{E776}', "ease of access امكانية الوصول"),
    ("Text size", "ms-settings:easeofaccess-display", '\u{E8E9}', "bigger font larger text حجم الخط تكبير النص"),
    ("Mouse pointer and touch", "ms-settings:easeofaccess-mousepointer", '\u{E962}', "cursor size colour حجم المؤشر لون المؤشر"),
    ("Visual effects", "ms-settings:easeofaccess-visualeffects", '\u{E776}', "animations transparency scrollbars الحركات الشفافية"),
    ("Contrast themes", "ms-settings:easeofaccess-highcontrast", '\u{E7A1}', "high contrast تباين"),
    ("Color filters", "ms-settings:easeofaccess-colorfilter", '\u{E790}', "color blind عمى الالوان"),
    ("Keyboard accessibility", "ms-settings:easeofaccess-keyboard", '\u{E765}', "sticky keys filter keys print screen الثبات المفاتيح الثابتة"),
    ("Captions", "ms-settings:easeofaccess-closedcaptioning", '\u{E7F0}', "subtitles ترجمة"),
    ("Privacy", "ms-settings:privacy", '\u{E72E}', "permissions الخصوصية الاذونات"),
    ("Location", "ms-settings:privacy-location", '\u{E81D}', "gps الموقع"),
    ("Microphone privacy", "ms-settings:privacy-microphone", '\u{E720}', "mic permission access الميكروفون المايك اذن"),
    ("Camera privacy", "ms-settings:privacy-webcam", '\u{E722}', "webcam permission الكاميرا اذن"),
    ("Diagnostics and feedback", "ms-settings:privacy-feedback", '\u{E9D9}', "telemetry data تشخيص"),
    ("Search settings", "ms-settings:search", '\u{E721}', "index searching البحث الفهرسة"),
    ("Virus protection", "ms-settings:windowsdefender", '\u{E83D}', "defender antivirus security scan الحماية الفيروسات ديفندر امان"),
    ("Device encryption", "ms-settings:deviceencryption", '\u{E72E}', "bitlocker تشفير"),
    ("Firewall", "firewall.cpl", '\u{E83D}', "block allow app جدار الحماية الفايروول"),
    ("Settings home", "ms-settings:home", '\u{E713}', "windows settings الاعدادات اعدادات ويندوز"),
    ("Device Manager", "devmgmt.msc", '\u{E950}', "drivers driver hardware devmgmt ادارة الاجهزة التعريفات تعريف"),
    ("Disk Management", "diskmgmt.msc", '\u{EDA2}', "partition format drive letter diskmgmt ادارة الاقراص بارتشن"),
    ("Group Policy", "gpedit.msc", '\u{E8A5}', "gpedit local group policy editor نهج المجموعة"),
    ("DirectX diagnostics", "dxdiag.exe", '\u{E9D9}', "dxdiag directx graphics دايركت اكس"),
    ("Windows version", "winver.exe", '\u{E946}', "winver build اصدار ويندوز"),
    ("Advanced system settings", "SystemPropertiesAdvanced.exe", '\u{E950}', "environment variables path virtual memory user profiles متغيرات البيئة"),
    ("Performance options", "SystemPropertiesPerformance.exe", '\u{E9D9}', "visual effects virtual memory page file animations الاداء الذاكرة الافتراضية"),
    ("System Restore", "rstrui.exe", '\u{E81C}', "restore point استعادة النظام"),
    ("Create a restore point", "SystemPropertiesProtection.exe", '\u{E81C}', "system protection نقطة استعادة"),
    ("Computer name", "SystemPropertiesComputerName.exe", '\u{E977}', "rename pc workgroup domain اسم الكمبيوتر"),
    ("Reliability history", "run:%windir%\\system32\\perfmon.exe /rel", '\u{E9D9}', "crash errors problems سجل الاعطال كراش"),
    ("Network and Sharing Center", "run:%windir%\\system32\\control.exe /name Microsoft.NetworkAndSharingCenter", '\u{E968}', "sharing network مركز الشبكة المشاركة"),
    ("Credential Manager", "run:%windir%\\system32\\control.exe /name Microsoft.CredentialManager", '\u{E8D7}', "saved passwords كلمات المرور المحفوظة"),
    ("File Explorer options", "run:%windir%\\system32\\control.exe /name Microsoft.FolderOptions", '\u{E8B7}', "hidden files extensions folder options الملفات المخفية خيارات المجلد"),
    ("Color calibration", "dccw.exe", '\u{E790}', "calibrate gamma معايرة الالوان"),
    ("ClearType", "cttune.exe", '\u{E8D2}', "text sharp وضوح الخط"),
    ("This PC", "shell:MyComputerFolder", '\u{E977}', "my computer drives c هذا الكمبيوتر جهاز الكمبيوتر"),
    ("Downloads", "shell:Downloads", '\u{E896}', "download folder التنزيلات التحميلات"),
    ("Documents", "shell:Personal", '\u{E8A5}', "my documents folder المستندات"),
    ("Pictures", "shell:My Pictures", '\u{E8B9}', "photos folder الصور"),
    ("Audio folder", "shell:My Music", '\u{E767}', "audio sounds clips recordings الصوتيات الصوت المقاطع التسجيلات"),
    ("Videos folder", "shell:My Video", '\u{E714}', "movies clips الفيديو الفيديوهات مقاطع"),
    ("Desktop folder", "shell:Desktop", '\u{E8B7}', "desktop سطح المكتب"),
    ("Recycle Bin", "shell:RecycleBinFolder", '\u{E74D}', "trash deleted files سلة المحذوفات المهملات"),
    ("Startup folder", "shell:Startup", '\u{E8B7}', "autostart مجلد بدء التشغيل"),
    ("AppData", "shell:AppData", '\u{E8B7}', "roaming saves data"),
    ("AppData Local", "shell:Local AppData", '\u{E8B7}', "localappdata saves"),
    ("Program Files", "shell:ProgramFiles", '\u{E8B7}', "installed programs folder ملفات البرامج"),
    ("User folder", "shell:Profile", '\u{E8B7}', "home profile مجلد المستخدم"),
];
/// Other words for programs Windows lists anyway
const ALSO: &[(&str, &str)] = &[
    ("Task Manager", "taskmgr processes kill مدير المهام ادارة المهام"),
    ("Command Prompt", "cmd dos موجه الاوامر"),
    ("Windows PowerShell", "terminal ps باورشيل"),
    ("Terminal", "cmd powershell console الطرفية"),
    ("Registry Editor", "regedit الريجستري محرر السجل"),
    ("Control Panel", "control classic لوحة التحكم"),
    ("Services", "services خدمات الخدمات"),
    ("Settings", "الاعدادات اعدادات"),
    ("File Explorer", "explorer files مستكشف الملفات الملفات"),
    ("Calculator", "calc حاسبة الالة الحاسبة"),
    ("Notepad", "text editor المفكرة"),
    ("Paint", "mspaint draw الرسام"),
    ("Snipping Tool", "screenshot capture snip لقطة شاشة سكرين شوت تصوير"),
    ("Camera", "webcam الكاميرا"),
    ("Photos", "pictures viewer الصور"),
    ("Clock", "alarm timer stopwatch المنبه الساعة مؤقت"),
    ("Microsoft Store", "apps shop المتجر ستور"),
    ("Windows Security", "defender antivirus firewall امان ويندوز الحماية ديفندر"),
    ("Sound Recorder", "record voice مسجل الصوت"),
    ("On-Screen Keyboard", "osk لوحة المفاتيح على الشاشة"),
    ("Magnifier", "zoom المكبر"),
    ("System Configuration", "msconfig boot safe mode"),
    ("System Information", "msinfo32 specs معلومات النظام مواصفات"),
    ("Event Viewer", "eventvwr logs errors عارض الاحداث"),
    ("Disk Cleanup", "cleanmgr clean temp تنظيف القرص"),
    ("Defragment and Optimize Drives", "defrag dfrgui ssd trim الغاء التجزئة"),
    ("Task Scheduler", "taskschd schedule جدولة المهام"),
    ("Resource Monitor", "resmon مراقب الموارد"),
    ("Performance Monitor", "perfmon"),
    ("Computer Management", "compmgmt ادارة الكمبيوتر"),
    ("Remote Desktop Connection", "mstsc rdp سطح المكتب البعيد"),
    ("Character Map", "charmap symbols رموز"),
    ("Run", "win r تشغيل"),
];
/// Windows' names of its settings pages and what opens them
const PAGES: &str = "A9=a9 AIComponents=aicomponents About=about AccountsEmailApp=emailandaccounts AccountsPicture=yourinfo AccountsSync=backup AccountsUsers=otherusers Activate=activation AdvancedApps=advanced-apps AdvancedSystemSettings=developers AppActions=appactions AppBrowserProtection=apps-appbrowserprotection AppUpdates=appupdate AppsDefaults=defaultapps AppsForWebsites=appsforwebsites AppsNotifications=notifications Audio=sound Background=personalization-background Background2=personalization-background C2D=clicktodo Clipboard=clipboard CloudPC=privacy-cloudpc Colors=colors Colors2=colors Continuum=project DeviceEncryption=deviceencryption DeviceEncryption2=deviceencryption Devices=bluetooth DevicesCameras=camera DevicesDL=personalization-lighting DevicesKeyboard=devices-keyboard DevicesMobileDevices=mobile-devices DevicesPen=pen DevicesPrinters=printers DevicesTouch=devices-touch DevicesTouchpad=devices-touchpad EaseOfAccessAudio=easeofaccess-audio EaseOfAccessClosedCaptioning=easeofaccess-closedcaptioning EaseOfAccessColorFilter=easeofaccess-colorfilter EaseOfAccessEyeGaze=easeofaccess-eyecontrol EaseOfAccessHearingAids=easeofaccess-hearingaids EaseOfAccessHighContrast=easeofaccess-highcontrast EaseOfAccessKeyboard=easeofaccess-keyboard EaseOfAccessMagnifier=easeofaccess-magnifier EaseOfAccessMouse=easeofaccess-mouse EaseOfAccessMousePointer=easeofaccess-mousepointer EaseOfAccessNarrator=easeofaccess-narrator EaseOfAccessReadingAssist=easeofaccess-readingassist EaseOfAccessScreenTint=easeofaccess-screentint EaseOfAccessSpeechRecognition=easeofaccess-speechrecognition EaseOfAccessTextCursor=easeofaccess-cursor EaseOfAccessTextSize=easeofaccess-display EaseOfAccessVisualEffects=easeofaccess-visualeffects FindMyDevice=findmydevice Flights=windowsinsider Focus=quiethours Fonts=fonts GameBar=gaming-gamebar GameDVR=gaming-gamedvr GameMode=gaming-gamemode GamingPosture=gaming-fullscreen InstalledApps=appsfeatures LockScreen=lockscreen LockScreenOld=lockscreen Maps=maps MultiTasking=multitasking NetworkAirplaneMode=network-airplanemode NetworkDialup=network-dialup NetworkDirectAccess=network-directaccess NetworkEthernet=network-ethernet NetworkManageAdapterOptions=network-advancedsettings NetworkMobileBroadband=network-cellular NetworkMobileHotspot=network-mobilehotspot NetworkProxy=network-proxy NetworkVPN=network-vpn NetworkWiFi=network-wifi NetworkWorkplace=workplace OptionalFeatures=optionalfeatures OtherUsers=otherusers PCSystemAutoPlay=autoplay PCSystemBluetooth=bluetooth PCSystemDeviceSettings=mousetouchpad PCSystemDevices=bluetooth PCSystemDisplay=display PasskeysManagement=passkeys-advancedoptions Personalization60813048=personalization-contextmenu PersonalizationTextInput=personalization-textinput PersonalizeCopilot=personalization-copilot PowerAndBattery=powersleep PrivacyAccountInfo=privacy-accountinfo PrivacyActivityHistory=privacy-activityhistory PrivacyAppDiagnostics=privacy-appdiagnostics PrivacyAppRequestedDownloads=privacy-automaticfiledownloads PrivacyBackgroundApps=privacy-backgroundapps PrivacyBroadFileSystemAccess=privacy-broadfilesystemaccess PrivacyCalendar=privacy-calendar PrivacyCallHistory=privacy-callhistory PrivacyContacts=privacy-contacts PrivacyCustomPeripherals=privacy-customdevices PrivacyDocuments=privacy-documents PrivacyDownloadsFolder=privacy-downloadsfolder PrivacyEmail=privacy-email PrivacyForegroundTextAccess=privacy-foregroundtextaccess PrivacyGaze=privacy-eyetracker PrivacyGeneral=privacy-general PrivacyGraphicsCaptureProgrammatic=privacy-graphicscaptureprogrammatic PrivacyGraphicsCaptureWithoutBorder=privacy-graphicscapturewithoutborder PrivacyHumanPresence=privacy-presencesensing PrivacyLocation=privacy-location PrivacyMessaging=privacy-messaging PrivacyMicrophone=privacy-microphone PrivacyMotionData=privacy-motion PrivacyMusicLibrary=privacy-musiclibrary PrivacyNotifications=privacy-notifications PrivacyPasskeys=privacy-passkeys PrivacyPersonalization=privacy-speechtyping PrivacyPhoneCall=privacy-phonecalls PrivacyPictures=privacy-pictures PrivacyRadios=privacy-radios PrivacySIUFSettings=privacy-feedback PrivacySpeech=privacy-speech PrivacySystemAIModels=privacy-systemaimodels PrivacyTasks=privacy-tasks PrivacyVideos=privacy-videos PrivacyVoiceActivation=privacy-voiceactivation PrivacyWebcam=privacy-webcam RadialController=wheel RationalizedSearchSettings=cortana-windowssearch RemoteDesktop=remotedesktop RestoreMusUpdate=windowsupdate RestoreOneBackup=backup RestoreRestore=recovery Resume=system-resume SearchIndex=cortana-windowssearch SearchPermissionsAndHistory=search-permissions SecurityBaselineCheck=security-baseline SecurityDeviceProtection=security-deviceprotection SecurityVirusThreat=security-virusandthreatprotection SharedExperiences=crossdevice SharedExperiences2=crossdevice SignInOptions=signinoptions Speech=speech Start=personalization-start Start2=personalization-start Startup=startupapps StorageSenseStorageOverview=storagesense SystemComponents=systemcomponents Taskbar=taskbar Themes=themes TimeRegionDateTime=dateandtime TimeRegionKeyboard=typing TimeRegionLanguage=regionlanguage TimeRegionSpelling=typing Troubleshoot=troubleshoot Usb=usb UserIntent=deviceusage Video=videoplayback WindowsDefender=windowsdefender WorkAccess=workplace YourFamilyGroup=family-group";

#[derive(Clone)]
pub struct Hit { pub name: String, pub id: String, main: bool, low: String, one: String, words: String, more: String, theirs: String }
static ALL: Mutex<Option<Arc<Vec<Hit>>>> = Mutex::new(None);

/// Small letters, one way to write what Arabic writes in several, words with a blank before each ("ال" counts for nothing)
fn plain(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for w in s.split(|c: char| !c.is_alphanumeric() && !('\u{64B}'..='\u{652}').contains(&c)) {
        let w: String = w.chars().filter(|c| !('\u{64B}'..='\u{652}').contains(c)).flat_map(|c| c.to_lowercase())
            .map(|c| match c { 'أ' | 'إ' | 'آ' => 'ا', 'ة' => 'ه', 'ى' => 'ي', c => c }).collect();
        if w.is_empty() { continue; }
        o.push(' ');
        o.push_str(w.strip_prefix("ال").filter(|r| r.chars().count() > 2).unwrap_or(&w));
    }
    o
}
impl Hit {
    fn new(name: &str, id: &str, main: bool, more: &str) -> Hit {
        let words = plain(name);
        Hit { name: name.into(), id: id.into(), main, low: name.to_lowercase(), one: words.replace(' ', ""), words, more: plain(more), theirs: String::new() }
    }
}
/// What you typed
pub struct Ask { low: String, one: String, words: Vec<String> }
impl Ask {
    pub fn new(q: &str) -> Ask { let p = plain(q); Ask { low: q.trim().to_lowercase(), one: p.replace(' ', ""), words: p.split_whitespace().map(|w| format!(" {w}")).collect() } }
    /// 0 begins with it, 1 one of its words does, 2 it is somewhere inside, 3 another word for it, 4 one Windows has for it, 9 no
    fn fits(&self, h: &Hit) -> u8 {
        if h.low.starts_with(&self.low) || !self.one.is_empty() && h.one.starts_with(&self.one) { return 0; }
        if self.words.is_empty() { return if h.low.contains(&self.low) { 2 } else { 9 }; }
        if self.words.iter().all(|w| h.words.contains(w.as_str())) { return 1; }
        if h.low.contains(&self.low) { return 2; }
        if self.one.chars().count() < 2 { return 9; }
        if self.words.iter().all(|w| h.words.contains(w.as_str()) || h.more.contains(w.as_str())) { return 3; }
        if !h.theirs.is_empty() && self.words.iter().all(|w| [&h.words, &h.more, &h.theirs].iter().any(|x| x.contains(w.as_str()))) { 4 } else { 9 }
    }
    /// A program: the lower the better, 99 no. "cmd" finds Command Prompt by its file
    pub fn program(&self, name: &str, id: &str) -> u8 {
        let file = id.rsplit(['\\', '/']).next().filter(|f| f.ends_with(".exe") || f.ends_with(".msc")).map_or("", |f| &f[..f.len() - 4]);
        let also = ALSO.iter().find(|x| x.0.eq_ignore_ascii_case(name)).map_or("", |x| x.1);
        match self.fits(&Hit::new(name, id, true, &format!("{file} {also}"))) { 0 => 0, 1 => 10, 2 => 20, 3 => 13, _ => 99 }
    }
    /// What Windows has, with its rank among the programs. Single settings only once you typed three letters, and the best of them
    pub fn windows(&self) -> Vec<(u8, Hit)> {
        let all = all();
        let mut l: Vec<(u8, &Hit)> = all.iter().filter(|h| h.main || self.one.chars().count() > 2)
            .filter_map(|h| Some((match (self.fits(h), h.main) { (0, true) => 1, (1, true) => 11, (2, true) => 21, (3, true) => 12, (0, _) => 14, (1, _) => 15, (4, _) => 16, (2, _) => 30, (3, _) => 31, _ => return None }, h))).collect();
        l.sort_by_key(|x| x.0);
        let mut n = 0;
        l.into_iter().filter(|x| { n += !x.1.main as usize; x.1.main || n <= 15 }).map(|(r, h)| (r, h.clone())).collect()
    }
}

/// Is it one of these, and not a file or a program? Then its sign
pub fn sign(id: &str) -> Option<char> {
    if let Some(x) = OWN.iter().find(|x| x.1 == id) { return Some(x.2); }
    (id.starts_with("ms-settings:") || id.starts_with("run:")).then_some('\u{E713}')
}
/// What stands at the right of its line
pub fn kind(id: &str) -> &'static str { if id.starts_with("shell:") { "FOLDER" } else if id.starts_with("ms-settings:") { "SETTING" } else { "WINDOWS" } }

fn all() -> Arc<Vec<Hit>> { ALL.lock().unwrap().get_or_insert_with(|| Arc::new(own())).clone() }
/// Some are not in every Windows: the Home edition has no group policy
fn own() -> Vec<Hit> {
    let sys = Path::new(&std::env::var("windir").unwrap_or_default()).join("System32");
    OWN.iter().filter(|x| x.1.contains(':') || sys.join(x.1).exists()).map(|x| Hit::new(x.0, x.1, true, x.3)).collect()
}
/// Reads Windows' own list of settings once, on the thread that reads the programs
pub fn read() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let l = both(own(), &list());
        *ALL.lock().unwrap() = Some(Arc::new(l));
    });
}
fn list() -> String {
    let d = Path::new(&std::env::var("windir").unwrap_or_default()).join(r"ImmersiveControlPanel\Settings");
    let l: Vec<_> = fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "xml")).collect();
    let mut best = String::new();
    for p in l { let t = fs::read_to_string(p).unwrap_or_default(); if t.contains("<PageID>") && (best.is_empty() || t.len() < best.len()) { best = t } }
    best
}
/// "@{windows?ms-resource://...}" is a text in the language of Windows
fn text(s: &str) -> String {
    if !s.starts_with('@') { return s.replace("&amp;", "&"); }
    let mut b = [0u16; 2048];
    let r = unsafe { windows_sys::Win32::UI::Shell::SHLoadIndirectString(wide(&s.replace("&amp;", "&")).as_ptr(), b.as_mut_ptr(), 2048, std::ptr::null_mut()) };
    if r < 0 { return String::new(); }
    String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(b.len())])
}
/// How a panel of the old kind is opened: Windows writes "Microsoft.Mouse\2" or a whole command
fn classic(d: &str) -> Option<String> {
    let low = d.to_lowercase();
    // help programs Windows no longer has, and the old Internet Explorer
    if ["msdt.exe", "inetcpl", "servermanager", "tabletpc", "ms-contact", "pwlauncher", "ntvdm", "internetoptions", "tabletpcsettings"].iter().any(|x| low.contains(x)) { return None; }
    if low.starts_with("microsoft.") {
        let (n, p) = d.split_once('\\').map_or((d, None), |(n, p)| (n, Some(p)));
        return Some(format!(r"run:%windir%\system32\control.exe /name {n}{}", p.map_or(String::new(), |p| format!(" /page {p}"))));
    }
    if low.starts_with("%windir%") || low.starts_with("%systemroot%") { return Some(format!("run:{d}")); }
    low.starts_with("shell:::").then(|| d.to_string())
}
fn both(mut l: Vec<Hit>, xml: &str) -> Vec<Hit> {
    let mains = l.len();
    let mut seen: HashSet<String> = l.iter().map(|h| h.one.clone()).collect();
    for x in xml.split("<SearchableContent").skip(1) {
        let head = x.split('>').next().unwrap_or("");
        // every setting is there twice, in an older wording too
        if head.contains(r#"ExcludeWithFeature="RemoveActionWords""#) || head.contains("OnRemoveActionWordsOff") { continue; }
        let get = |k: &str| x.split_once(&format!("<{k}>")).and_then(|y| y.1.split_once("</")).map_or("", |y| y.0.trim());
        let page = get("PageID").strip_prefix("SettingsPage").unwrap_or("");
        let id = match PAGES.split(' ').filter_map(|p| p.split_once('=')).find(|p| p.0 == page && !page.is_empty()) {
            Some(p) => format!("ms-settings:{}", p.1),
            None => match classic(&get("DeepLink").replace("&amp;", "&")) { Some(d) => d, None => continue },
        };
        let name = text(get("Description"));
        if name.is_empty() || name.starts_with('@') { continue; }
        let more = text(get("HighKeywords"));
        let whole = get("Filename").strip_prefix("AAA_SettingsPage").is_some_and(|f| f.strip_suffix("-2").unwrap_or(f) == page);
        // the page itself is there already: it learns its name and words in the language of Windows
        if let Some(h) = l[..mains].iter_mut().find(|h| whole && h.id == id) { h.theirs.push_str(&plain(&name)); h.theirs.push_str(&plain(&more)); continue; }
        let h = Hit::new(&name, &id, false, &more);
        if seen.insert(h.one.clone()) { l.push(h) }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    fn first(q: &str) -> Vec<String> { Ask::new(q).windows().into_iter().map(|x| x.1.name).collect() }
    #[test]
    fn settings_are_found() {
        let t = std::time::Instant::now();
        read();
        println!("{} in {:?}", all().len(), t.elapsed());
        assert!(OWN.iter().all(|x| sign(x.1).is_some()));
        for (q, want) in [("bluetooth", "Bluetooth and devices"), ("wifi", "Wi-Fi"), ("wi-fi", "Wi-Fi"), ("resolution", "Display"), ("dark mode", "Colors"), ("uninstall", "Installed apps"), ("add or remove", "Installed apps"),
            ("device man", "Device Manager"), ("update", "Windows Update"), ("mouse", "Mouse"), ("البلوتوث", "Bluetooth and devices"), ("بلوتوث", "Bluetooth and devices"), ("الشاشة", "Display"), ("الشاشه", "Display"), ("الصوت", "Sound"), ("تحديث", "Windows Update"), ("واي فاي", "Wi-Fi"), ("لغة", "Language and region"),
            ("hz", "Refresh rate"), ("restore point", "Create a restore point"), ("firewall", "Firewall"), ("recycle", "Recycle Bin"), ("downloads", "Downloads")] {
            let l = first(q);
            println!("{q}: {:?}", &l[..5.min(l.len())]);
            assert!(l.iter().take(3).any(|x| x == want), "{q} -> {:?}", &l[..8.min(l.len())]);
        }
        assert!(first("zzqqxx").is_empty());
        let t = std::time::Instant::now();
        for q in ["s", "so", "sou", "soun", "sound"] { first(q); }
        println!("five letters in {:?}", t.elapsed());
        let a = Ask::new("cmd");
        assert_eq!((a.program("Command Prompt", r"shell:AppsFolder\{1}\cmd.exe"), a.program("Discord", "x")), (13, 99));
        assert!(Ask::new("disc").program("Discord", "x") == 0 && Ask::new("regedit").program("Registry Editor", r"a\regedit.exe") == 13);
    }
    #[test]
    fn windows_words() {
        let x = r#"<SearchableContent><Filename>AAA_SettingsPageAudio</Filename><Path><PageID>SettingsPageAudio</PageID></Path><Description>Ton</Description><HighKeywords>Lautsprecher;Kopf</HighKeywords></SearchableContent>
            <SearchableContent IncludeWithFeature="RemoveActionWords"><Filename>AAA_A</Filename><PageID>SettingsPageAudio</PageID><Description>Mono</Description></SearchableContent>
            <SearchableContent ExcludeWithFeature="RemoveActionWords"><Filename>AAA_B</Filename><PageID>SettingsPageAudio</PageID><Description>Old wording</Description></SearchableContent>
            <SearchableContent><Filename>Classic_1</Filename><PageID>{1}</PageID><DeepLink>Microsoft.Mouse\2</DeepLink><Description>Zeiger</Description></SearchableContent>
            <SearchableContent><Filename>Classic_2</Filename><DeepLink>%windir%\system32\msdt.exe -id X</DeepLink><Description>Gone</Description></SearchableContent>"#;
        let l = both(vec![Hit::new("Sound", "ms-settings:sound", true, "audio")], x);
        assert_eq!(l.iter().map(|h| (h.name.as_str(), h.id.as_str())).collect::<Vec<_>>(), [("Sound", "ms-settings:sound"), ("Mono", "ms-settings:sound"), ("Zeiger", r"run:%windir%\system32\control.exe /name Microsoft.Mouse /page 2")]);
        assert_eq!((Ask::new("lautsp").fits(&l[0]), Ask::new("audi").fits(&l[0])), (4, 3));
    }
}
