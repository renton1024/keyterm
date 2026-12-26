//! 国际化：默认跟随系统语言，支持简体中文 / 繁體中文 / English / 日本語 / 한국어。
//!
//! 翻译键即默认简体中文原文，避免手工维护容易出错的键名。

use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

use cpui::Locale;
use serde::{Deserialize, Serialize};

/// 用户在设置中选择的语言偏好。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    System,
    ZhCn,
    ZhTw,
    En,
    Ja,
    Ko,
}

/// 解析后的实际显示语言。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    En = 0,
    ZhCn = 1,
    ZhTw = 2,
    Ja = 3,
    Ko = 4,
}

impl Language {
    /// 选项在设置界面中显示的标签。
    pub fn label(self) -> &'static str {
        match self {
            Language::System => t("跟随系统"),
            Language::ZhCn => "简体中文",
            Language::ZhTw => "繁體中文",
            Language::En => "English",
            Language::Ja => "日本語",
            Language::Ko => "한국어",
        }
    }

    /// 按系统偏好顺序解析实际语言；未匹配时回退英文。
    pub fn resolve(self) -> Lang {
        match self {
            Language::System => cpui::preferred_languages()
                .iter()
                .find_map(|tag| Locale::for_language(tag).map(Lang::from))
                .unwrap_or(Lang::En),
            Language::ZhCn => Lang::ZhCn,
            Language::ZhTw => Lang::ZhTw,
            Language::En => Lang::En,
            Language::Ja => Lang::Ja,
            Language::Ko => Lang::Ko,
        }
    }
}

impl From<Locale> for Lang {
    fn from(locale: Locale) -> Self {
        if locale == Locale::zh_cn() {
            Lang::ZhCn
        } else if locale == Locale::zh_tw() {
            Lang::ZhTw
        } else if locale == Locale::ja() {
            Lang::Ja
        } else if locale == Locale::ko() {
            Lang::Ko
        } else {
            Lang::En
        }
    }
}

impl Lang {
    pub fn to_cpui(self) -> Locale {
        match self {
            Lang::En => Locale::en(),
            Lang::ZhCn => Locale::zh_cn(),
            Lang::ZhTw => Locale::zh_tw(),
            Lang::Ja => Locale::ja(),
            Lang::Ko => Locale::ko(),
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::En as u8);

/// 启动时根据设置初始化语言，返回 cpui 使用的 Locale。
pub fn init(pref: Language) -> Locale {
    let lang = pref.resolve();
    CURRENT.store(lang as u8, Ordering::Relaxed);
    lang.to_cpui()
}

/// 运行时切换语言，返回 cpui 使用的 Locale。
pub fn set(pref: Language) -> Locale {
    init(pref)
}

/// 当前生效语言。
pub fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::ZhCn,
        2 => Lang::ZhTw,
        3 => Lang::Ja,
        4 => Lang::Ko,
        _ => Lang::En,
    }
}

/// 获取文案；未翻译时回退到简体中文原文。
pub fn t(key: &'static str) -> &'static str {
    let lang = current();
    let value = tables::lookup(lang, key);
    if value.is_empty() { key } else { value }
}

/// 带占位符的文案格式化；支持位置 `{}` 与命名 `{name}` 占位符。
pub fn fmt(
    key: &'static str,
    named: &[(&str, &(dyn Display + Sync))],
    positional: &[&(dyn Display + Sync)],
) -> String {
    let template = t(key);
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut pos = 0;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            out.push('{');
            rest = after;
            continue;
        };
        let name = &after[..end];
        if let Some(value) = named.iter().find(|(k, _)| *k == name).map(|(_, v)| *v) {
            use std::fmt::Write;
            let _ = write!(out, "{value}");
        } else if name.is_empty()
            && let Some(value) = positional.get(pos)
        {
            use std::fmt::Write;
            let _ = write!(out, "{value}");
            pos += 1;
        } else {
            out.push('{');
            out.push_str(name);
            out.push('}');
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::i18n::t($key)
    };
}

#[macro_export]
macro_rules! tf {
    ($key:literal $(, $arg:expr)* $(,)?) => {
        $crate::i18n::fmt($key, &[], &[ $( &$arg ),* ])
    };
}

#[macro_export]
macro_rules! tfn {
    ($key:literal $(, $name:ident => $val:expr)* $(; $($arg:expr),*)? $(,)?) => {
        $crate::i18n::fmt(
            $key,
            &[ $( (stringify!($name), &$val as &(dyn ::std::fmt::Display + Sync)) ),* ],
            &[ $( $( &$arg ),* )? ],
        )
    };
}

#[cfg(test)]
fn placeholder_count(s: &str) -> usize {
    let mut count = 0;
    let mut rest = s;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else { break };
        let name = &after[..end];
        if name.is_empty() || name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            count += 1;
        }
        rest = &after[end + 1..];
    }
    count
}

mod tables;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_language_preferences() {
        assert_eq!(Language::ZhCn.resolve(), Lang::ZhCn);
        assert_eq!(Language::ZhTw.resolve(), Lang::ZhTw);
        assert_eq!(Language::En.resolve(), Lang::En);
        assert_eq!(Language::Ja.resolve(), Lang::Ja);
        assert_eq!(Language::Ko.resolve(), Lang::Ko);
    }

    #[test]
    fn translates_and_falls_back() {
        let prev = super::CURRENT.load(Ordering::Relaxed);
        set(Language::En);
        assert_eq!(t("关闭"), "Close");
        assert_eq!(tf!("版本 {}", "0.3.1"), "Version 0.3.1");
        assert_eq!(
            tfn!("上次指纹：{old}", old => "AA:BB"),
            "Previous fingerprint: AA:BB"
        );
        assert_eq!(t("不存在的文案"), "不存在的文案");
        // 精确恢复原子值，避免并行测试期间把全局语言改成系统语言（中文环境）。
        super::CURRENT.store(prev, Ordering::Relaxed);
    }

    #[test]
    fn every_language_has_same_keys_and_placeholders() {
        let keys = tables::keys(Lang::ZhCn);
        assert!(!keys.is_empty());
        for lang in [Lang::ZhCn, Lang::ZhTw, Lang::En, Lang::Ja, Lang::Ko] {
            assert_eq!(
                tables::keys(lang),
                keys,
                "translation key mismatch for {lang:?}"
            );
            for key in &keys {
                let zh = tables::lookup(Lang::ZhCn, key);
                let tr = tables::lookup(lang, key);
                assert_eq!(
                    placeholder_count(zh),
                    placeholder_count(tr),
                    "placeholder mismatch for {lang:?} key {key:?}"
                );
            }
        }
    }
}
