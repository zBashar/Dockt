//! What the program says, in English and in Arabic. English is in the code, the Arabic for it is here. Whatever is
//! written on a window or a menu passes through `said`, so a line of the code needs no change to be translated.
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static ARABIC_ON: AtomicBool = AtomicBool::new(false);

/// "en", "ar", or anything else for the language of Windows.
pub fn choose(language: &str) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let arabic = match language {
        "ar" => true,
        "en" => false,
        _ => (unsafe { GetUserDefaultUILanguage() } & 0x3FF) == 1,
    };
    ARABIC_ON.store(arabic, Ordering::Relaxed);
}

/// Arabic is on: the words are Arabic and everything is laid out from right to left.
pub fn arabic() -> bool {
    ARABIC_ON.load(Ordering::Relaxed)
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| ARABIC.iter().copied().collect())
}

/// The same in the chosen language. What has no Arabic stays as it is: names of files, programs and songs.
pub fn said(english: &str) -> Cow<'_, str> {
    if arabic() && let Some(arabic) = table().get(english) { Cow::Borrowed(arabic) } else { Cow::Borrowed(english) }
}

/// With every `{}` filled in, in order.
pub fn with(english: &str, fill: &[&str]) -> String {
    let said = said(english);
    let mut out = String::new();
    let mut rest: &str = &said;
    for w in fill {
        let Some((before, after)) = rest.split_once("{}") else { break };
        out += before;
        out += w;
        rest = after;
    }
    out + rest
}

const ARABIC: &[(&str, &str)] = &[
    // ---- the bar and its menu
    ("Look", "المظهر"),
    ("Light or dark", "فاتح أو داكن"),
    ("As Windows", "كما في ويندوز"),
    ("Light", "فاتح"),
    ("Dark", "داكن"),
    ("Bar at the top of the screen", "الشريط في أعلى الشاشة"),
    ("Processor and memory on the bar", "المعالج والذاكرة على الشريط"),
    ("Seconds on the clock", "الثواني في الساعة"),
    ("Widgets", "الأدوات"),
    ("Town of the second clock", "مدينة الساعة الثانية"),
    ("Make it yours: looks, widgets and their order...", "خصّصه: المظاهر والأدوات وترتيبها..."),
    ("Keep the PC awake", "إبقاء الحاسوب مستيقظًا"),
    ("Alt+Tab with live cards", "Alt+Tab ببطاقات حيّة"),
    ("The Windows key opens the search", "مفتاح ويندوز يفتح البحث"),
    ("Put the taskbar of Windows away", "إخفاء شريط مهام ويندوز"),
    ("Start with Windows", "التشغيل مع ويندوز"),
    ("Get test versions too", "استلام النسخ التجريبية أيضًا"),
    ("Look for updates ({})", "البحث عن تحديثات ({})"),
    ("Looking for updates...", "جارٍ البحث عن تحديثات..."),
    ("This is the newest version ({})", "هذه أحدث نسخة ({})"),
    ("Version {} is ready", "النسخة {} جاهزة"),
    ("A new version is ready", "نسخة جديدة جاهزة"),
    ("Care for an OLED screen", "العناية بشاشة OLED"),
    ("The update page could not be reached", "تعذّر الوصول إلى صفحة التحديث"),
    ("The update was damaged and was not used", "التحديث تالف ولم يُستخدم"),
    ("The update could not be put in place", "تعذّر تثبيت التحديث"),
    ("Task Manager", "مدير المهام"),
    ("Quit {} and bring the taskbar back", "إغلاق {} وإعادة شريط المهام"),
    ("Open", "فتح"),
    ("New window", "نافذة جديدة"),
    ("Close window", "إغلاق النافذة"),
    ("Close all windows", "إغلاق كل النوافذ"),
    ("Previous", "السابق"),
    ("Next", "التالي"),
    ("Play", "تشغيل"),
    ("Pause", "إيقاف مؤقت"),
    ("Timer for {} minutes", "مؤقّت لمدة {} دقيقة"),
    ("Stop the timer", "إيقاف المؤقّت"),
    ("Timer", "المؤقّت"),
    ("The timer is done", "انتهى المؤقّت"),
    ("Weather: press the Windows key and type \"weather\" and a town", "الطقس: اضغط مفتاح ويندوز واكتب \"الطقس\" ثم اسم مدينة"),
    ("Money: press the Windows key and type \"rate usd sar\"", "العملات: اضغط مفتاح ويندوز واكتب \"سعر usd sar\""),
    ("Weather of {}", "طقس {}"),
    ("What {} is worth", "سعر {}"),
    // ---- the small widgets
    ("{} to do", "{} مهام"),
    ("1 file", "ملف واحد"),
    ("{} files", "{} ملفات"),
    ("Awake", "مستيقظ"),
    ("on", "مفعّل"),
    ("Net", "الشبكة"),
    ("Disk", "القرص"),
    ("{} GB free", "{} غ.ب متاحة"),
    ("On for", "يعمل منذ"),
    ("Hijri", "هجري"),
    ("Week", "الأسبوع"),
    ("week {}", "الأسبوع {}"),
    ("Day · Year", "اليوم · السنة"),
    ("The day, the month and the week", "اليوم والشهر ورقم الأسبوع"),
    ("How much of the day and the year has passed", "كم مضى من اليوم ومن السنة"),
    ("Year", "السنة"),
    ("Memory", "الذاكرة"),
    ("Address", "العنوان"),
    ("Ping", "الاستجابة"),
    ("no answer", "لا ردّ"),
    ("empty", "فارغة"),
    ("CPU", "المعالج"),
    ("RAM", "الذاكرة"),
    ("Weather", "الطقس"),
    ("What money is worth", "أسعار العملات"),
    ("A second clock", "ساعة ثانية"),
    ("Speed of the network", "سرعة الشبكة"),
    ("Free room on the disk", "المساحة المتاحة على القرص"),
    ("How long the PC has been on", "مدة تشغيل الحاسوب"),
    ("The day and the month", "اليوم والشهر"),
    ("The Hijri date", "التاريخ الهجري"),
    ("The number of the week", "رقم الأسبوع"),
    ("How much of the year has passed", "ما مضى من السنة"),
    ("Memory in use", "الذاكرة المستخدمة"),
    ("This PC's address on the network", "عنوان الحاسوب على الشبكة"),
    ("How fast the internet answers", "سرعة استجابة الإنترنت"),
    ("What lies in the Recycle Bin", "محتوى سلة المحذوفات"),
    ("Sunrise and sunset", "الشروق والغروب"),
    ("The next prayer", "الصلاة القادمة"),
    ("The moon", "القمر"),
    ("How much of the day has passed", "ما مضى من اليوم"),
    ("Time at the screen today", "الوقت أمام الشاشة اليوم"),
    ("How long the battery lasts", "المدة المتبقية للبطارية"),
    ("How loud the sound is", "مستوى الصوت"),
    ("Sunrise", "الشروق"),
    ("Sunset", "الغروب"),
    ("Fajr", "الفجر"),
    ("Dhuhr", "الظهر"),
    ("Asr", "العصر"),
    ("Maghrib", "المغرب"),
    ("Isha", "العشاء"),
    ("New moon", "محاق"),
    ("Waxing crescent", "هلال متزايد"),
    ("First quarter", "تربيع أول"),
    ("Waxing gibbous", "أحدب متزايد"),
    ("Full moon", "بدر"),
    ("Waning gibbous", "أحدب متناقص"),
    ("Last quarter", "تربيع أخير"),
    ("Waning crescent", "هلال متناقص"),
    ("Day", "اليوم"),
    ("Screen", "الشاشة"),
    // ---- "Make it yours"
    ("Make it yours", "خصّصه"),
    ("Back to the look before", "العودة إلى المظهر السابق"),
    ("Good night", "طاب مساؤك"),
    ("{} waiting", "{} بالانتظار"),
    ("Pinned", "المثبّتة"),
    ("Recent", "الأخيرة"),
    ("Login code", "رمز الدخول"),
    ("move", "تنقّل"),
    ("choose", "اختيار"),
    ("Open as administrator", "فتح كمسؤول"),
    ("Open file location", "فتح موقع الملف"),
    ("Copy path", "نسخ المسار"),
    ("Copy", "نسخ"),
    ("Start", "بدء"),
    ("Choose", "اختيار"),
    ("Type to find a window", "اكتب للبحث عن نافذة"),
    ("next", "التالي"),
    ("jump", "انتقال"),
    ("close", "إغلاق"),
    ("cancel", "إلغاء"),
    ("Good morning", "صباح الخير"),
    ("Good afternoon", "مساء الخير"),
    ("Good evening", "مساء الخير"),
    ("{} left", "المتبقي {}"),
    ("Nothing to do", "لا مهام"),
    ("Island", "الجزيرة"),
    ("Light or dark as Windows", "فاتح أو داكن كما في ويندوز"),
    ("On the bar  ·  pull a line to move it", "على الشريط  ·  اسحب سطرًا لتحريكه"),
    ("Nothing yet. Press one on the right.", "لا شيء بعد. اختر واحدة من القائمة المجاورة."),
    ("Add to the bar", "أضف إلى الشريط"),
    ("Left", "يسار"),
    ("Right", "يمين"),
    ("Clock of {}  ·  press for the next town", "ساعة {}  ·  اضغط للمدينة التالية"),
    ("{} to {} of {}  ·  the wheel shows the rest", "{} إلى {} من {}  ·  العجلة تُظهر البقية"),
    ("Weather and money: press the Windows key, then type \"weather Riyadh\" or \"rate usd sar\".", "الطقس والعملات: اضغط مفتاح ويندوز ثم اكتب \"الطقس الرياض\" أو \"سعر usd sar\"."),
    ("Switches", "المفاتيح"),
    ("Bar at the top", "الشريط في الأعلى"),
    ("Processor and memory", "المعالج والذاكرة"),
    ("Words of the song, from lrclib.net", "كلمات الأغنية من lrclib.net"),
    ("Notifications and login codes on the bar", "الإشعارات ورموز الدخول على الشريط"),
    ("Timers and notifications in the song pill", "المؤقتات والإشعارات في كبسولة الأغنية"),
    ("Code {}", "الرمز {}"),
    ("press to copy", "اضغط للنسخ"),
    ("copied", "تم النسخ"),
    ("Language", "اللغة"),
    ("Language as Windows", "اللغة كما في ويندوز"),
    ("The icons by the clock of Windows", "أيقونات ويندوز بجانب الساعة"),
    // ---- the search
    ("Programs, files, settings, a sum, or \"timer 10 min\"", "برامج، ملفات، إعدادات، عملية حسابية، أو \"مؤقت 10 دقائق\""),
    ("Nothing with that name", "لا شيء بهذا الاسم"),
    ("Program", "برنامج"),
    ("Settings", "الإعدادات"),
    ("This PC", "هذا الحاسوب"),
    ("Enter copies it", "Enter ينسخه"),
    ("Copied", "تم النسخ"),
    ("Enter twice", "Enter مرتين"),
    ("Enter again to do it", "اضغط Enter مرة أخرى للتنفيذ"),
    ("Counts down in the pill", "عدّ تنازلي في وسط الشريط"),
    ("From Open-Meteo", "من Open-Meteo"),
    ("From the free currency list", "من قائمة العملات المجانية"),
    ("Kept in the pill until it is done", "تبقى في وسط الشريط حتى تُنجز"),
    ("Weather of {} on the bar", "طقس {} على الشريط"),
    ("{} in {} on the bar", "{} بعملة {} على الشريط"),
    ("To do: {}", "مهمة: {}"),
    ("Timer for {}", "مؤقّت لمدة {}"),
    ("Focus for {}", "تركيز لمدة {}"),
    ("Lock", "قفل"),
    ("Sleep", "سكون"),
    ("Restart", "إعادة التشغيل"),
    ("Shut down", "إيقاف التشغيل"),
    ("Display", "الشاشة"),
    ("Sound", "الصوت"),
    ("Bluetooth and devices", "البلوتوث والأجهزة"),
    ("Network and internet", "الشبكة والإنترنت"),
    ("Personalization", "التخصيص"),
    ("Background", "الخلفية"),
    ("Colours", "الألوان"),
    ("Apps", "التطبيقات"),
    ("Default apps", "التطبيقات الافتراضية"),
    ("Startup apps", "تطبيقات بدء التشغيل"),
    ("Windows Update", "تحديث ويندوز"),
    ("Power and battery", "الطاقة والبطارية"),
    ("Storage", "التخزين"),
    ("Notifications", "الإشعارات"),
    ("Mouse", "الفأرة"),
    ("Keyboard and typing", "لوحة المفاتيح والكتابة"),
    ("Language and region", "اللغة والمنطقة"),
    ("Date and time", "التاريخ والوقت"),
    ("Accounts", "الحسابات"),
    ("Privacy and security", "الخصوصية والأمان"),
    ("About this PC", "حول هذا الحاسوب"),
    // ---- the pill's panel, the pictures of windows, Alt+Tab
    ("To do", "المهام"),
    ("Shelf", "الرف"),
    ("{}  ·  {} more", "{}  ·  و{} أخرى"),
    ("Stop", "إيقاف"),
    ("{} min", "{} د"),
    ("No picture of this window yet", "لا صورة لهذه النافذة بعد"),
    ("No window with that name", "لا نافذة بهذا الاسم"),
];
