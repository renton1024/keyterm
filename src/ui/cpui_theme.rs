use cpui::{BaseColor, Color, Theme};

/// 浅色与深色主题：Slate 灰阶 + Indigo 强调色、圆角 10。
pub fn themes() -> (Theme, Theme) {
    let light = Theme::light()
        .with_base_color(BaseColor::Slate)
        .with_accent(Color::hex(0x4f46e5))
        .with_radius(10.0);
    let dark = Theme::dark()
        .with_base_color(BaseColor::Slate)
        .with_accent(Color::hex(0x818cf8))
        .with_radius(10.0);
    (light, dark)
}

use cpui::Locale;

use crate::i18n::{Lang, Language};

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

/// 按 cpui 的系统偏好语言列表解析显示语言，保持 cpui 前端原有行为。
pub fn preferred_lang(pref: Language) -> Lang {
    match pref {
        Language::System => cpui::preferred_languages()
            .iter()
            .find_map(|tag| {
                let locale = Locale::for_language(tag)?;
                Some(if locale == Locale::zh_cn() {
                    Lang::ZhCn
                } else if locale == Locale::zh_tw() {
                    Lang::ZhTw
                } else if locale == Locale::ja() {
                    Lang::Ja
                } else if locale == Locale::ko() {
                    Lang::Ko
                } else {
                    Lang::En
                })
            })
            .unwrap_or(Lang::En),
        other => other.resolve(),
    }
}
