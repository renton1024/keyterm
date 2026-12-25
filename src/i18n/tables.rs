//! 各语言翻译表；键为默认简体中文原文。
//! 文案存放在 `i18n/*.json` 并在编译期内嵌，方便贡献者直接编辑 JSON。

use std::collections::HashMap;
use std::sync::OnceLock;

use super::Lang;

macro_rules! table {
    ($path:literal) => {{
        static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
        TABLE.get_or_init(|| {
            serde_json::from_str(include_str!($path)).expect("bundled i18n JSON must be valid")
        })
    }};
}

fn by_lang(lang: Lang) -> &'static HashMap<String, String> {
    match lang {
        Lang::En => table!("../../i18n/en.json"),
        Lang::ZhCn => table!("../../i18n/zh_cn.json"),
        Lang::ZhTw => table!("../../i18n/zh_tw.json"),
        Lang::Ja => table!("../../i18n/ja.json"),
        Lang::Ko => table!("../../i18n/ko.json"),
    }
}

pub(super) fn lookup(lang: Lang, key: &str) -> &'static str {
    by_lang(lang).get(key).map(String::as_str).unwrap_or("")
}

#[cfg(test)]
pub(super) fn keys(lang: Lang) -> Vec<&'static str> {
    let mut keys: Vec<_> = by_lang(lang).keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}
