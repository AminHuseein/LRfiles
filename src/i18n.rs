//! Localization for LRfiles.
//!
//! Every user-visible string lives here in both English and Arabic.
//! The `Msg` enum makes missing translations a compile error, and a unit
//! test asserts that the two languages actually differ and that the Arabic
//! strings contain Arabic text.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Ar,
}

impl Lang {
    pub fn is_rtl(self) -> bool {
        matches!(self, Lang::Ar)
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ar => "ar",
        }
    }

    pub fn from_code(s: &str) -> Lang {
        if s.to_ascii_lowercase().starts_with("ar") {
            Lang::Ar
        } else {
            Lang::En
        }
    }

    /// Language implied by the environment, used on first launch.
    pub fn from_env() -> Lang {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                if !v.is_empty() {
                    return Lang::from_code(&v);
                }
            }
        }
        Lang::En
    }

    pub fn other(self) -> Lang {
        match self {
            Lang::En => Lang::Ar,
            Lang::Ar => Lang::En,
        }
    }
}

macro_rules! messages {
    ($( $variant:ident => ($en:expr, $ar:expr) ),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Msg {
            $($variant),*
        }

        impl Msg {
            pub fn en(self) -> &'static str {
                match self { $(Msg::$variant => $en),* }
            }

            pub fn ar(self) -> &'static str {
                match self { $(Msg::$variant => $ar),* }
            }
        }

        /// Every message, for tests and tooling.
        pub const ALL_MESSAGES: &[Msg] = &[$(Msg::$variant),*];
    };
}

messages! {
    AppName            => ("LRfiles", "ملفات LR"),
    About              => ("About", "حول"),
    AboutTitle         => ("About LRfiles", "حول ملفات LR"),
    AboutText          => (
        "A Windows Explorer–style file manager for Linux, with complete Arabic support.",
        "مدير ملفات بأسلوب مستكشف Windows لنظام Linux، مع دعم كامل للغة العربية."
    ),
    OK                 => ("OK", "موافق"),
    Cancel             => ("Cancel", "إلغاء"),
    Close              => ("Close", "إغلاق"),
    Yes                => ("Yes", "نعم"),
    No                 => ("No", "لا"),
    Apply              => ("Apply", "تطبيق"),

    Back               => ("Back", "رجوع"),
    Forward            => ("Forward", "تقدّم"),
    Up                 => ("Up", "أعلى"),
    Refresh            => ("Refresh", "تحديث"),
    Search             => ("Search", "بحث"),

    QuickAccess        => ("Quick access", "الوصول السريع"),
    Home               => ("Home", "الرئيسية"),
    Desktop            => ("Desktop", "سطح المكتب"),
    Documents          => ("Documents", "المستندات"),
    Downloads          => ("Downloads", "التنزيلات"),
    Pictures           => ("Pictures", "الصور"),
    Music              => ("Music", "الموسيقى"),
    Videos             => ("Videos", "الفيديوهات"),
    ThisPC             => ("This PC", "هذا الكمبيوتر"),
    DevicesDrives      => ("Devices and drives", "الأجهزة ومحركات الأقراص"),
    Trash              => ("Recycle Bin", "سلة المحذوفات"),
    FileSystem         => ("File System", "نظام الملفات"),
    Folders            => ("Folders", "المجلدات"),
    Drives             => ("Drives", "محركات الأقراص"),
    ShowUnmountedDrives => ("Show unmounted drives", "إظهار محركات الأقراص غير المُحمَّلة"),
    NotMounted         => ("Not mounted", "غير مُحمَّل"),
    Mount              => ("Mount", "تحميل"),
    Unmount            => ("Unmount", "إلغاء التحميل"),
    Mounting           => ("Mounting…", "جارٍ التحميل…"),
    Eject              => ("Eject", "إخراج"),
    ErrMount           => ("Couldn't mount the drive.", "تعذّر تحميل محرك الأقراص."),
    ErrUnmount         => ("Couldn't unmount the drive.", "تعذّر إلغاء تحميل محرك الأقراص."),
    DriveLocalDisk     => ("Local disk", "قرص محلي"),
    DriveRemovable     => ("Removable drive", "محرك أقراص قابل للإزالة"),
    DriveOptical       => ("Optical drive", "محرك أقراص ضوئية"),
    ChipWindows        => ("Windows", "ويندوز"),
    ChipRemovable      => ("Removable", "قابل للإزالة"),
    Device             => ("Device", "الجهاز"),
    FileSystemType     => ("File system", "نظام الملفات"),
    FreeSpace          => ("Free space", "المساحة المتاحة"),
    Capacity           => ("Capacity", "السعة"),
    Model              => ("Model", "الطراز"),

    Open               => ("Open", "فتح"),
    OpenNewTab         => ("Open in new tab", "فتح في علامة تبويب جديدة"),
    OpenNewWindow      => ("Open in new window", "فتح في نافذة جديدة"),
    OpenTerminal       => ("Open in Terminal", "فتح في الطرفية"),
    CopyAsPath         => ("Copy as path", "نسخ المسار"),
    Cut                => ("Cut", "قص"),
    Copy               => ("Copy", "نسخ"),
    Paste              => ("Paste", "لصق"),
    Rename             => ("Rename", "إعادة تسمية"),
    Delete             => ("Delete", "حذف"),
    DeletePermanent    => ("Delete permanently", "حذف نهائيًا"),
    Properties         => ("Properties", "خصائص"),
    Restore            => ("Restore", "استعادة"),
    EmptyTrash         => ("Empty Recycle Bin", "إفراغ سلة المحذوفات"),

    New                => ("New", "جديد"),
    NewFolder          => ("New folder", "مجلد جديد"),
    NewTab             => ("New tab", "علامة تبويب جديدة"),
    NewWindow          => ("New window", "نافذة جديدة"),
    CloseTab           => ("Close tab", "إغلاق علامة التبويب"),
    SelectAll          => ("Select all", "تحديد الكل"),

    SortBy             => ("Sort by", "ترتيب حسب"),
    View               => ("View", "عرض"),
    Ascending          => ("Ascending", "تصاعدي"),
    Descending         => ("Descending", "تنازلي"),
    Name               => ("Name", "الاسم"),
    DateModified       => ("Date modified", "تاريخ التعديل"),
    Type               => ("Type", "النوع"),
    Size               => ("Size", "الحجم"),
    Details            => ("Details", "تفاصيل"),
    LargeIcons         => ("Large icons", "أيقونات كبيرة"),
    List               => ("List", "قائمة"),
    HiddenItems        => ("Hidden items", "العناصر المخفية"),

    Language           => ("Language", "اللغة"),
    English            => ("English", "الإنجليزية"),
    Arabic             => ("Arabic", "العربية"),
    Theme              => ("Theme", "المظهر"),
    Light              => ("Light", "فاتح"),
    Dark               => ("Dark", "داكن"),
    Amoled             => ("AMOLED", "AMOLED (أسود)"),
    System             => ("System", "النظام"),
    More               => ("More", "المزيد"),
    StartupLocation    => ("Startup location", "موقع البدء"),
    LastFolder         => ("Last opened folder", "آخر مجلد تم فتحه"),
    SelectNone         => ("Select none", "إلغاء تحديد الكل"),
    InvertSelection    => ("Invert selection", "عكس التحديد"),
    FileExtensions     => ("Show file name extensions", "إظهار امتدادات أسماء الملفات"),
    ClickItemsAsFollows => ("Click items as follows", "سلوك النقر على العناصر"),
    SingleClickOpen    => ("Single-click to open an item (point to select)", "النقر المفرد لفتح العنصر (الإشارة للتحديد)"),
    DoubleClickOpen    => ("Double-click to open an item (single-click to select)", "النقر المزدوج لفتح العنصر (النقر المفرد للتحديد)"),
    Undo               => ("Undo", "تراجع"),
    DuplicateTab       => ("Duplicate tab", "تكرار علامة التبويب"),
    CloseOtherTabs     => ("Close other tabs", "إغلاق علامات التبويب الأخرى"),
    CloseTabsRight     => ("Close tabs to the right", "إغلاق علامات التبويب إلى اليمين"),
    ReopenClosedTab    => ("Reopen closed tab", "إعادة فتح علامة التبويب المغلقة"),
    QuickLook          => ("Quick Look", "معاينة سريعة"),
    NoPreview          => ("No preview available.", "لا تتوفر معاينة."),
    CompressZip        => ("Compress to ZIP", "ضغط إلى ZIP"),
    ExtractHere        => ("Extract here", "استخراج هنا"),
    Compressing        => ("Compressing…", "جارٍ الضغط…"),
    Extracting         => ("Extracting…", "جارٍ الاستخراج…"),
    ErrCompress        => ("Couldn't compress the items.", "تعذّر ضغط العناصر."),
    ErrExtract         => ("Couldn't extract the archive.", "تعذّر استخراج الأرشيف."),
    ArchiveName        => ("Archive", "أرشيف"),

    TypeFolder         => ("File folder", "مجلد ملفات"),
    TypeFile           => ("File", "ملف"),
    TypeText           => ("Text document", "مستند نصي"),
    TypeMarkdown       => ("Markdown document", "مستند Markdown"),
    TypePdf            => ("PDF document", "مستند PDF"),
    TypeImage          => ("Image", "صورة"),
    TypeAudio          => ("Audio file", "ملف صوتي"),
    TypeVideo          => ("Video file", "ملف فيديو"),
    TypeArchive        => ("Compressed folder", "مجلد مضغوط"),
    TypeDiscImage      => ("Disc image file", "ملف صورة قرص"),
    TypePackage        => ("Package file", "ملف حزمة"),
    TypeWord           => ("Word document", "مستند Word"),
    TypeExcel          => ("Excel worksheet", "ورقة عمل Excel"),
    TypeCsv            => ("CSV file", "ملف CSV"),
    TypePowerPoint     => ("PowerPoint presentation", "عرض PowerPoint تقديمي"),
    TypeHtml           => ("HTML document", "مستند HTML"),
    TypeCode           => ("Source file", "ملف شيفرة مصدرية"),
    TypeApp            => ("Application", "تطبيق"),
    TypeShortcut       => ("Shortcut", "اختصار"),
    TypeFont           => ("Font file", "ملف خطوط"),

    ErrTitle           => ("Error", "خطأ"),
    ErrNotFound        => ("The location could not be found.", "تعذّر العثور على الموقع."),
    ErrPermission      => ("You don't have permission to access this location.", "ليس لديك إذن للوصول إلى هذا الموقع."),
    ErrExists          => ("An item with this name already exists.", "يوجد عنصر بالاسم نفسه بالفعل."),
    ErrInvalidName     => ("The name isn't valid.", "الاسم غير صالح."),
    ErrEmptyName       => ("The name can't be empty.", "لا يمكن أن يكون الاسم فارغًا."),
    ErrSlash           => ("The name can't contain “/”.", "لا يمكن أن يحتوي الاسم على «/»."),
    ErrGeneric         => ("The operation couldn't be completed.", "تعذّر إتمام العملية."),
    ErrOpen            => ("Couldn't open the item.", "تعذّر فتح العنصر."),
    ErrCopyIntoSelf    => ("You can't copy or move a folder into itself.", "لا يمكن نسخ مجلد أو نقله إلى داخله."),
    ErrTrash           => ("Couldn't move the item to the Recycle Bin.", "تعذّر نقل العنصر إلى سلة المحذوفات."),
    ErrRestore         => ("Couldn't restore the item.", "تعذّرت استعادة العنصر."),
    ErrCreateFolder    => ("Couldn't create the folder.", "تعذّر إنشاء المجلد."),
    ErrRename          => ("Couldn't rename the item.", "تعذّرت إعادة تسمية العنصر."),
    ErrDelete          => ("Couldn't delete the item.", "تعذّر حذف العنصر."),
    ErrEmptyTrash      => ("Couldn't empty the Recycle Bin.", "تعذّر إفراغ سلة المحذوفات."),
    ErrUnsupported     => ("This action isn't supported here.", "هذا الإجراء غير مدعوم هنا."),

    EmptyFolder        => ("This folder is empty.", "هذا المجلد فارغ."),
    TrashEmpty         => ("The Recycle Bin is empty.", "سلة المحذوفات فارغة."),
    NoResults          => ("No items match your search.", "لا توجد عناصر تطابق بحثك."),
    Searching          => ("Searching…", "جارٍ البحث…"),
    SearchLimit        => ("Showing the first 5,000 results.", "يتم عرض أول 5000 نتيجة."),
    SearchResults      => ("Search results", "نتائج البحث"),
    Loading            => ("Loading…", "جارٍ التحميل…"),
    Canceling          => ("Canceling…", "جارٍ الإلغاء…"),

    Preparing          => ("Preparing…", "جارٍ التحضير…"),
    Copying            => ("Copying…", "جارٍ النسخ…"),
    Moving             => ("Moving…", "جارٍ النقل…"),
    Deleting           => ("Deleting…", "جارٍ الحذف…"),
    OperationDone      => ("Done.", "تم."),
    OperationCanceled  => ("Operation canceled.", "تم إلغاء العملية."),

    ConfirmDeleteTitle => ("Delete items?", "حذف العناصر؟"),
    ConfirmPermanentDeleteTitle => ("Delete permanently?", "حذف نهائيًا؟"),
    MoveToRecycleBin   => ("Move to Recycle Bin", "نقل إلى سلة المحذوفات"),
    RestoreLaterHint   => (
        "You can restore them later from the Recycle Bin.",
        "يمكنك استعادتها لاحقًا من سلة المحذوفات."
    ),
    CannotUndo         => (
        "This action cannot be undone.",
        "لا يمكن التراجع عن هذا الإجراء."
    ),
    CannotUndoWarning  => (
        "This action cannot be undone. These items will not go to the Recycle Bin.",
        "لا يمكن التراجع عن هذا الإجراء. لن تُنقل هذه العناصر إلى سلة المحذوفات."
    ),
    EmptyTrashTitle    => ("Empty Recycle Bin", "إفراغ سلة المحذوفات"),
    EmptyTrashQ        => (
        "Permanently delete all items in the Recycle Bin?",
        "هل تريد حذف جميع عناصر سلة المحذوفات نهائيًا؟"
    ),

    ConflictTitle      => ("File conflict", "تعارض في الملفات"),
    Replace            => ("Replace", "استبدال"),
    Skip               => ("Skip", "تخطي"),
    KeepBoth           => ("Keep both", "الاحتفاظ بكليهما"),

    NewName            => ("New name", "الاسم الجديد"),
    Location           => ("Location", "الموقع"),
    Created            => ("Created", "تاريخ الإنشاء"),
    Accessed           => ("Accessed", "تاريخ الوصول"),
    Permissions        => ("Permissions", "الأذونات"),
    Owner              => ("Owner", "المالك"),
    Contains           => ("Contains", "يحتوي على"),
    Calculating        => ("Calculating…", "جارٍ الحساب…"),
    DeletedOn          => ("Date deleted", "تاريخ الحذف"),
    OriginalLocation   => ("Original location", "الموقع الأصلي"),

    GeneralTab         => ("General", "عام"),
    Checksums          => ("Checksums", "قيم التحقق"),
    Modified           => ("Modified", "آخر تعديل"),
    OpenWith           => ("Open with", "فتح باستخدام"),
    Change             => ("Change…", "تغيير…"),
    NoApplication      => ("No application", "لا يوجد تطبيق"),
    SizeOnDisk         => ("Size on disk", "الحجم على القرص"),
    AccessPermissions  => ("Access Permissions", "أذونات الوصول"),
    Group              => ("Group", "المجموعة"),
    Others             => ("Others", "الآخرون"),
    AllowExecute       => ("Allow executing file as program", "السماح بتنفيذ الملف كبرنامج"),
    AdvancedPermissions => ("Advanced Permissions", "أذونات متقدمة"),
    Ownership          => ("Ownership", "الملكية"),
    User               => ("User", "المستخدم"),
    CanViewModify      => ("Can View & Modify", "يمكنه العرض والتعديل"),
    CanViewOnly        => ("Can View Only", "يمكنه العرض فقط"),
    CanModifyOnly      => ("Can Modify Only", "يمكنه التعديل فقط"),
    NoAccess           => ("No Access", "بدون وصول"),
    Read               => ("Read", "قراءة"),
    Write              => ("Write", "كتابة"),
    Execute            => ("Execute", "تنفيذ"),
    SetUid             => ("Set user ID (SUID)", "تعيين معرّف المستخدم (SUID)"),
    SetGid             => ("Set group ID (SGID)", "تعيين معرّف المجموعة (SGID)"),
    StickyBit          => ("Sticky bit", "بت الاستمرارية"),
    ChecksumsIntro     => (
        "Copy and paste a checksum in the field below. A checksum is usually provided by the website you downloaded this file from.",
        "انسخ قيمة التحقق (Checksum) والصقها في الحقل أدناه. عادةً ما يوفّر الموقع الذي نزّلت منه الملف هذه القيمة."
    ),
    ExpectedChecksum   => (
        "Expected checksum (MD5, SHA1, SHA256 or SHA512)",
        "قيمة التحقق المتوقعة (MD5 أو SHA1 أو SHA256 أو SHA512)"
    ),
    Calculate          => ("Calculate", "احسب"),
    ChecksumMatches    => ("Checksum matches", "قيمة التحقق مطابقة"),
    ChecksumMismatch   => ("Checksum does not match", "قيمة التحقق غير مطابقة"),
    ChecksumFolderNote => ("Checksums can only be calculated for files.", "يمكن حساب قيم التحقق للملفات فقط."),
    ChecksumError      => ("Couldn't calculate the checksum.", "تعذّر حساب قيمة التحقق."),
    Tags               => ("Tags", "الوسوم"),
    TagsPlaceholder    => ("Add tags, separated by commas", "أضف وسومًا مفصولة بفواصل"),
    Rating             => ("Rating", "التقييم"),
    Comment            => ("Comment", "تعليق"),
    OpenWithTitle      => ("Open With", "فتح باستخدام"),
    ErrPermissions     => ("Couldn't change the permissions.", "تعذّر تغيير الأذونات."),
    ErrOwnership       => ("Couldn't change the ownership.", "تعذّر تغيير المالك."),
    ErrMetadata        => ("Couldn't save the tags, rating or comment.", "تعذّر حفظ الوسوم أو التقييم أو التعليق."),

    Restored           => ("Restored.", "تمت الاستعادة."),
    TrashEmptied       => ("Recycle Bin emptied.", "تم إفراغ سلة المحذوفات."),
    PathCopied         => ("Path copied.", "تم نسخ المسار."),

    Minimize           => ("Minimize", "تصغير"),
    Maximize           => ("Maximize", "تكبير"),
    WindowRestore      => ("Restore", "استعادة"),
    Address            => ("Address", "العنوان"),
}

/// Translate a message.
pub fn t(lang: Lang, msg: Msg) -> &'static str {
    match lang {
        Lang::En => msg.en(),
        Lang::Ar => msg.ar(),
    }
}

/// "1 item", "5 items", "عنصر واحد", "5 عناصر", ...
pub fn items(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => {
            if n == 1 {
                "1 item".to_string()
            } else {
                format!("{n} items")
            }
        }
        Lang::Ar => match n {
            0 => "لا عناصر".to_string(),
            1 => "عنصر واحد".to_string(),
            2 => "عنصران".to_string(),
            3..=10 => format!("{n} عناصر"),
            _ => format!("{n} عنصرًا"),
        },
    }
}

/// "1 item selected", "3 items selected", ...
pub fn selected(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => {
            if n == 1 {
                "1 item selected".to_string()
            } else {
                format!("{n} items selected")
            }
        }
        Lang::Ar => match n {
            0 => "لم يتم تحديد أي عنصر".to_string(),
            1 => "تم تحديد عنصر واحد".to_string(),
            2 => "تم تحديد عنصرين".to_string(),
            3..=10 => format!("تم تحديد {n} عناصر"),
            _ => format!("تم تحديد {n} عنصرًا"),
        },
    }
}

/// "2 of 12 items selected" — selection count out of the current folder.
pub fn selected_of(lang: Lang, selected_count: u64, total: u64) -> String {
    match lang {
        Lang::En => {
            if total == 1 {
                format!("{selected_count} of 1 item selected")
            } else {
                format!("{selected_count} of {total} items selected")
            }
        }
        Lang::Ar => match total {
            0 | 1 | 2 => format!("تم تحديد {} من {}", selected_count, items(lang, total)),
            3..=10 => format!("تم تحديد {} من {total} عناصر", selected_count),
            _ => format!("تم تحديد {} من {total} عنصرًا", selected_count),
        },
    }
}

pub fn confirm_move_to_trash(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!("Move {} to the Recycle Bin?", items(lang, n)),
        Lang::Ar => format!("هل تريد نقل {} إلى سلة المحذوفات؟", items(lang, n)),
    }
}

pub fn confirm_permanent_delete(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!("Permanently delete {}?", items(lang, n)),
        Lang::Ar => format!("هل تريد حذف {} نهائيًا؟", items(lang, n)),
    }
}

pub fn conflict_message(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!(
            "The destination already contains {} with the same name.",
            items(lang, n)
        ),
        Lang::Ar => format!(
            "يحتوي المجلد الوجهة بالفعل على {} بالاسم نفسه.",
            items(lang, n)
        ),
    }
}

pub fn search_results_in(lang: Lang, name: &str) -> String {
    match lang {
        Lang::En => format!("Search results in “{name}”"),
        Lang::Ar => format!("نتائج البحث في «{name}»"),
    }
}

pub fn free_of(lang: Lang, free: &str, total: &str) -> String {
    match lang {
        Lang::En => format!("{free} free of {total}"),
        Lang::Ar => format!("متاح {free} من {total}"),
    }
}

pub fn free_short(lang: Lang, free: &str) -> String {
    match lang {
        Lang::En => format!("{free} free"),
        Lang::Ar => format!("{free} متاح"),
    }
}

pub fn properties_of(lang: Lang, name: &str) -> String {
    match lang {
        Lang::En => format!("Properties: {name}"),
        Lang::Ar => format!("خصائص: {name}"),
    }
}

pub fn about_version(lang: Lang, version: &str) -> String {
    match lang {
        Lang::En => format!("Version {version}"),
        Lang::Ar => format!("الإصدار {version}"),
    }
}

pub fn ext_file(lang: Lang, ext: &str) -> String {
    match lang {
        Lang::En => format!("{ext} file"),
        Lang::Ar => format!("ملف {ext}"),
    }
}

pub fn copied(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!("Copied {}", items(lang, n)),
        Lang::Ar => format!("تم نسخ {}", items(lang, n)),
    }
}

pub fn moved(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!("Moved {}", items(lang, n)),
        Lang::Ar => format!("تم نقل {}", items(lang, n)),
    }
}

pub fn deleted(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!("Deleted {}", items(lang, n)),
        Lang::Ar => format!("تم حذف {}", items(lang, n)),
    }
}

/// Default name for an unlabelled drive, in decimal units like drive vendors
/// (a 500 GB stick reads 500 GB).
pub fn drive_default_name(lang: Lang, bytes: u64) -> String {
    if bytes == 0 {
        return match lang {
            Lang::En => "Drive".to_string(),
            Lang::Ar => "محرك أقراص".to_string(),
        };
    }
    let mut value = bytes as f64 / 1e9;
    let (unit_en, unit_ar) = if value >= 1000.0 {
        value /= 1000.0;
        ("TB", "ت.ب")
    } else {
        ("GB", "غ.ب")
    };
    let text = if value >= 10.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    let text = text.strip_suffix(".0").unwrap_or(&text).to_string();
    match lang {
        Lang::En => format!("{text} {unit_en} drive"),
        Lang::Ar => format!("محرك أقراص {text} {unit_ar}"),
    }
}

/// Subtitle for a drive that is present but not mounted.
pub fn not_mounted_detail(lang: Lang, size: &str, fstype: &str) -> String {
    let label = t(lang, Msg::NotMounted);
    if fstype.trim().is_empty() {
        format!("{label} • {size}")
    } else {
        format!("{label} • {} • {size}", fstype.to_uppercase())
    }
}

pub fn mounting_drive(lang: Lang, name: &str) -> String {
    match lang {
        Lang::En => format!("Mounting “{name}”…"),
        Lang::Ar => format!("جارٍ تحميل «{name}»…"),
    }
}

pub fn eject_drive(lang: Lang, name: &str) -> String {
    match lang {
        Lang::En => format!("Eject {name}"),
        Lang::Ar => format!("إخراج {name}"),
    }
}

pub fn contains_items(lang: Lang, n: u64) -> String {
    match lang {
        Lang::En => format!("Contains: {}", items(lang, n)),
        Lang::Ar => format!("يحتوي على: {}", items(lang, n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_arabic(s: &str) -> bool {
        s.chars()
            .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
    }

    #[test]
    fn every_message_is_translated() {
        for &m in ALL_MESSAGES {
            assert!(!m.en().trim().is_empty(), "missing English for {m:?}");
            assert!(!m.ar().trim().is_empty(), "missing Arabic for {m:?}");
        }
    }

    #[test]
    fn arabic_messages_are_actually_arabic() {
        for &m in ALL_MESSAGES {
            assert!(
                has_arabic(m.ar()),
                "Arabic translation for {m:?} has no Arabic letters: {:?}",
                m.ar()
            );
            assert_ne!(
                m.en(),
                m.ar(),
                "Arabic translation for {m:?} was not translated"
            );
        }
    }

    #[test]
    fn pluralization_english() {
        assert_eq!(items(Lang::En, 1), "1 item");
        assert_eq!(items(Lang::En, 0), "0 items");
        assert_eq!(items(Lang::En, 5), "5 items");
        assert_eq!(selected(Lang::En, 1), "1 item selected");
        assert_eq!(selected(Lang::En, 4), "4 items selected");
        assert_eq!(selected_of(Lang::En, 2, 9), "2 of 9 items selected");
        assert_eq!(selected_of(Lang::En, 1, 1), "1 of 1 item selected");
    }

    #[test]
    fn pluralization_arabic() {
        assert_eq!(items(Lang::Ar, 1), "عنصر واحد");
        assert_eq!(items(Lang::Ar, 2), "عنصران");
        assert_eq!(items(Lang::Ar, 5), "5 عناصر");
        assert_eq!(items(Lang::Ar, 11), "11 عنصرًا");
        assert_eq!(selected(Lang::Ar, 0), "لم يتم تحديد أي عنصر");
        assert_eq!(selected_of(Lang::Ar, 2, 9), "تم تحديد 2 من 9 عناصر");
        assert_eq!(selected_of(Lang::Ar, 1, 12), "تم تحديد 1 من 12 عنصرًا");
    }

    #[test]
    fn language_detection() {
        assert_eq!(Lang::from_code("ar"), Lang::Ar);
        assert_eq!(Lang::from_code("ar_SA.UTF-8"), Lang::Ar);
        assert_eq!(Lang::from_code("en_US.UTF-8"), Lang::En);
        assert!(Lang::Ar.is_rtl());
        assert!(!Lang::En.is_rtl());
        assert_eq!(Lang::Ar.other(), Lang::En);
    }

    #[test]
    fn formatted_phrases() {
        assert!(confirm_move_to_trash(Lang::Ar, 3).contains("3 عناصر"));
        assert!(confirm_permanent_delete(Lang::En, 1).contains("1 item"));
        assert!(conflict_message(Lang::En, 2).contains("2 items"));
        assert!(search_results_in(Lang::Ar, "المستندات").contains("المستندات"));
        assert!(properties_of(Lang::Ar, "ملف").starts_with("خصائص:"));
    }
}
