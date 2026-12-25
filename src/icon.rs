//! 应用图标：字母 `K` 与终端光标组成的品牌字标，由 `assets/keyterm.png` 编译期内嵌。

use std::sync::OnceLock;

use cpui::Bitmap;

const ICON_PNG: &[u8] = include_bytes!("../assets/keyterm.png");

/// 返回进程内共享的图标位图；PNG 在首次使用时解码一次。
pub fn app_icon() -> Bitmap {
    static ICON: OnceLock<Bitmap> = OnceLock::new();
    ICON.get_or_init(|| {
        Bitmap::from_png(ICON_PNG).expect("bundled keyterm.png must be a valid PNG")
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_bundled_icon() {
        let icon = app_icon();
        assert_eq!(icon.size(), (512, 512));
        assert_eq!(icon.rgba().len(), 512 * 512 * 4);
    }
}
