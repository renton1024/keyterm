//! GPUI 前端动效：明显、有弹性的入场与视图切换，保持单色极简视觉。
//! 全部基于 GPUI 原生 AnimationElement，自动遵循系统「减弱动态效果」。

use gpui::prelude::*;
use gpui::{Animation, AnimationElement, AnimationExt, ElementId, px};
use std::time::Duration;

/// 快速起步、长尾减速，用于滑入与淡入。
pub fn ease_out_quint(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(5)
}

/// 带明显回弹的缓出，用于弹窗与卡片入场。
pub fn ease_out_back(t: f32) -> f32 {
    let c1 = 2.15;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// 带延迟的一次性入场动画：直接作用于 `element` 本身，不额外包裹容器，
/// 以免破坏父级 flex/百分比高度约束（例如终端正文被状态栏遮挡）。
/// `animator` 收到 0..1（回弹曲线可短暂超过 1）的进度。
pub fn enter<E, I, F>(
    element: E,
    id: I,
    delay_ms: u64,
    duration_ms: u64,
    easing: fn(f32) -> f32,
    animator: F,
) -> AnimationElement<E>
where
    E: IntoElement + AnimationExt + gpui::Styled + 'static,
    I: Into<ElementId>,
    F: Fn(E, f32) -> E + 'static,
{
    let mut animations = Vec::with_capacity(2);
    if delay_ms > 0 {
        animations.push(Animation::new(Duration::from_millis(delay_ms)).with_easing(|_| 0.0));
    }
    animations.push(Animation::new(Duration::from_millis(duration_ms)).with_easing(easing));
    element.with_animations(id, animations, move |el, _, t| animator(el, t))
}

/// 从左侧滑入并淡入（启动侧栏、列表行）。
pub fn slide_in_left<E, I>(
    element: E,
    id: I,
    delay_ms: u64,
    distance: f32,
    duration_ms: u64,
) -> AnimationElement<E>
where
    E: IntoElement + AnimationExt + gpui::Styled + 'static,
    I: Into<ElementId>,
{
    enter(
        element,
        id,
        delay_ms,
        duration_ms,
        ease_out_quint,
        move |el, t| el.opacity(t.clamp(0.0, 1.0)).ml(px(-distance * (1.0 - t))),
    )
}

/// 从右侧滑入并淡入（终端视图、SFTP 面板、通知）。
pub fn slide_in_right<E, I>(
    element: E,
    id: I,
    delay_ms: u64,
    distance: f32,
    duration_ms: u64,
) -> AnimationElement<E>
where
    E: IntoElement + AnimationExt + gpui::Styled + 'static,
    I: Into<ElementId>,
{
    enter(
        element,
        id,
        delay_ms,
        duration_ms,
        ease_out_quint,
        move |el, t| el.opacity(t.clamp(0.0, 1.0)).ml(px(distance * (1.0 - t))),
    )
}

/// 从下方升起并淡入；`bounce` 为 true 时带回弹（欢迎页卡片、详情卡、底部栏）。
pub fn rise_in<E, I>(
    element: E,
    id: I,
    delay_ms: u64,
    distance: f32,
    duration_ms: u64,
    bounce: bool,
) -> AnimationElement<E>
where
    E: IntoElement + AnimationExt + gpui::Styled + 'static,
    I: Into<ElementId>,
{
    enter(
        element,
        id,
        delay_ms,
        duration_ms,
        if bounce {
            ease_out_back
        } else {
            ease_out_quint
        },
        move |el, t| el.opacity(t.clamp(0.0, 1.0)).mt(px(distance * (1.0 - t))),
    )
}

/// 弹窗面板：从 84% 宽度弹性放大到目标宽度，并从上方落定、淡入。
pub fn dialog_pop<E, I>(element: E, id: I, base_width: f32) -> AnimationElement<E>
where
    E: IntoElement + AnimationExt + gpui::Styled + 'static,
    I: Into<ElementId>,
{
    enter(element, id, 40, 460, ease_out_back, move |el, t| {
        el.opacity(t.clamp(0.0, 1.0))
            .w(px(base_width * (0.84 + 0.16 * t)))
            .mt(px(-36.0 * (1.0 - t)))
    })
}

/// 循环呼吸的在线状态点。
pub fn pulse<E, I>(element: E, id: I) -> AnimationElement<E>
where
    E: IntoElement + AnimationExt + gpui::Styled + 'static,
    I: Into<ElementId>,
{
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(1500))
            .repeat()
            .with_easing(gpui::pulsating_between(0.25, 1.0)),
        |el, t| el.opacity(t),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_start_at_zero_and_end_at_one() {
        assert_eq!(ease_out_quint(0.0), 0.0);
        assert_eq!(ease_out_quint(1.0), 1.0);
        assert_eq!(ease_out_back(0.0), 0.0);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);
        assert!(ease_out_quint(0.5) > 0.9);
    }

    #[test]
    fn ease_out_back_overshoots_for_visible_bounce() {
        let peak = (0..=100)
            .map(|i| ease_out_back(i as f32 / 100.0))
            .fold(0.0_f32, f32::max);
        assert!(peak > 1.05, "expected visible overshoot, got {peak}");
    }
}
