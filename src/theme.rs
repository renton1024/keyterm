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
