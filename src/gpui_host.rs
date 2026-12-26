//! GPUI 绘制宿主：用 GPUI 创建窗口与 GPU 合成，承载 cpui 的离屏帧。
//!
//! 全部界面逻辑与绘制仍由 cpui 前端完成；这里只负责窗口生命周期、GPU 呈现、
//! 以及把 GPUI 的平台事件翻译成 cpui 的 `Input`。设置中可随时切回 cpui 原生窗口。

use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type DialogResult = (cpui::Id, Vec<PathBuf>);
type DialogResults = Arc<Mutex<Option<DialogResult>>>;

use cpui::{
    Appearance, Context, CursorIcon, FileDialog, FileDialogKind, FontSet, FrameOutput, Key,
    KeyCode, Locale, Mods, Offscreen, Options, Pinch, Shortcut, Theme, Waker,
};
use gpui::{
    App, AppContext, Application, Bounds, ClipboardItem, Context as GpuiContext, EntityId,
    FileDropEvent, HitboxBehavior, KeyDownEvent, Modifiers, ModifiersChangedEvent, MouseButton,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Render, RenderImage,
    ScrollDelta, ScrollEvent, SharedString, TaskExt, WeakEntity, Window, WindowBounds,
    WindowOptions, canvas, div, prelude::*, px, size,
};

use crate::app::Launcher;

/// 桥接状态：只在主线程访问，由 `Arc<Mutex<_>>` 供事件回调共享。
struct Bridge {
    ctx: Context,
    target: Offscreen,
    app: Launcher,
    fonts: FontSet,
    themes: (Theme, Theme),
    appearance: Appearance,
    locale: Locale,
    zoom: f32,
    width: f32,
    height: f32,
    scale: f32,
    image: Option<Arc<RenderImage>>,
    styled: bool,
    wake_at: Option<Instant>,
    wake_at_shared: Arc<Mutex<Option<Instant>>>,
    dialog_inflight: Arc<AtomicBool>,
    dialog_results: DialogResults,
    pending_drop: Vec<PathBuf>,
}

impl Bridge {
    fn new(
        options: &Options,
        launcher: Launcher,
        wake_at_shared: Arc<Mutex<Option<Instant>>>,
        dialog_results: DialogResults,
    ) -> Result<Self, cpui::Error> {
        let (width, height) = options.size;
        let target = Offscreen::with_fonts(width, height, 1.0, &options.fonts)?;
        let mut ctx = Context::new(options.themes.0);
        ctx.set_zoom(options.zoom);
        Ok(Self {
            ctx,
            target,
            app: launcher,
            fonts: options.fonts.clone(),
            themes: options.themes,
            appearance: options.appearance,
            locale: options.locale,
            zoom: options.zoom,
            width,
            height,
            scale: 1.0,
            image: None,
            styled: false,
            wake_at: None,
            wake_at_shared,
            dialog_inflight: Arc::new(AtomicBool::new(false)),
            dialog_results,
            pending_drop: Vec::new(),
        })
    }

    /// 把后台文件对话框的结果并入下一帧的 cpui 输入。
    fn take_dialog_results(&mut self) {
        if let Ok(mut guard) = self.dialog_results.lock()
            && let Some(result) = guard.take()
        {
            self.dialog_inflight.store(false, Ordering::Release);
            self.ctx.input.file_dialog = Some(result);
        }
    }

    fn resize(&mut self, width: f32, height: f32, scale: f32) -> Result<bool, cpui::Error> {
        let width = width.max(1.0);
        let height = height.max(1.0);
        let scale = scale.max(1.0);
        if (width, height, scale) == (self.width, self.height, self.scale) {
            return Ok(false);
        }
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.target = Offscreen::with_fonts(width, height, scale, &self.fonts)?;
        self.target.invalidate();
        Ok(true)
    }

    fn draw(&mut self) -> Result<Option<FrameOutput>, cpui::Error> {
        self.take_dialog_results();
        if !self.styled {
            self.ctx.set_themes(self.themes.0, self.themes.1);
            self.ctx.set_appearance(self.appearance);
            self.ctx.set_locale(self.locale);
            self.ctx.set_zoom(self.zoom);
            self.styled = true;
        }
        let out = self.ctx.frame(&mut self.target, &mut self.app);
        if out.drawn || self.image.is_none() {
            let snap = self.target.snapshot();
            if !snap.pixels.is_empty() {
                // cpui 的像素是 0xAARRGGBB；image::Frame 交给 GPUI 上传为 BGRA 纹理。
                let mut bgra = Vec::with_capacity(snap.pixels.len() * 4);
                for &pixel in &snap.pixels {
                    let a = (pixel >> 24) as u8;
                    let r = ((pixel >> 16) & 0xff) as u8;
                    let g = ((pixel >> 8) & 0xff) as u8;
                    let b = (pixel & 0xff) as u8;
                    bgra.extend_from_slice(&[b, g, r, a]);
                }
                if let Some(buf) = image::RgbaImage::from_raw(snap.width, snap.height, bgra) {
                    self.image = Some(Arc::new(RenderImage::new(vec![image::Frame::new(buf)])));
                }
            }
        }
        self.wake_at = out.wake;
        if let Ok(mut guard) = self.wake_at_shared.lock() {
            *guard = out.wake;
        }
        Ok(Some(out))
    }
}

struct CpuiHost {
    bridge: Rc<RefCell<Bridge>>,
    weak: Option<WeakEntity<CpuiHost>>,
    wake_flag: Arc<AtomicBool>,
}

fn modifiers_of(m: &Modifiers) -> Mods {
    let mut mods = Mods {
        cmd: false,
        ctrl: false,
        alt: false,
        shift: false,
    };
    mods.shift = m.shift;
    mods.alt = m.alt;
    mods.ctrl = m.control;
    if m.platform {
        if cfg!(target_os = "macos") {
            mods.cmd = true;
        } else {
            mods.ctrl = true;
        }
    }
    mods
}

fn named_key(key: &str) -> Option<Key> {
    match key {
        "backspace" => Some(Key::Backspace),
        "delete" => Some(Key::Delete),
        "insert" => Some(Key::Insert),
        "left" => Some(Key::Left),
        "right" => Some(Key::Right),
        "up" => Some(Key::Up),
        "down" => Some(Key::Down),
        "home" => Some(Key::Home),
        "end" => Some(Key::End),
        "enter" => Some(Key::Enter),
        "tab" => Some(Key::Tab),
        "space" => Some(Key::Space),
        "escape" => Some(Key::Escape),
        "pageup" => Some(Key::PageUp),
        "pagedown" => Some(Key::PageDown),
        "f1" => Some(Key::F1),
        "f2" => Some(Key::F2),
        "f3" => Some(Key::F3),
        "f4" => Some(Key::F4),
        "f5" => Some(Key::F5),
        "f6" => Some(Key::F6),
        "f7" => Some(Key::F7),
        "f8" => Some(Key::F8),
        "f9" => Some(Key::F9),
        "f10" => Some(Key::F10),
        "f11" => Some(Key::F11),
        "f12" => Some(Key::F12),
        _ => None,
    }
}

fn push_key_down(bridge: &mut Bridge, event: &KeyDownEvent) {
    let input = &mut bridge.ctx.input;
    let m = &event.keystroke.modifiers;
    let mods = modifiers_of(m);
    let key = match named_key(&event.keystroke.key) {
        Some(named) => KeyCode::Named(named),
        None => match event.keystroke.key.chars().next() {
            Some(ch) => KeyCode::Char(ch.to_ascii_lowercase()),
            None => return,
        },
    };
    input.shift = m.shift;
    input.command = m.platform || (cfg!(not(target_os = "macos")) && m.control);
    input.push_shortcut(Shortcut { mods, key });
    let has_cmd_mod = m.control || m.alt || m.platform || m.function;
    if !has_cmd_mod {
        if let Some(text) = event.keystroke.key_char.as_deref()
            && !text.is_empty()
        {
            input.text.push_str(text);
            return;
        }
        if let KeyCode::Char(ch) = key {
            input.text.push(ch);
        }
    }
}

fn apply_scroll(bridge: &mut Bridge, event: &ScrollEvent) {
    let input = &mut bridge.ctx.input;
    let (dx, dy, precise) = match event.delta {
        ScrollDelta::Pixels(p) => (p.x.as_f32(), p.y.as_f32(), true),
        ScrollDelta::Lines(p) => (p.x * 20.0, p.y * 20.0, false),
    };
    let center = (event.position.x.as_f32(), event.position.y.as_f32());
    input.pointer = Some(center);
    if event.modifiers.control || event.modifiers.platform {
        // cpui 通过 ⌘/Ctrl + 滚轮触发终端无极缩放。
        let factor = (-dy / 200.0).exp();
        input.pinch = Some(Pinch { factor, center });
    } else {
        input.scroll += dy;
        input.scroll_x += dx;
        input.scroll_notches = !precise && dy.abs() >= 19.0;
        if event.touch_phase == gpui::TouchPhase::Started {
            input.scroll_began = true;
        }
        if event.touch_phase == gpui::TouchPhase::Ended {
            input.scroll_ended = true;
        }
    }
}

fn cursor_style(icon: CursorIcon) -> gpui::CursorStyle {
    match icon {
        CursorIcon::Default => gpui::CursorStyle::Arrow,
        CursorIcon::Pointer => gpui::CursorStyle::PointingHand,
        CursorIcon::Text => gpui::CursorStyle::IBeam,
        CursorIcon::VerticalText => gpui::CursorStyle::IBeamCursorForVerticalLayout,
        CursorIcon::Grab => gpui::CursorStyle::OpenHand,
        CursorIcon::Grabbing => gpui::CursorStyle::ClosedHand,
        CursorIcon::ResizeHorizontal | CursorIcon::ResizeColumn => {
            gpui::CursorStyle::ResizeLeftRight
        }
        CursorIcon::ResizeVertical | CursorIcon::ResizeRow => gpui::CursorStyle::ResizeUpDown,
        CursorIcon::ResizeNwse => gpui::CursorStyle::ResizeUpRightDownLeft,
        CursorIcon::ResizeNesw => gpui::CursorStyle::ResizeUpLeftDownRight,
        CursorIcon::NotAllowed => gpui::CursorStyle::OperationNotAllowed,
        CursorIcon::Crosshair | CursorIcon::Cell => gpui::CursorStyle::Crosshair,
        CursorIcon::Progress | CursorIcon::Wait => gpui::CursorStyle::Arrow,
        CursorIcon::Move | CursorIcon::AllScroll => gpui::CursorStyle::OpenHand,
        _ => gpui::CursorStyle::Arrow,
    }
}

fn spawn_file_dialog(
    inflight: Arc<AtomicBool>,
    results: DialogResults,
    id: cpui::Id,
    dialog: FileDialog,
    wake: Arc<AtomicBool>,
    cx: &mut App,
) {
    if inflight.swap(true, Ordering::AcqRel) {
        return;
    }
    cx.background_executor()
        .spawn(async move {
            let mut picker = rfd::FileDialog::new();
            if let Some(dir) = dialog.directory.as_deref() {
                picker = picker.set_directory(dir);
            }
            if let Some(name) = dialog.file_name.as_deref() {
                picker = picker.set_file_name(name);
            }
            for filter in &dialog.filters {
                picker = picker.add_filter(filter.name.as_str(), &filter.extensions);
            }
            let paths: Vec<PathBuf> = match dialog.kind {
                FileDialogKind::OpenFile => picker.pick_file().into_iter().collect(),
                FileDialogKind::OpenFiles => picker.pick_files().unwrap_or_default(),
                FileDialogKind::OpenFolder => picker.pick_folder().into_iter().collect(),
                FileDialogKind::SaveFile => picker.save_file().into_iter().collect(),
                _ => Vec::new(),
            };
            if let Ok(mut guard) = results.lock() {
                *guard = Some((id, paths));
            }
            inflight.store(false, Ordering::Release);
            wake.store(true, Ordering::Release);
        })
        .detach();
}

impl Render for CpuiHost {
    fn render(&mut self, window: &mut Window, cx: &mut GpuiContext<Self>) -> impl IntoElement {
        let weak = self.weak.clone().expect("host entity must be registered");
        let bridge = Rc::clone(&self.bridge);
        let size = window.viewport_size();
        let scale = window.scale_factor();

        let (out, _image, cursor, title, dialog_inflight, dialog_results) = {
            let mut b = bridge.borrow_mut();
            if let Err(err) = b.resize(size.width.as_f32(), size.height.as_f32(), scale) {
                eprintln!("cpui resize error: {err}");
            }
            let out = match b.draw() {
                Ok(Some(out)) => Some(out),
                Ok(None) => None,
                Err(err) => {
                    eprintln!("cpui frame error: {err}");
                    None
                }
            };
            let cursor = out.as_ref().map_or(cpui::CursorIcon::Default, |o| o.cursor);
            let title = out.as_ref().and_then(|o| o.title.clone());
            (
                out,
                b.image.clone(),
                cursor,
                title,
                Arc::clone(&b.dialog_inflight),
                Arc::clone(&b.dialog_results),
            )
        };

        if let Some(title) = title {
            window.set_window_title(&title);
        }
        if let Some(out) = out {
            if let Some(text) = out.clipboard {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            if let Some((id, dialog)) = out.file_dialog {
                spawn_file_dialog(
                    dialog_inflight,
                    dialog_results,
                    id,
                    dialog,
                    Arc::clone(&self.wake_flag),
                    cx,
                );
            }
            if out.quit {
                cx.quit();
            }
            if let Some(wake_at) = out.wake {
                let wake = Arc::clone(&self.wake_flag);
                let bg = cx.background_executor().clone();
                let timer_bg = bg.clone();
                bg.spawn(async move {
                    let now = Instant::now();
                    if wake_at > now {
                        timer_bg.timer(wake_at - now).await;
                    }
                    wake.store(true, Ordering::Release);
                })
                .detach();
            }
            if out.repaint {
                cx.notify();
            }
        }

        let cursor = cursor_style(cursor);
        let notify_weak = weak.clone();
        let notify_weak_mod = weak.clone();
        let notify_weak_down = weak.clone();
        let notify_weak_up = weak.clone();
        let notify_weak_move = weak.clone();
        let notify_weak_exit = weak.clone();
        let notify_weak_scroll = weak.clone();
        let notify_weak_pinch = weak.clone();
        let notify_weak_drop = weak.clone();
        let update_bridge = Rc::clone(&bridge);
        let key_bridge = Rc::clone(&bridge);
        let mod_bridge = Rc::clone(&bridge);
        let down_bridge = Rc::clone(&bridge);
        let up_bridge = Rc::clone(&bridge);
        let move_bridge = Rc::clone(&bridge);
        let exit_bridge = Rc::clone(&bridge);
        let scroll_bridge = Rc::clone(&bridge);
        let pinch_bridge = Rc::clone(&bridge);
        let drop_bridge = Rc::clone(&bridge);

        div().size_full().bg(gpui::rgb(0x000000)).child(canvas(
            move |_bounds: Bounds<gpui::Pixels>, _window: &mut Window, _: &mut App| {
                Rc::clone(&update_bridge)
            },
            move |bounds, holder: Rc<RefCell<Bridge>>, window: &mut Window, _cx: &mut App| {
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                window.set_cursor_style(cursor, &hitbox);
                if let Some(image) = holder.borrow().image.clone() {
                    let _ = window.paint_image(
                        bounds,
                        bounds,
                        gpui::Corners::default(),
                        image,
                        0,
                        false,
                    );
                }
                window.on_key_event::<KeyDownEvent>(move |e, _phase, _window, cx| {
                    let mut b = key_bridge.borrow_mut();
                    {
                        push_key_down(&mut b, e);
                    }
                    cx.notify(notify_weak.entity_id());
                });
                window.on_modifiers_changed(move |e: &ModifiersChangedEvent, _window, cx| {
                    let mut b = mod_bridge.borrow_mut();
                    {
                        b.ctx.input.shift = e.modifiers.shift;
                        b.ctx.input.command = e.modifiers.platform
                            || (cfg!(not(target_os = "macos")) && e.modifiers.control);
                    }
                    cx.notify(notify_weak_mod.entity_id());
                });
                window.on_mouse_event::<MouseDownEvent>(move |e, _phase, _window, cx| {
                    let mut b = down_bridge.borrow_mut();
                    {
                        let input = &mut b.ctx.input;
                        input.pointer = Some((e.position.x.as_f32(), e.position.y.as_f32()));
                        input.shift = e.modifiers.shift;
                        input.command = e.modifiers.platform;
                        input.down = true;
                        match e.button {
                            MouseButton::Left => input.pressed = true,
                            MouseButton::Right => input.secondary = true,
                            MouseButton::Middle => input.middle_pressed = true,
                            MouseButton::Navigate(nav) => match nav {
                                gpui::NavigationDirection::Back => input.back = true,
                                gpui::NavigationDirection::Forward => input.forward = true,
                            },
                        }
                    }
                    cx.notify(notify_weak_down.entity_id());
                });
                window.on_mouse_event::<MouseUpEvent>(move |e, _phase, _window, cx| {
                    let mut b = up_bridge.borrow_mut();
                    {
                        let input = &mut b.ctx.input;
                        input.pointer = Some((e.position.x.as_f32(), e.position.y.as_f32()));
                        input.shift = e.modifiers.shift;
                        input.command = e.modifiers.platform;
                        input.down = false;
                        match e.button {
                            MouseButton::Left => input.released = true,
                            MouseButton::Middle => input.middle_released = true,
                            _ => {}
                        }
                    }
                    cx.notify(notify_weak_up.entity_id());
                });
                window.on_mouse_event::<MouseMoveEvent>(move |e, _phase, _window, cx| {
                    let mut b = move_bridge.borrow_mut();
                    {
                        let input = &mut b.ctx.input;
                        input.pointer = Some((e.position.x.as_f32(), e.position.y.as_f32()));
                        input.shift = e.modifiers.shift;
                        input.command = e.modifiers.platform;
                    }
                    cx.notify(notify_weak_move.entity_id());
                });
                window.on_mouse_event::<MouseExitEvent>(move |_e, _phase, _window, cx| {
                    let mut b = exit_bridge.borrow_mut();
                    {
                        b.ctx.input.pointer = None;
                    }
                    cx.notify(notify_weak_exit.entity_id());
                });
                window.on_mouse_event::<ScrollEvent>(move |e, _phase, _window, cx| {
                    let mut b = scroll_bridge.borrow_mut();
                    {
                        apply_scroll(&mut b, e);
                    }
                    cx.notify(notify_weak_scroll.entity_id());
                });
                window.on_mouse_event::<PinchEvent>(move |e, _phase, _window, cx| {
                    let mut b = pinch_bridge.borrow_mut();
                    {
                        b.ctx.input.pinch = Some(Pinch {
                            factor: (e.delta * 0.5).exp(),
                            center: (e.position.x.as_f32(), e.position.y.as_f32()),
                        });
                    }
                    cx.notify(notify_weak_pinch.entity_id());
                });
                window.on_mouse_event::<FileDropEvent>(move |e, _phase, _window, cx| {
                    let mut b = drop_bridge.borrow_mut();
                    {
                        let pending = std::mem::take(&mut b.pending_drop);
                        let input = &mut b.ctx.input;
                        match e {
                            FileDropEvent::Entered { position, paths } => {
                                input.pointer = Some((position.x.as_f32(), position.y.as_f32()));
                                input.file_hover = true;
                                b.pending_drop.extend(paths.paths().iter().cloned());
                            }
                            FileDropEvent::Pending { position } => {
                                input.pointer = Some((position.x.as_f32(), position.y.as_f32()));
                            }
                            FileDropEvent::Submit { position } => {
                                input.pointer = Some((position.x.as_f32(), position.y.as_f32()));
                                input.file_hover = false;
                                input.dropped.extend(pending);
                            }
                            FileDropEvent::Exited | FileDropEvent::Ended => {
                                input.file_hover = false;
                                b.pending_drop.clear();
                            }
                        }
                    }
                    cx.notify(notify_weak_drop.entity_id());
                });
            },
        ))
    }
}

fn application() -> Application {
    #[cfg(target_os = "macos")]
    {
        Application::with_platform(std::rc::Rc::new(gpui_platform_macos::MacPlatform::new(
            false,
        )))
    }
    #[cfg(target_os = "windows")]
    {
        Application::with_platform(std::rc::Rc::new(
            gpui_platform_windows::WindowsPlatform::new(false)
                .expect("failed to initialize Windows platform"),
        ))
    }
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    {
        Application::with_platform(gpui_platform_linux::current_platform(false))
    }
}

/// 启动 GPUI 绘制后端；返回错误时可由调用方回退到 cpui 原生窗口。
pub fn run(options: Options, launcher: Launcher) -> Result<(), cpui::Error> {
    let wake_flag = Arc::new(AtomicBool::new(false));
    let wake_at_shared = Arc::new(Mutex::new(None::<Instant>));
    let dialog_results = Arc::new(Mutex::new(None::<(cpui::Id, Vec<PathBuf>)>));
    let bridge = Rc::new(RefCell::new(Bridge::new(
        &options,
        launcher,
        Arc::clone(&wake_at_shared),
        Arc::clone(&dialog_results),
    )?));

    // 让 IPC 与外部事件（SSH 输出、自动重连等）能立即唤醒 GPUI 帧。
    let wake_for_launcher = Arc::clone(&wake_flag);
    bridge.borrow_mut().app.set_waker(Waker::new(move || {
        wake_for_launcher.store(true, Ordering::Release);
    }));

    let entity_id: Arc<Mutex<Option<EntityId>>> = Arc::new(Mutex::new(None));
    let app = application();
    app.run(move |cx: &mut App| {
        let window_size = size(px(options.size.0), px(options.size.1));
        let window_bounds = if let Some((x, y)) = options.position {
            Some(WindowBounds::Windowed(Bounds {
                origin: gpui::point(px(x), px(y)),
                size: window_size,
            }))
        } else if options.centered {
            Some(WindowBounds::centered(None, window_size, cx))
        } else {
            None
        };
        let window_options = WindowOptions {
            focus: options.focused,
            show: options.visible,
            is_resizable: options.resizable,
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(SharedString::from(options.title.clone())),
                ..Default::default()
            }),
            window_bounds,
            ..Default::default()
        };

        let host_bridge = Rc::clone(&bridge);
        let id_for_window = Arc::clone(&entity_id);
        let id_cell = Arc::clone(&entity_id);
        let flag = Arc::clone(&wake_flag);
        let flag_for_host = Arc::clone(&wake_flag);
        let bg = cx.background_executor().clone();
        cx.open_window(window_options, move |window, cx| {
            let entity = cx.new(|_| CpuiHost {
                bridge: host_bridge,
                weak: None,
                wake_flag: flag_for_host,
            });
            let weak = entity.downgrade();
            *id_for_window.lock().unwrap_or_else(|e| e.into_inner()) = Some(entity.entity_id());
            cx.update_entity(&entity, |host, _| host.weak = Some(weak.clone()));
            window.focus(&cx.focus_handle(), cx);
            entity
        })
        .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _window_id| {
            cx.quit();
        })
        .detach();
        cx.activate(true);

        // 后台事件唤醒：检查外部唤醒标志与 cpui 定时重绘请求。
        cx.spawn(async move |cx: &mut gpui::AsyncApp| {
            loop {
                bg.timer(Duration::from_millis(16)).await;
                let id = *id_cell.lock().unwrap_or_else(|e| e.into_inner());
                let Some(id) = id else { continue };
                let dirty = flag.swap(false, Ordering::AcqRel)
                    || wake_at_shared
                        .lock()
                        .map(|w| w.is_some_and(|t| t <= Instant::now()))
                        .unwrap_or(false);
                if dirty {
                    cx.update(|app| app.notify(id));
                }
            }
        })
        .detach();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use gpui::Modifiers;

    use super::*;

    #[test]
    fn maps_gpu_modifiers_to_cpui_mods() {
        let mods = modifiers_of(&Modifiers {
            shift: true,
            alt: true,
            control: true,
            platform: true,
            function: false,
        });
        assert!(mods.shift && mods.alt && mods.ctrl);
        assert_eq!(mods.cmd, cfg!(target_os = "macos"));

        let command = modifiers_of(&Modifiers {
            platform: true,
            ..Default::default()
        });
        assert_eq!(command.cmd, cfg!(target_os = "macos"));
        assert_eq!(command.ctrl, !cfg!(target_os = "macos"));
    }

    #[test]
    fn maps_terminal_named_keys() {
        assert_eq!(named_key("tab"), Some(Key::Tab));
        assert_eq!(named_key("enter"), Some(Key::Enter));
        assert_eq!(named_key("up"), Some(Key::Up));
        assert_eq!(named_key("f12"), Some(Key::F12));
        assert_eq!(named_key("unknown"), None);
    }

    #[test]
    fn maps_cpui_cursor_icons() {
        assert_eq!(cursor_style(CursorIcon::Default), gpui::CursorStyle::Arrow);
        assert_eq!(cursor_style(CursorIcon::Text), gpui::CursorStyle::IBeam);
        assert_eq!(
            cursor_style(CursorIcon::Pointer),
            gpui::CursorStyle::PointingHand
        );
        assert_eq!(
            cursor_style(CursorIcon::ResizeHorizontal),
            gpui::CursorStyle::ResizeLeftRight
        );
    }

    #[test]
    fn gpui_is_the_default_render_backend() {
        assert_eq!(
            crate::config::RenderBackend::default(),
            crate::config::RenderBackend::Gpui
        );
        let settings = crate::config::Settings::default();
        assert_eq!(settings.render_backend, crate::config::RenderBackend::Gpui);
        let legacy: crate::config::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.render_backend, crate::config::RenderBackend::Gpui);
    }
}
