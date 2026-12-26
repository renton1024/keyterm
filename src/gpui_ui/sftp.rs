//! GPUI 前端右侧 SFTP 文件管理器面板（原生 gpui-component 控件）。
use gpui_kit::component::ActiveTheme as _;

use gpui::prelude::*;
use std::path::PathBuf;

use gpui::{Context, MouseButton, Window, div, px};
use gpui_kit::component::{
    button::{Button, ButtonVariants},
    input::Input,
    progress::Progress,
};

use crate::embedded::sftp::{RemoteEntry, SftpRequest, TransferKind};

use super::{Dialog, RootView, SftpInputKind, accent, border_color, muted};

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

impl RootView {
    pub fn sftp(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.model.sftp.open {
            return div().id("gpu-sftp-empty").hidden();
        }
        let weak = self.weak.clone();
        let path_input = self.sftp_path_input.clone();
        let path_value = self.sftp_path_input.read(cx).value().to_string();
        if self.model.sftp.path_input != path_value {
            self.model.sftp.path_input = path_value;
        }
        let mut col = div()
            .id("gpu-sftp")
            .w(px(400.0))
            .min_w(px(300.0))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(border_color(cx))
            .bg(cx.theme().colors.background)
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
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(accent(cx))
                            .child(format!("SFTP · {}", self.model.sftp.label)),
                    )
                    .child(
                        Button::new("sftp-close")
                            .ghost()
                            .compact()
                            .label("×")
                            .on_click(move |_, _window, cx| {
                                let _ = super::update_root(&weak, cx, |view, _window, cx| {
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
                            .label(crate::tr!("跳转"))
                            .on_click(move |_, _window, cx| {
                                let _ = super::update_root(&weak_go, cx, |view, _window, cx| {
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
        let weak_download = self.weak.clone();
        let weak_mkdir = self.weak.clone();
        let weak_rename = self.weak.clone();
        let weak_delete = self.weak.clone();
        let weak_cancel = self.weak.clone();
        let weak_sync = self.weak.clone();
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_3()
                .pb_2()
                .child(
                    Button::new("sftp-upload")
                        .compact()
                        .label(crate::tr!("上传"))
                        .on_click(move |_, _window, cx| {
                            let _ = super::update_root(&weak_upload, cx, |view, _window, cx| {
                                view.model.dialog = Dialog::SftpFilePicker(false);
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("sftp-download")
                        .compact()
                        .label(crate::tr!("下载"))
                        .on_click(move |_, _window, cx| {
                            let _ = super::update_root(&weak_download, cx, |view, _window, cx| {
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
                        .label(crate::tr!("新建目录"))
                        .on_click(move |_, _window, cx| {
                            let _ = super::update_root(&weak_mkdir, cx, |view, window, cx| {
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
                        .label(crate::tr!("重命名"))
                        .on_click(move |_, _window, cx| {
                            let _ = super::update_root(&weak_rename, cx, |view, window, cx| {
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
                        .label(crate::tr!("删除"))
                        .on_click(move |_, _window, cx| {
                            let _ = super::update_root(&weak_delete, cx, |view, _window, cx| {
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
                        .label("↻")
                        .on_click(move |_, _window, cx| {
                            let _ = super::update_root(&weak_sync, cx, |view, _window, cx| {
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
                        .label(crate::tr!("取消"))
                        .on_click(move |_, _window, cx| {
                            let _ = super::update_root(&weak_cancel, cx, |view, _window, cx| {
                                if let Some(session) = view.model.sessions.active_mut() {
                                    session.cancel_sftp();
                                }
                                view.model.sftp.transfer.cancel_requested = true;
                                cx.notify();
                            });
                        }),
                ),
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
                .child(div().w(px(92.0)).child(crate::tr!("修改时间"))),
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
                    .hover(|d| d.bg(gpui::hsla(0.6, 0.18, 0.24, 0.7)))
                    .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                        let _ = super::update_root(&weak_parent, cx, |view, _window, cx| {
                            view.model.sftp_list_parent();
                            cx.notify();
                        });
                    })
                    .child("..")
                    .child(div().flex_1())
                    .child(div().w(px(64.0)))
                    .child(div().w(px(78.0)))
                    .child(div().w(px(92.0))),
            );
        }
        for (idx, entry) in self.model.sftp.entries.iter().enumerate() {
            let weak_entry = self.weak.clone();
            let row_idx = idx;
            let selected = self.model.sftp.selected == Some(idx);
            let name = format!("{}{}", if entry.is_dir { "📁 " } else { "📄 " }, entry.name);
            let size = if entry.is_dir {
                String::new()
            } else {
                format_size(entry.size)
            };
            let perm = format_permissions(entry.permissions, entry.is_dir);
            let modified = entry
                .modified
                .map(|ts| {
                    let secs = (ts % 86400) / 3600;
                    let mins = (ts % 3600) / 60;
                    format!("{secs:02}:{mins:02}")
                })
                .unwrap_or_default();
            list = list.child(
                div()
                    .id(gpui::ElementId::Name(format!("sftp-row-{idx}").into()))
                    .flex()
                    .items_center()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .bg(if selected {
                        gpui::hsla(0.66, 0.5, 0.35, 0.24)
                    } else {
                        gpui::transparent_black()
                    })
                    .hover(|d| d.bg(gpui::hsla(0.6, 0.18, 0.24, 0.7)))
                    .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                        let _ = super::update_root(&weak_entry, cx, move |view, _window, cx| {
                            if event.click_count >= 2 {
                                view.model.sftp_open_selected(row_idx);
                            } else {
                                view.model.sftp.selected = Some(row_idx);
                            }
                            cx.notify();
                        });
                    })
                    .child(div().flex_1().truncate().child(name))
                    .child(div().w(px(64.0)).text_color(muted(cx)).child(size))
                    .child(div().w(px(78.0)).text_color(muted(cx)).child(perm))
                    .child(div().w(px(92.0)).text_color(muted(cx)).child(modified)),
            );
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
                TransferKind::Upload => crate::tr!("正在上传"),
                TransferKind::Download => crate::tr!("正在下载"),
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
        col
    }
}

impl super::model::SftpState {
    pub fn selected_entry(&self) -> Option<&RemoteEntry> {
        self.selected.and_then(|i| self.entries.get(i))
    }

    pub fn selected_entries(&self) -> Vec<RemoteEntry> {
        self.selected_entry().cloned().into_iter().collect()
    }
}

impl super::Model {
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
