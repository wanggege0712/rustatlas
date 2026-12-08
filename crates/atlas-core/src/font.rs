//! 字体候选表。
//!
//! 放在 core：界面（egui 加载）和导出（fontdue 光栅化）必须用**同一份字体**，
//! 否则导出的字宽与屏幕不一致，图例换行位置会变。

/// `(路径, .ttc 内的 face index)`，按优先级排列。
///
/// Noto Sans CJK 是 `.ttc` 集合：0=JP 1=KR 2=SC 3=TC 4=HK。
pub const CJK_CANDIDATES: &[(&str, u32)] = &[
    // Windows
    (r"C:\Windows\Fonts\msyh.ttc", 0),
    (r"C:\Windows\Fonts\msyh.ttf", 0),
    (r"C:\Windows\Fonts\Deng.ttf", 0),
    (r"C:\Windows\Fonts\simhei.ttf", 0),
    (r"C:\Windows\Fonts\simsun.ttc", 0),
    // Linux
    ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
    (
        "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
        0,
    ),
    ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
    ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
    // macOS
    ("/System/Library/Fonts/PingFang.ttc", 0),
    ("/System/Library/Fonts/STHeiti Light.ttc", 0),
];

/// 读到的第一份可用中文字体。
pub fn load_system_cjk() -> Option<(String, u32, Vec<u8>)> {
    for (path, index) in CJK_CANDIDATES {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(((*path).to_owned(), *index, bytes));
        }
    }
    None
}
