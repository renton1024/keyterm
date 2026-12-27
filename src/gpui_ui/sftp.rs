//! GPUI 前端右侧 SFTP 文件管理器面板（原生 gpui-kit 控件）。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use std::path::PathBuf;

use gpui::{Context, ExternalPaths, MouseButton, Window, div, px};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    input::Input,
    menu::{ContextMenuExt as _, PopupMenuItem},
    progress::Progress,
};

use crate::embedded::sftp::{RemoteEntry, SftpRequest, TransferKind};

use super::{
    Dialog, RootView, SftpInputKind, accent, border_color, foreground, icons, motion, muted,
};

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn format_permissions(bits: Option<u32>, is_dir: bool) -> String {
    let Some(bits) = bits else {
        return String::new();
    };
    let mut s = String::with_capacity(10);
    s.push(if is_dir { 'd' } else { '-' });
    for (shift, x) in [(6, 0o100), (3, 0o010), (0, 0o001)] {
        s.push(if bits & (0o4 << shift) != 0 { 'r' } else { '-' });
        s.push(if bits & (0o2 << shift) != 0 { 'w' } else { '-' });
        s.push(if bits & x != 0 { 'x' } else { '-' });
    }
    s
}

fn format_modified(ts: Option<u64>) -> String {
    let Some(ts) = ts else {
        return String::new();
    };
    use time::macros::format_description;
    let format = format_description!("[year]-[month]-[day] [hour]:[minute]");
    let Ok(utc) = time::OffsetDateTime::from_unix_timestamp(ts as i64) else {
        return String::new();
    };
    let offset = time::UtcOffset::local_offset_at(utc).unwrap_or(time::UtcOffset::UTC);
    utc.to_offset(offset).format(format).unwrap_or_default()
}

impl RootView {
    pub fn sftp(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if !self.model.sftp.open {
            return div().id("gpu-sftp-empty").hidden().into_any_element();
        }
        let weak = self.weak.clone();
        let path_input = self.sftp_path_input.clone();
        let path_value = self.sftp_path_input.read(cx).value().to_string();
        if self.model.sftp.path_input != path_value {
            self.model.sftp.path_input = path_value;
        }
        let drop_active = self.model.sftp.drag_hover;
        let mut col = div()
            .id("gpu-sftp")
            .w_full()
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(if drop_active {
                accent(cx)
            } else {
                border_color(cx)
            })
            .bg(if drop_active {
                cx.theme().colors.list_active
            } else {
                cx.theme().colors.background
            })
            .can_drop(|value, _, _| value.is::<ExternalPaths>())
            .on_drag_move::<ExternalPaths>({
                let weak = weak.clone();
                move |_, _, cx| {
                    super::update_root(&weak, cx, |view, _, cx| {
                        if !view.model.sftp.drag_hover {
                            view.model.sftp.drag_hover = true;
                            cx.notify();
                        }
                    });
                }
            })
            .on_file_drop_exit({
                let weak = weak.clone();
                move |_, _, cx| {
                    super::update_root(&weak, cx, |view, _, cx| {
                        if view.model.sftp.drag_hover {
                            view.model.sftp.drag_hover = false;
                            cx.notify();
                        }
                    });
                }
            })
            .on_drop::<ExternalPaths>({
                let weak = weak.clone();
                move |paths: &ExternalPaths, _, cx| {
                    let paths: Vec<PathBuf> = paths.paths().to_vec();
                    super::update_root(&weak, cx, move |view, _, cx| {
                        view.model.sftp.drag_hover = false;
                        view.model.sftp_upload(paths, true);
                        cx.notify();
                    });
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .pt_3()
                    .pb_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground(cx))
                            .child(icons::icon(icons::SFTP, cx))
                            .child(format!("SFTP · {}", self.model.sftp.label)),
                    )
                    .child(
                        Button::new("sftp-close")
                            .ghost()
                            .compact()
                            .label("×")
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak, cx, |view, _window, cx| {
                                    view.model.sftp.open = false;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child({
                let weak_go = self.weak.clone();
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_3()
                    .pb_2()
                    .child(Input::new(&path_input))
                    .child(
                        Button::new("sftp-go")
                            .compact()
                            .icon(icons::ic(icons::CONNECT))
                            .label(crate::tr!("跳转"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_go, cx, |view, _window, cx| {
                                    let path = view.sftp_path_input.read(cx).value().to_string();
                                    view.model.sftp.current_dir = path.clone();
                                    if let Some(session) = view.model.sessions.active_mut() {
                                        let _ = session.sftp_tx.send(SftpRequest::List { path });
                                    }
                                    cx.notify();
                                });
                            }),
                    )
            });

        let weak_upload = self.weak.clone();
        let weak_upload_dir = self.weak.clone();
        let weak_download = self.weak.clone();
        let weak_mkdir = self.weak.clone();
        let weak_rename = self.weak.clone();
        let weak_delete = self.weak.clone();
        let weak_cancel = self.weak.clone();
        let weak_sync = self.weak.clone();
        col = col
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_1()
                    .px_3()
                    .pb_2()
                    .child(
                        Button::new("sftp-upload")
                            .compact()
                            .icon(icons::ic(icons::UPLOAD))
                            .label(crate::tr!("上传文件"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_upload, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::SftpFilePicker(false);
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-upload-folder")
                            .compact()
                            .icon(icons::ic(icons::UPLOAD))
                            .label(crate::tr!("上传文件夹"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_upload_dir, cx, |view, _window, cx| {
                                    view.model.dialog = Dialog::SftpFilePicker(true);
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-download")
                            .compact()
                            .icon(icons::ic(icons::DOWNLOAD))
                            .label(crate::tr!("下载"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_download, cx, |view, _window, cx| {
                                    let entries = view.model.sftp.selected_entries();
                                    if !entries.is_empty() {
                                        view.model.sftp.pending_download = entries;
                                        view.model.dialog = Dialog::SftpDownload;
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-mkdir")
                            .compact()
                            .icon(icons::ic(icons::FOLDER))
                            .label(crate::tr!("新建目录"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_mkdir, cx, |view, window, cx| {
                                    view.model.sftp.input_text.clear();
                                    view.sftp_inline_input
                                        .update(cx, |i, cx| i.set_value("", window, cx));
                                    view.model.dialog = Dialog::SftpInput(SftpInputKind::Mkdir);
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-rename")
                            .compact()
                            .icon(icons::ic(icons::RENAME))
                            .label(crate::tr!("重命名"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_rename, cx, |view, window, cx| {
                                    if let Some(entry) = view.model.sftp.selected_entry().cloned() {
                                        view.model.sftp.input_text = entry.name.clone();
                                        view.sftp_inline_input.update(cx, |i, cx| {
                                            i.set_value(entry.name.clone(), window, cx)
                                        });
                                        view.model.dialog =
                                            Dialog::SftpInput(SftpInputKind::Rename(entry.path));
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-delete")
                            .compact()
                            .icon(icons::ic(icons::DELETE))
                            .label(crate::tr!("删除"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_delete, cx, |view, _window, cx| {
                                    let entries = view.model.sftp.selected_entries();
                                    if !entries.is_empty() {
                                        view.model.sftp.pending_delete = entries;
                                        view.model.dialog = Dialog::SftpDelete;
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-sync")
                            .ghost()
                            .compact()
                            .icon(icons::ic(icons::REFRESH))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_sync, cx, |view, _window, cx| {
                                    if let Some(session) = view.model.sessions.active_mut() {
                                        let _ = session.sftp_tx.send(SftpRequest::List {
                                            path: view.model.sftp.current_dir.clone(),
                                        });
                                    }
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("sftp-cancel")
                            .ghost()
                            .compact()
                            .icon(icons::ic(icons::ERR))
                            .label(crate::tr!("取消"))
                            .on_click(move |_, _window, cx| {
                                super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                    if let Some(session) = view.model.sessions.active_mut() {
                                        session.cancel_sftp();
                                    }
                                    view.model.sftp.transfer.cancel_requested = true;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(muted(cx))
                    .child(crate::tr!("可将本地文件或文件夹拖入此处上传")),
            );

        // 表头
        col = col.child(
            div()
                .flex()
                .items_center()
                .px_3()
                .py_1()
                .text_xs()
                .text_color(muted(cx))
                .border_b_1()
                .border_color(border_color(cx))
                .child(div().flex_1().child(crate::tr!("名称")))
                .child(div().w(px(64.0)).child(crate::tr!("大小")))
                .child(div().w(px(78.0)).child(crate::tr!("权限")))
                .child(div().w(px(104.0)).child(crate::tr!("修改时间"))),
        );

        // 文件列表
        let mut list = div().id("gpu-sftp-list").flex_1().overflow_y_scroll();
        let parent_active = self.model.sftp.current_dir != "/";
        if parent_active {
            let weak_parent = self.weak.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .hover(|d| d.bg(cx.theme().colors.list_hover))
                    .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                        super::update_root(&weak_parent, cx, |view, _window, cx| {
                            view.model.sftp_list_parent();
                            cx.notify();
                        });
                    })
                    .child(icons::icon(icons::FOLDER, cx))
                    .child(" ..")
                    .child(div().flex_1())
                    .child(div().w(px(64.0)))
                    .child(div().w(px(78.0)))
                    .child(div().w(px(104.0))),
            );
        }
        for (idx, entry) in self.model.sftp.entries.iter().enumerate() {
            let weak_entry = self.weak.clone();
            let weak_clip = self.weak.clone();
            let weak_ctx = self.weak.clone();
            let row_idx = idx;
            let selected = self.model.sftp.selected.contains(&idx);
            let entry_icon = if entry.is_dir {
                icons::FOLDER
            } else {
                icons::FILE
            };
            let size = if entry.is_dir {
                String::new()
            } else {
                format_size(entry.size)
            };
            let perm = format_permissions(entry.permissions, entry.is_dir);
            let modified = format_modified(entry.modified);
            let ctx_entry = entry.clone();
            let row = div()
                .id(gpui::ElementId::Name(format!("sftp-row-{idx}").into()))
                .flex()
                .items_center()
                .px_3()
                .py_1()
                .text_xs()
                .cursor_pointer()
                .bg(if selected {
                    cx.theme().colors.list_active
                } else {
                    gpui::transparent_black()
                })
                .hover(|d| d.bg(cx.theme().colors.list_hover))
                .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                    let click_count = event.click_count;
                    let extend = event.modifiers.shift;
                    let toggle = event.modifiers.control || event.modifiers.platform;
                    super::update_root(&weak_entry, cx, move |view, _window, cx| {
                        view.model
                            .select_sftp_row(row_idx, click_count, extend, toggle);
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(icons::sized(entry_icon, 13.0, muted(cx)))
                        .child(div().truncate().child(entry.name.clone())),
                )
                .child(div().w(px(64.0)).text_color(muted(cx)).child(size))
                .child(div().w(px(78.0)).text_color(muted(cx)).child(perm))
                .child(div().w(px(104.0)).text_color(muted(cx)).child(modified))
                .context_menu(move |menu, _window, _cx| {
                    let entry = ctx_entry.clone();
                    let idx = row_idx;
                    let rename_entry = entry.clone();
                    let delete_entry = entry.clone();
                    let copy_path = entry.path.clone();
                    let weak_open = weak_ctx.clone();
                    let weak_rename = weak_ctx.clone();
                    let weak_delete = weak_ctx.clone();
                    let weak_copy = weak_clip.clone();
                    menu.item(
                        PopupMenuItem::new(if entry.is_dir {
                            crate::tr!("打开")
                        } else {
                            crate::tr!("下载…")
                        })
                        .icon(icons::ic(if entry.is_dir {
                            icons::FOLDER
                        } else {
                            icons::DOWNLOAD
                        }))
                        .on_click(move |_, _window, cx| {
                            super::update_root(&weak_open, cx, move |view, _, cx| {
                                view.model.download_sftp_entry(idx);
                                cx.notify();
                            });
                        }),
                    )
                    .item(
                        PopupMenuItem::new(crate::tr!("重命名…"))
                            .icon(icons::ic(icons::RENAME))
                            .on_click(move |_, _window, cx| {
                                let entry = rename_entry.clone();
                                super::update_root(&weak_rename, cx, move |view, window, cx| {
                                    view.model.sftp.selected = [idx].into_iter().collect();
                                    view.model.sftp.input_text = entry.name.clone();
                                    view.sftp_inline_input.update(cx, |i, cx| {
                                        i.set_value(entry.name.clone(), window, cx)
                                    });
                                    view.model.dialog = Dialog::SftpInput(SftpInputKind::Rename(
                                        entry.path.clone(),
                                    ));
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(crate::tr!("删除"))
                            .icon(icons::ic(icons::DELETE))
                            .danger()
                            .on_click(move |_, _window, cx| {
                                let entry = delete_entry.clone();
                                super::update_root(&weak_delete, cx, move |view, _, cx| {
                                    view.model.sftp.pending_delete = vec![entry];
                                    view.model.dialog = Dialog::SftpDelete;
                                    cx.notify();
                                });
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(crate::tr!("复制远端路径"))
                            .icon(icons::ic(icons::COPY))
                            .on_click(move |_, _window, cx| {
                                let path = copy_path.clone();
                                super::update_root(&weak_copy, cx, move |view, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(path));
                                    view.model.toast(super::Notice::ok(crate::tr!(
                                        "已复制远端路径到剪贴板"
                                    )));
                                    cx.notify();
                                });
                            }),
                    )
                });
            list = list.child(row);
        }
        col = col.child(list);

        // 传输进度
        let transfer = &self.model.sftp.transfer;
        if transfer.active {
            let pct = if transfer.total_bytes > 0 {
                (transfer.done_bytes as f32 / transfer.total_bytes as f32 * 100.0).min(100.0)
            } else {
                0.0
            };
            let kind = match transfer.kind {
                TransferKind::Upload => {
                    crate::tr!("正在上传")
                }
                TransferKind::Download => {
                    crate::tr!("正在下载")
                }
            };
            let speed = format!("{:.1} KB/s", transfer.speed_bps / 1024.0);
            let eta = transfer
                .eta_secs
                .map(|s| format!(" · ETA {s:.0}s"))
                .unwrap_or_default();
            col = col.child(
                div()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(border_color(cx))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().child(format!(
                        "{kind} {} · {pct:.0}% · {}/{} · {}/{} · {speed}{eta}",
                        transfer.file,
                        transfer.files_done + 1,
                        transfer.files_total,
                        format_size(transfer.done_bytes),
                        format_size(transfer.total_bytes),
                    )))
                    .child(Progress::new("sftp-transfer-progress").value(pct)),
            );
        }
        if let Some(err) = &self.model.sftp.error {
            col = col.child(
                div()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(super::danger(cx))
                    .child(err.clone()),
            );
        }
        let target_width = self.model.sftp_width;
        motion::enter(
            col,
            format!("gpu-sftp-enter-{}", self.model.sftp.label),
            0,
            480,
            motion::ease_out_back,
            move |el, t| {
                el.w(px(target_width * t.clamp(0.0, 1.2)))
                    .opacity(t.clamp(0.0, 1.0))
                    .ml(px(40.0 * (1.0 - t)))
            },
        )
        .into_any_element()
    }
}

impl super::model::SftpState {
    pub fn selected_entry(&self) -> Option<&RemoteEntry> {
        let idx = *self.selected.iter().next()?;
        self.entries.get(idx)
    }

    pub fn selected_entries(&self) -> Vec<RemoteEntry> {
        self.selected
            .iter()
            .filter_map(|idx| self.entries.get(*idx).cloned())
            .collect()
    }
}

impl super::Model {
    /// 处理文件列表点击：支持双击、⌘/Ctrl 切换多选与 Shift 范围选择。
    pub fn select_sftp_row(&mut self, idx: usize, click_count: usize, extend: bool, toggle: bool) {
        if extend {
            let anchor = self.sftp.anchor.unwrap_or(idx);
            let (lo, hi) = if anchor <= idx {
                (anchor, idx)
            } else {
                (idx, anchor)
            };
            self.sftp.selected = (lo..=hi).collect();
        } else if toggle {
            if !self.sftp.selected.insert(idx) {
                self.sftp.selected.remove(&idx);
            }
            self.sftp.anchor = Some(idx);
        } else {
            let key = format!("sftp:{idx}");
            let double = super::is_double_click(&mut self.sftp.last_click, key, click_count);
            self.sftp.selected = [idx].into_iter().collect();
            self.sftp.anchor = Some(idx);
            if double {
                self.sftp_open_selected(idx);
            }
        }
    }

    pub fn download_sftp_entry(&mut self, idx: usize) {
        self.sftp.selected = [idx].into_iter().collect();
        self.sftp_open_selected(idx);
    }

    pub fn sftp_list_parent(&mut self) {
        let mut path = self.sftp.current_dir.trim_end_matches('/').to_string();
        if let Some(pos) = path.rfind('/') {
            path = if pos == 0 {
                "/".into()
            } else {
                path[..pos].into()
            };
        } else {
            path = "/".into();
        }
        self.sftp.current_dir = path.clone();
        self.sftp.path_input = path.clone();
        if let Some(session) = self.sessions.active_mut() {
            let _ = session.sftp_tx.send(SftpRequest::List { path });
        }
    }

    pub fn sftp_open_selected(&mut self, idx: usize) {
        let Some(entry) = self.sftp.entries.get(idx).cloned() else {
            return;
        };
        if entry.is_dir {
            self.sftp.current_dir = entry.path.clone();
            self.sftp.path_input = entry.path.clone();
            if let Some(session) = self.sessions.active_mut() {
                let _ = session.sftp_tx.send(SftpRequest::List { path: entry.path });
            }
        } else {
            self.sftp.pending_download = vec![entry];
            self.dialog = super::Dialog::SftpDownload;
        }
    }

    pub fn sftp_upload(&mut self, paths: Vec<PathBuf>, folders: bool) {
        if paths.is_empty() {
            return;
        }
        let _ = folders;
        if let Some(session) = self.sessions.active_mut() {
            session.start_sftp_upload(paths.clone(), self.sftp.current_dir.clone());
        }
    }

    pub fn sftp_download(&mut self, local_dir: PathBuf) {
        let entries = std::mem::take(&mut self.sftp.pending_download);
        if entries.is_empty() {
            return;
        }
        if let Some(session) = self.sessions.active_mut() {
            session.start_sftp_download(entries, local_dir);
        }
        self.dialog = super::Dialog::None;
    }

    pub fn sftp_delete_selected(&mut self) {
        let entries = std::mem::take(&mut self.sftp.pending_delete);
        if entries.is_empty() {
            return;
        }
        if let Some(session) = self.sessions.active_mut() {
            session.start_sftp_delete(entries);
        }
        self.dialog = super::Dialog::None;
    }

    pub fn sftp_mkdir(&mut self, name: String) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        if let Some(session) = self.sessions.active_mut() {
            session.start_sftp_mkdir(self.sftp.current_dir.clone(), name);
        }
        self.dialog = super::Dialog::None;
    }

    pub fn sftp_rename(&mut self, from: String, to: String) {
        let to = to.trim().to_string();
        if to.is_empty() {
            return;
        }
        if let Some(session) = self.sessions.active_mut() {
            session.start_sftp_rename(from, to);
        }
        self.dialog = super::Dialog::None;
    }
}
