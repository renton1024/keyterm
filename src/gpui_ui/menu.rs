//! 桌面应用主菜单。
//!
//! GPUI 默认不会安装 `NSApp.mainMenu`。在 macOS 上若从未调用 `App::set_menus`，
//! 应用成为前台后顶部菜单栏仍停留在上一个应用的菜单，点击 Apple 菜单与所有
//! 菜单项都会毫无反应（表现为「主菜单假死」）。这里显式安装完整的应用菜单。

use gpui::{
    Action, App, Context, KeyBinding, Menu, MenuItem, OsAction, SystemMenuType, WeakEntity, Window,
    actions,
};

use super::{Dialog, EditorFields, RootView};

actions!(
    keyterm,
    [
        AboutKeyterm,
        OpenSettings,
        QuitKeyterm,
        HideKeyterm,
        HideOthers,
        NewHost,
        CloseWindow,
        ToggleSidebar,
        RefreshLatency,
        ResetFontSize,
        MinimizeWindow,
        ZoomWindow,
        EditCut,
        EditCopy,
        EditPaste,
        EditSelectAll,
    ]
);

/// 安装主菜单与系统级快捷键。
pub fn install(cx: &mut App) {
    cx.bind_keys(vec![
        KeyBinding::new("cmd-q", QuitKeyterm, None),
        KeyBinding::new("cmd-h", HideKeyterm, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        KeyBinding::new("cmd-ctrl-f", ZoomWindow, None),
    ]);
    cx.set_menus(vec![
        Menu::new("Keyterm").items(vec![
            MenuItem::action(crate::tr!("关于 Keyterm"), AboutKeyterm),
            MenuItem::separator(),
            MenuItem::action(crate::tr!("设置…"), OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu(crate::tr!("服务"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(crate::tr!("隐藏 Keyterm"), HideKeyterm),
            MenuItem::action(crate::tr!("隐藏其他应用"), HideOthers),
            MenuItem::separator(),
            MenuItem::action(crate::tr!("退出 Keyterm"), QuitKeyterm),
        ]),
        Menu::new(crate::tr!("文件")).items(vec![
            MenuItem::action(crate::tr!("新建主机…"), NewHost),
            MenuItem::separator(),
            MenuItem::action(crate::tr!("关闭窗口"), CloseWindow),
        ]),
        Menu::new(crate::tr!("编辑")).items(vec![
            MenuItem::os_action(crate::tr!("剪切"), EditCut, OsAction::Cut),
            MenuItem::os_action(crate::tr!("拷贝"), EditCopy, OsAction::Copy),
            MenuItem::os_action(crate::tr!("粘贴"), EditPaste, OsAction::Paste),
            MenuItem::os_action(crate::tr!("全选"), EditSelectAll, OsAction::SelectAll),
        ]),
        Menu::new(crate::tr!("显示")).items(vec![
            MenuItem::action(crate::tr!("切换侧栏"), ToggleSidebar),
            MenuItem::action(crate::tr!("刷新延迟"), RefreshLatency),
            MenuItem::action(crate::tr!("恢复默认字号"), ResetFontSize),
        ]),
        Menu::new(crate::tr!("窗口")).items(vec![
            MenuItem::action(crate::tr!("最小化"), MinimizeWindow),
            MenuItem::action(crate::tr!("缩放"), ZoomWindow),
        ]),
        Menu::new(crate::tr!("帮助")).items(vec![MenuItem::action(
            crate::tr!("关于 Keyterm"),
            AboutKeyterm,
        )]),
    ]);
}

/// 注册菜单动作处理器（全局 action 监听，不依赖 paint 阶段）。
pub fn register_actions(cx: &mut App, weak: &WeakEntity<RootView>) {
    on::<AboutKeyterm>(cx, weak, |view, _, cx| {
        view.model.dialog = Dialog::About;
        cx.notify();
    });
    on::<OpenSettings>(cx, weak, |view, _, cx| {
        view.model.dialog = Dialog::Settings;
        cx.notify();
    });
    on::<NewHost>(cx, weak, |view, _, cx| {
        view.model.editor = EditorFields::new();
        view.model.dialog = Dialog::Editor;
        cx.notify();
    });
    on::<ToggleSidebar>(cx, weak, |view, _, cx| {
        view.model.sidebar_collapsed = !view.model.sidebar_collapsed;
        cx.notify();
    });
    on::<RefreshLatency>(cx, weak, |view, _, cx| {
        view.model.latency.probe_all(&view.model.config.hosts);
        view.model.last_probe = std::time::Instant::now();
        cx.notify();
    });
    on::<ResetFontSize>(cx, weak, |view, _, cx| {
        view.model.terminal.target_font_size = crate::embedded::termwiz_screen::DEFAULT_FONT_SIZE;
        view.model.terminal.font_dirty = true;
        cx.notify();
    });
    on::<QuitKeyterm>(cx, weak, |_, _, cx| {
        cx.quit();
    });
    on::<HideKeyterm>(cx, weak, |_, _, cx| {
        cx.hide();
    });
    on::<HideOthers>(cx, weak, |_, _, cx| {
        cx.hide_other_apps();
    });
    on::<CloseWindow>(cx, weak, |_, window, _| {
        window.remove_window();
    });
    on::<MinimizeWindow>(cx, weak, |_, window, _| {
        window.minimize_window();
    });
    on::<ZoomWindow>(cx, weak, |_, window, _| {
        window.zoom_window();
    });
}

fn on<A: Action>(
    cx: &mut App,
    weak: &WeakEntity<RootView>,
    f: impl Fn(&mut RootView, &mut Window, &mut Context<RootView>) + 'static,
) {
    let weak = weak.clone();
    let f = std::rc::Rc::new(f);
    cx.on_action(move |_: &A, cx| {
        let weak = weak.clone();
        let f = f.clone();
        super::update_root(&weak, cx, move |view, window, cx| f(view, window, cx));
    });
}
