use gpui::{Font, FontFallbacks, font};

pub(super) struct Fonts {
    pub ui: Font,
    pub log: Font,
}

impl Fonts {
    pub fn new(locale: &str) -> Self {
        #[cfg(target_os = "windows")]
        let (ui, log, zh, ja, ko, emoji) = (
            "Segoe UI",
            "Consolas",
            "Microsoft YaHei UI",
            "Yu Gothic UI",
            "Malgun Gothic",
            "Segoe UI Emoji",
        );
        #[cfg(target_os = "macos")]
        let (ui, log, zh, ja, ko, emoji) = (
            ".SystemUIFont",
            "Menlo",
            "PingFang SC",
            "Hiragino Sans",
            "Apple SD Gothic Neo",
            "Apple Color Emoji",
        );
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let (ui, log, zh, ja, ko, emoji) = (
            ".SystemUIFont",
            "monospace",
            "Noto Sans CJK SC",
            "Noto Sans CJK JP",
            "Noto Sans CJK KR",
            "Noto Color Emoji",
        );
        let families = match locale {
            "ja" => [ja, zh, ko, emoji],
            "ko" => [ko, zh, ja, emoji],
            _ => [zh, ja, ko, emoji],
        };
        let fallbacks = FontFallbacks::from_fonts(families.map(String::from).into());
        let make = |name: &'static str| Font {
            fallbacks: Some(fallbacks.clone()),
            ..font(name)
        };
        Self {
            ui: make(ui),
            log: make(log),
        }
    }
}
