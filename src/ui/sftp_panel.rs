//! 右侧 SFTP 文件面板：浏览远端目录、拖放/选择本地文件上传、实时进度与速率。

use std::path::PathBuf;
use std::time::Instant;

use cpui::{FileDialog, IconName, Rect, TableColumn, Ui};

use crate::embedded::sftp::{RemoteEntry, SftpEvent};

use super::{SFTP_FILES_DIALOG, SFTP_FOLDER_DIALOG};

/// 一次上传的实时状态。
#[derive(Debug, Clone)]
pub struct TransferState {
    pub file: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub speed_bps: f64,
    pub eta_secs: Option<f64>,
    pub started: Instant,
}

/// 最近一次传输的结果提示。
#[derive(Debug, Clone)]
pub struct TransferResult {
    pub ok: bool,
    pub message: String,
}

#[derive(Default)]
pub struct SftpPanelState {
    pub open: bool,
    pub session_id: Option<String>,
    pub host_label: String,
    /// 当前显示的远端目录；由服务器 canonicalize 后的绝对路径。
    pub current_dir: String,
    /// 最近一次请求的路径，用于匹配并发的列表响应。
    pub requested_dir: Option<String>,
    pub entries: Vec<RemoteEntry>,
    pub loading: bool,
    pub error: Option<String>,
    pub transfer: Option<TransferState>,
    pub last_result: Option<TransferResult>,
    /// 右侧面板宽度，可拖拽分隔条调整。
    pub width: f32,
    /// 上一帧面板矩形，用于判定系统文件拖放是否落在本面板内。
    pub panel_rect: Rect,
    /// 等待 shell 上报新的 OSC 7 目录后自动跳转。
    pub sync_cwd_pending: bool,
}

impl SftpPanelState {
    pub fn default_width() -> f32 {
        380.0
    }

    /// 打开面板，返回是否需要主动向 shell 查询当前目录。
    pub fn open(&mut self, session_id: String, host_label: String, cwd: Option<String>) -> bool {
        self.open = true;
        self.session_id = Some(session_id);
        self.host_label = host_label;
        self.current_dir = cwd.clone().unwrap_or_else(|| ".".into());
        self.requested_dir = Some(self.current_dir.clone());
        self.entries.clear();
        self.loading = true;
        self.error = None;
        self.transfer = None;
        self.last_result = None;
        self.sync_cwd_pending = cwd.is_none();
        if self.width <= 0.0 {
            self.width = Self::default_width();
        }
        cwd.is_none()
    }

    pub fn close(&mut self) {
        self.open = false;
        self.session_id = None;
        self.entries.clear();
        self.requested_dir = None;
        self.error = None;
        self.transfer = None;
        self.last_result = None;
        self.loading = false;
        self.sync_cwd_pending = false;
    }

    pub fn navigate(&mut self, path: String) {
        let path = if path.trim().is_empty() {
            ".".into()
        } else {
            path.trim().to_string()
        };
        self.current_dir = path.clone();
        self.requested_dir = Some(path);
        self.entries.clear();
        self.loading = true;
        self.error = None;
        self.last_result = None;
        self.sync_cwd_pending = false;
    }

    /// 消费后台 SFTP 事件，返回是否需要刷新当前目录列表。
    pub fn apply_event(&mut self, event: SftpEvent, session_id: &str) -> bool {
        if self.session_id.as_deref() != Some(session_id) {
            return false;
        }
        match event {
            SftpEvent::Listed {
                path,
                entries,
                error,
            } => {
                if self.loading
                    || self.requested_dir.as_deref() == Some(path.as_str())
                    || self.current_dir == path
                {
                    self.current_dir = path;
                    self.requested_dir = None;
                    self.loading = false;
                    self.entries = entries;
                    self.error = error;
                }
                false
            }
            SftpEvent::Started { files, bytes } => {
                self.transfer = Some(TransferState {
                    file: String::new(),
                    done_bytes: 0,
                    total_bytes: bytes,
                    files_done: 0,
                    files_total: files,
                    speed_bps: 0.0,
                    eta_secs: None,
                    started: Instant::now(),
                });
                self.last_result = None;
                false
            }
            SftpEvent::Progress {
                file,
                done_bytes,
                total_bytes,
                files_done,
                files_total,
                speed_bps,
                eta_secs,
            } => {
                if let Some(transfer) = &mut self.transfer {
                    transfer.file = file;
                    transfer.done_bytes = done_bytes;
                    transfer.total_bytes = total_bytes;
                    transfer.files_done = files_done;
                    transfer.files_total = files_total;
                    transfer.speed_bps = speed_bps;
                    transfer.eta_secs = eta_secs;
                }
                false
            }
            SftpEvent::Finished {
                files,
                bytes,
                elapsed_secs,
                avg_speed_bps,
            } => {
                self.last_result = Some(TransferResult {
                    ok: true,
                    message: tfn!(
                        "上传完成：{files} 个文件 · {} · 平均 {} · 用时 {}s",
                        files => files ; format_size(bytes), format_speed(avg_speed_bps), format!("{elapsed_secs:.1}")
                    ),
                });
                self.transfer = None;
                true
            }
            SftpEvent::Failed(err) => {
                self.last_result = Some(TransferResult {
                    ok: false,
                    message: tfn!("上传失败：{err}", err => err),
                });
                self.transfer = None;
                true
            }
        }
    }

    /// 当前目录是否包含拖放落点；首帧使用窗口右侧区域作为兜底。
    pub fn contains_pointer(&self, pointer: (f32, f32), window: (f32, f32)) -> bool {
        if self.panel_rect.w > 0.0 && self.panel_rect.h > 0.0 {
            return self.panel_rect.contains(pointer.0, pointer.1);
        }
        pointer.0 >= window.0 - self.width - 24.0
    }
}

pub enum SftpPanelAction {
    None,
    Close,
    List(String),
    Upload {
        paths: Vec<PathBuf>,
        remote_dir: String,
    },
    SyncCwd,
    CopyText(String),
}

pub fn show(ui: &mut Ui<'_>, state: &mut SftpPanelState, dropped: &[PathBuf]) -> SftpPanelAction {
    if !state.open {
        return SftpPanelAction::None;
    }
    let mut action = SftpPanelAction::None;
    let t = ui.theme();
    let hover_files = ui.files_hovering()
        && ui
            .pointer()
            .is_some_and(|p| state.contains_pointer(p, ui.window_size()));
    let upload_disabled = state.transfer.is_some();
    let upload_dir = state.current_dir.clone();

    // 处理从 Finder / 资源管理器拖入的文件与文件夹。
    if !dropped.is_empty()
        && !upload_disabled
        && ui
            .pointer()
            .is_some_and(|p| state.contains_pointer(p, ui.window_size()))
    {
        action = SftpPanelAction::Upload {
            paths: dropped.to_vec(),
            remote_dir: upload_dir.clone(),
        };
    }
    let mut enqueue: Vec<PathBuf> = Vec::new();

    let response = ui.column().w_fill().h_fill().children_with_response(|ui| {
        // 顶部标题栏
        ui.row()
            .w_fill()
            .items_center()
            .gap(6)
            .px(12)
            .py(8)
            .children(|ui| {
                ui.icon(IconName::FolderOpen).size(16).text_color(t.accent);
                ui.text(tr!("SFTP 文件管理"))
                    .font_semibold()
                    .tooltip(&state.host_label);
                ui.spacer();
                if ui
                    .button("")
                    .icon(IconName::Sync)
                    .icon_only()
                    .ghost()
                    .tooltip(tr!("同步命令行目录并刷新"))
                    .clicked()
                {
                    action = SftpPanelAction::SyncCwd;
                }
                if ui
                    .button("")
                    .icon(IconName::Close)
                    .icon_only()
                    .ghost()
                    .tooltip(tr!("关闭 SFTP 面板"))
                    .clicked()
                {
                    action = SftpPanelAction::Close;
                }
            });
        ui.separator();

        // 路径输入框与上级 / 家目录快捷导航
        ui.row()
            .w_fill()
            .items_center()
            .gap(4)
            .px(12)
            .py(6)
            .children(|ui| {
                if ui
                    .button("")
                    .icon(IconName::ArrowUp)
                    .icon_only()
                    .ghost()
                    .tooltip(tr!("上级目录"))
                    .clicked()
                    && let Some(parent) = parent_dir(&state.current_dir)
                {
                    state.navigate(parent);
                    action = SftpPanelAction::List(state.current_dir.clone());
                }
                if ui
                    .button("")
                    .icon(IconName::Home)
                    .icon_only()
                    .ghost()
                    .tooltip(tr!("远端家目录"))
                    .clicked()
                {
                    state.navigate("~".into());
                    action = SftpPanelAction::List("~".into());
                }
                let mut path_text = state.current_dir.clone();
                let submitted = ui
                    .text_input(&mut path_text)
                    .w_fill()
                    .placeholder(tr!("输入远端目录并按回车"))
                    .submitted();
                if submitted {
                    state.navigate(path_text);
                    action = SftpPanelAction::List(state.current_dir.clone());
                }
            });

        // 面包屑导航
        ui.row().w_fill().px(12).py(2).children(|ui| {
            render_breadcrumb(ui, &state.current_dir, &mut action);
        });

        ui.separator();

        // 拖放区与本地选择按钮
        let zone_bg = if hover_files {
            t.accent.mix(t.surface, 0.82)
        } else {
            t.surface
        };
        ui.column()
            .w_fill()
            .px(10)
            .py(8)
            .gap(6)
            .rounded(10)
            .bg(zone_bg)
            .bordered()
            .children(|ui| {
                ui.row().w_fill().items_center().gap(6).children(|ui| {
                    if ui
                        .button(tr!("选择文件"))
                        .icon(IconName::File)
                        .ghost()
                        .disabled(upload_disabled)
                        .clicked()
                    {
                        ui.show_file_dialog(
                            SFTP_FILES_DIALOG,
                            FileDialog::open_files().title(tr!("选择要上传的文件")),
                        );
                    }
                    if ui
                        .button(tr!("选择文件夹"))
                        .icon(IconName::Folder)
                        .ghost()
                        .disabled(upload_disabled)
                        .clicked()
                    {
                        ui.show_file_dialog(
                            SFTP_FOLDER_DIALOG,
                            FileDialog::open_folder().title(tr!("选择要上传的文件夹（含子目录）")),
                        );
                    }
                    ui.spacer();
                    if let Some(transfer) = &state.transfer {
                        ui.text(tf!("{}/{} 文件", transfer.files_done, transfer.files_total))
                            .text_sm()
                            .muted();
                    } else {
                        ui.text(tf!("{} 项", state.entries.len())).text_sm().muted();
                    }
                });
                ui.text(if hover_files {
                    tr!("松开即可上传到当前目录")
                } else {
                    tr!("拖拽文件或文件夹到此处上传")
                })
                .text_sm()
                .muted()
                .truncate();
            });

        if let Some(err) = &state.error {
            ui.text(err).text_sm().text_color(t.danger).truncate();
        }

        // 远端目录列表
        let columns = [
            TableColumn::new(tr!("名称")).w_fill(),
            TableColumn::new(tr!("大小")).w(72),
            TableColumn::new(tr!("修改时间")).w(104),
        ];
        let selected_row = if state.loading {
            ui.text(tr!("正在读取远端目录…")).text_sm().muted();
            None
        } else if state.entries.is_empty() {
            ui.empty(tr!("目录为空"))
                .icon(IconName::FolderOpen)
                .description(tr!("可将本地文件或文件夹拖入上方区域上传"));
            None
        } else {
            ui.table(&columns, state.entries.len())
                .h_fill()
                .show(|row, i| {
                    let entry = &state.entries[i];
                    row.cell(|ui| {
                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                            ui.icon(if entry.is_dir {
                                IconName::Folder
                            } else if entry.is_symlink {
                                IconName::Symlink
                            } else {
                                IconName::File
                            })
                            .size(14)
                            .text_color(if entry.is_dir {
                                t.accent
                            } else {
                                t.muted_foreground
                            });
                            ui.text(&entry.name).truncate().w_fill();
                        });
                    });
                    row.text(if entry.is_dir {
                        "--".to_string()
                    } else {
                        format_size(entry.size)
                    })
                    .text_sm()
                    .muted();
                    row.text(
                        entry
                            .modified
                            .map(format_modified)
                            .unwrap_or_else(|| "--".into()),
                    )
                    .text_sm()
                    .muted();
                })
                .activated()
        };
        if let Some(index) = selected_row
            && let Some(entry) = state.entries.get(index)
        {
            if entry.is_dir {
                state.navigate(entry.path.clone());
                action = SftpPanelAction::List(state.current_dir.clone());
            } else {
                action = SftpPanelAction::CopyText(entry.path.clone());
            }
        }

        // 底部传输进度与速度
        ui.separator();
        ui.column().w_fill().gap(6).px(12).py(10).children(|ui| {
            if let Some(transfer) = &state.transfer {
                let fraction = if transfer.total_bytes > 0 {
                    transfer.done_bytes as f64 / transfer.total_bytes as f64
                } else {
                    0.0
                };
                let percent = (fraction * 100.0).round().min(100.0) as u32;
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(tr!("正在上传")).font_medium();
                    ui.spacer();
                    ui.text(format!("{}%", percent))
                        .font_semibold()
                        .mono()
                        .tooltip(tf!(
                            "已用 {}s",
                            format!("{:.0}", transfer.started.elapsed().as_secs_f64())
                        ));
                    ui.text(format!(
                        "{} / {}",
                        format_size(transfer.done_bytes),
                        format_size(transfer.total_bytes)
                    ))
                    .text_sm()
                    .muted()
                    .mono();
                });
                ui.progress(fraction);
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(if transfer.file.is_empty() {
                        tr!("准备中…").to_string()
                    } else {
                        transfer.file.clone()
                    })
                    .text_sm()
                    .mono()
                    .muted()
                    .truncate()
                    .w_fill();
                    ui.text(format_speed(transfer.speed_bps))
                        .text_sm()
                        .font_semibold()
                        .text_color(t.accent);
                    ui.text(
                        transfer
                            .eta_secs
                            .map(|secs| tf!("剩余 {}", format_eta(secs)))
                            .unwrap_or_else(|| tr!("计算中…").to_string()),
                    )
                    .text_sm()
                    .muted();
                });
            } else if let Some(result) = &state.last_result {
                ui.row().w_fill().items_center().gap(6).children(|ui| {
                    ui.icon(if result.ok {
                        IconName::Check
                    } else {
                        IconName::Info
                    })
                    .size(14)
                    .text_color(if result.ok { t.success } else { t.danger });
                    ui.text(&result.message)
                        .text_sm()
                        .text_color(if result.ok {
                            t.muted_foreground
                        } else {
                            t.danger
                        })
                        .truncate()
                        .w_fill();
                });
            } else {
                ui.text(tr!("传输进度与速度将在此显示")).text_sm().muted();
            }
        });
    });
    state.panel_rect = response.1.rect();

    if let Some(paths) = ui.file_dialog_result(SFTP_FILES_DIALOG) {
        enqueue.extend(paths.iter().cloned());
    }
    if let Some(paths) = ui.file_dialog_result(SFTP_FOLDER_DIALOG) {
        enqueue.extend(paths.iter().cloned());
    }
    if !enqueue.is_empty() && !upload_disabled && matches!(action, SftpPanelAction::None) {
        action = SftpPanelAction::Upload {
            paths: enqueue,
            remote_dir: upload_dir,
        };
    }

    action
}

fn render_breadcrumb(ui: &mut Ui<'_>, path: &str, action: &mut SftpPanelAction) {
    let trimmed = path.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "." {
        ui.breadcrumb().children(|p| {
            p.current(tr!("家目录")).icon(IconName::Home);
        });
        return;
    }
    let absolute = trimmed.starts_with('/');
    let parts: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return;
    }
    ui.breadcrumb().children(|p| {
        let mut prefix = if absolute {
            String::from("/")
        } else {
            String::new()
        };
        for (i, part) in parts.iter().enumerate() {
            if i > 0 && !prefix.ends_with('/') {
                prefix.push('/');
            }
            prefix.push_str(part);
            let target = prefix.clone();
            if i == 0 && absolute {
                let _ = p.item("/").icon(IconName::Home).clicked();
            } else if i == parts.len() - 1 {
                p.current(*part);
            } else if p.item(*part).clicked() {
                *action = SftpPanelAction::List(target);
            }
        }
    });
}

fn parent_dir(path: &str) -> Option<String> {
    let trimmed = path.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "." || trimmed == "~" || trimmed == "/" {
        return None;
    }
    match trimmed.rsplit_once('/') {
        Some((parent, _)) if !parent.is_empty() => Some(parent.to_string()),
        Some((_, _)) => Some("/".into()),
        None => Some(".".into()),
    }
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn format_speed(bps: f64) -> String {
    if !bps.is_finite() || bps <= 0.0 {
        return "0 B/s".into();
    }
    format!("{}/s", format_size(bps.round() as u64))
}

pub fn format_eta(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "--".into();
    }
    let secs = secs.ceil() as u64;
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    }
}

fn format_modified(secs: u64) -> String {
    // 无外部时间库依赖： civil-from-days 换算为 UTC 的 YYYY-MM-DD HH:MM。
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_and_speeds() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(1024 * 1024 * 2), "2.0 MB");
        assert_eq!(format_speed(0.0), "0 B/s");
        assert_eq!(format_speed(1536.0), "1.5 KB/s");
        assert_eq!(format_speed(2.5 * 1024.0 * 1024.0), "2.5 MB/s");
    }

    #[test]
    fn formats_eta_and_modified() {
        assert_eq!(format_eta(9.1), "10s");
        assert_eq!(format_eta(72.0), "1m 12s");
        assert_eq!(format_eta(3661.0), "1h 1m");
        assert_eq!(format_modified(0), "1970-01-01 00:00");
        assert_eq!(format_modified(1_700_000_000), "2023-11-14 22:13");
    }

    #[test]
    fn navigates_parent_and_updates_listing() {
        assert_eq!(parent_dir("/home/user/docs"), Some("/home/user".into()));
        assert_eq!(parent_dir("/home"), Some("/".into()));
        assert_eq!(parent_dir("/"), None);
        assert_eq!(parent_dir("~"), None);

        let mut state = SftpPanelState::default();
        assert!(state.open("s1".into(), "root@host".into(), None));
        assert_eq!(state.current_dir, ".");
        assert!(!state.apply_event(
            SftpEvent::Listed {
                path: "/home/root".into(),
                entries: vec![RemoteEntry {
                    name: "docs".into(),
                    path: "/home/root/docs".into(),
                    is_dir: true,
                    is_symlink: false,
                    size: 0,
                    modified: None,
                }],
                error: None,
            },
            "s1"
        ));
        assert_eq!(state.current_dir, "/home/root");
        assert_eq!(state.entries.len(), 1);
        assert!(!state.loading);
        assert!(state.apply_event(
            SftpEvent::Finished {
                files: 1,
                bytes: 10,
                elapsed_secs: 1.0,
                avg_speed_bps: 10.0,
            },
            "s1"
        ));
        assert!(state.last_result.as_ref().is_some_and(|r| r.ok));
        state.close();
        assert!(!state.open);
    }
}
