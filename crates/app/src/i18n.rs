use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::Mutex;

static TRANSLATIONS: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn init(locale: &str) {
    let map = load_translation_map(locale);
    *TRANSLATIONS.lock().unwrap() = map;
}

fn load_translation_map(locale: &str) -> HashMap<String, String> {
    let source = load_ftl(locale);
    let mut map = HashMap::new();

    // ponytail: bundled files use single-line messages and literal variables only.
    // Use fluent-bundle before introducing other Fluent syntax.
    for line in source.lines() {
        let line = line.trim();
        // Skip comments, empty lines, and section headers
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // Junk lines or attributes
        if line.starts_with('.') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let k = key.trim().to_string();
            let v = value.trim().to_string();
            if !k.is_empty() {
                map.insert(k, v);
            }
        }
    }

    map
}

/// Get a simple translated string (no parameters)
pub fn tr_simple(key: &str) -> String {
    let map = TRANSLATIONS.lock().unwrap();
    map.get(key).cloned().unwrap_or_else(|| key.to_string())
}

/// Get a translated string with optional parameters (simple replacement)
pub fn tr(key: &str, args: &[(&str, &str)]) -> String {
    let map = TRANSLATIONS.lock().unwrap();
    let mut result = map.get(key).cloned().unwrap_or_else(|| key.to_string());
    for (k, v) in args {
        let placeholder = format!("{{ ${} }}", k);
        result = result.replace(&placeholder, v);
    }
    result
}

pub fn normalize_locale(locale: &str) -> &'static str {
    match locale {
        "zh-CN" | "zh" | "zh_CN" | "zh_Hans" | "zh_cn" => "zh-CN",
        "ja" | "jp" | "ja_JP" | "ja_jp" => "ja",
        "ko" | "ko-KR" | "ko-kr" | "ko_KR" | "ko_kr" => "ko",
        _ => "en",
    }
}

fn load_ftl(locale: &str) -> &'static str {
    match normalize_locale(locale) {
        "zh-CN" => include_str!("../locales/zh-CN/rotaeno_stabilizer.ftl"),
        "ja" => include_str!("../locales/ja/rotaeno_stabilizer.ftl"),
        "ko" => include_str!("../locales/ko/rotaeno_stabilizer.ftl"),
        _ => include_str!("../locales/rotaeno_stabilizer.ftl"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_locales_are_embedded_and_use_supported_message_syntax() {
        let reference = super::load_translation_map("en");
        for locale in ["zh-CN", "ja", "ko", "en-US"] {
            let map = super::load_translation_map(locale);
            assert_eq!(map.len(), reference.len(), "{locale} translation count");
            for key in reference.keys() {
                assert!(map.contains_key(key), "{locale} is missing {key}");
            }
            for line in super::load_ftl(locale).lines() {
                let line = line.trim();
                assert!(
                    line.is_empty() || line.starts_with('#') || line.contains('='),
                    "Unsupported multiline Fluent message: {line}"
                );
            }
        }
        assert_eq!(super::normalize_locale("zh_CN"), "zh-CN");
        assert_eq!(super::normalize_locale("en-US"), "en");
        assert_eq!(super::normalize_locale("ko_KR"), "ko");
        assert_eq!(super::load_translation_map("ko-KR")["language"], "언어");
    }
}
