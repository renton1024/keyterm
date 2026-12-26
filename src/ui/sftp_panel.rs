//! 右侧 SFTP 文件管理器：浏览远端目录、上传/下载（含拖拽、断点续传、取消）、
//! 删除、重命名、新建目录、权限查看与实时进度/速率/ETA。

use std::path::PathBuf;
use std::time::Instant;

use cpui::{FileDialog, IconName, Rect, TableColumn, Ui};

use crate::embedded::sftp::{RemoteEntry, SftpEvent, TransferKind};

use super::{SFTP_DELETE_DIALOG, SFTP_DOWNLOAD_DIALOG, SFTP_FILES_DIALOG, SFTP_FOLDER_DIALOG};

/// 一次传输的实时状态。
#[derive(Debug, Clone)]
pub struct TransferState {
    pub kind: TransferKind,
    pub file: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub speed_bps: f64,
    pub eta_secs: Option<f64>,
    pub started: Instant,
}

/// 最近一次操作的结果提示。
#[derive(Debug, Clone)]
pub struct TransferResult {
    pub ok: bool,
    pub message: String,
}

/// 内联的名称输入（新建目录 / 重命名）。
#[derive(Debug, Clone)]
pub enum SftpInput {
    Mkdir,
    Rename { from: String },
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
    pub selected: Option<usize>,
    pub transfer: Option<TransferState>,
    pub last_result: Option<TransferResult>,
    /// 新建目录 / 重命名内联输入。
    pub pending_input: Option<SftpInput>,
    pub input_text: String,
    /// 等待确认删除的远端条目。
    pub pending_delete: Option<Vec<RemoteEntry>>,
    /// 等待选择本地下载目录的远端条目。
    pub pending_download: Vec<RemoteEntry>,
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
        self.selected = None;
        self.transfer = None;
        self.last_result = None;
        self.pending_input = None;
        self.input_text.clear();
        self.pending_delete = None;
        self.pending_download.clear();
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
        self.selected = None;
        self.transfer = None;
        self.last_result = None;
        self.pending_input = None;
        self.input_text.clear();
        self.pending_delete = None;
        self.pending_download.clear();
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
        self.selected = None;
        self.pending_input = None;
        self.last_result = None;
        self.sync_cwd_pending = false;
    }

    fn selected_entry(&self) -> Option<&RemoteEntry> {
        self.selected.and_then(|i| self.entries.get(i))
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
                    self.selected = None;
                }
                false
            }
            SftpEvent::Started { kind, files, bytes } => {
                self.transfer = Some(TransferState {
                    kind,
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
                kind,
                file,
                done_bytes,
                total_bytes,
                files_done,
                files_total,
                speed_bps,
                eta_secs,
            } => {
                if let Some(transfer) = &mut self.transfer {
                    transfer.kind = kind;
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
                kind,
                files,
                bytes,
                elapsed_secs,
                avg_speed_bps,
            } => {
                self.last_result = Some(TransferResult {
                    ok: true,
                    message: tfn!(
                        "{label}完成：{files} 个文件 · {} · 平均 {} · 用时 {}s",
                        label => kind.label(), files => files ;
                        format_size(bytes), format_speed(avg_speed_bps), format!("{elapsed_secs:.1}")
                    ),
                });
                self.transfer = None;
                true
            }
            SftpEvent::Cancelled { kind, files, bytes } => {
                self.last_result = Some(TransferResult {
                    ok: true,
                    message: tfn!(
                        "已取消{}：{files} 个文件 · {}（已传部分保留，可续传）",
                        label => kind.label(), files => files ; format_size(bytes)
                    ),
                });
                self.transfer = None;
                true
            }
            SftpEvent::ActionDone(msg) => {
                self.last_result = Some(TransferResult {
                    ok: true,
                    message: msg,
                });
                true
            }
            SftpEvent::Failed(err) => {
                self.last_result = Some(TransferResult {
                    ok: false,
                    message: tfn!("操作失败：{err}", err => err),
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
    Download {
        entries: Vec<RemoteEntry>,
        local_dir: PathBuf,
    },
    Delete(Vec<RemoteEntry>),
    Rename {
        from: String,
        to: String,
    },
    Mkdir {
        parent: String,
        name: String,
    },
    Cancel,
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
    let busy = state.transfer.is_some();
    let upload_dir = state.current_dir.clone();
    let pointer_in_panel = ui
        .pointer()
        .is_some_and(|p| state.contains_pointer(p, ui.window_size()));

    // 处理从 Finder / 资源管理器拖入的文件与文件夹。
    if !dropped.is_empty() && !busy && pointer_in_panel {
        action = SftpPanelAction::Upload {
            paths: dropped.to_vec(),
            remote_dir: upload_dir.clone(),
        };
    }
    let mut enqueue: Vec<PathBuf> = Vec::new();
    let mut download_targets: Vec<RemoteEntry> = Vec::new();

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

        // 文件操作工具栏
        ui.row()
            .w_fill()
            .items_center()
            .gap(4)
            .px(10)
            .py(6)
            .children(|ui| {
                if ui
                    .button(tr!("上传"))
                    .icon(IconName::Upload)
                    .ghost()
                    .disabled(busy)
                    .tooltip(tr!("选择本地文件上传到当前目录"))
                    .clicked()
                {
                    ui.show_file_dialog(
                        SFTP_FILES_DIALOG,
                        FileDialog::open_files().title(tr!("选择要上传的文件")),
                    );
                }
                if ui
                    .button("")
                    .icon(IconName::Folder)
                    .icon_only()
                    .ghost()
                    .disabled(busy)
                    .tooltip(tr!("上传整个文件夹（含子目录）"))
                    .clicked()
                {
                    ui.show_file_dialog(
                        SFTP_FOLDER_DIALOG,
                        FileDialog::open_folder().title(tr!("选择要上传的文件夹（含子目录）")),
                    );
                }
                if ui
                    .button(tr!("下载"))
                    .icon(IconName::Download)
                    .ghost()
                    .disabled(busy || state.selected.is_none())
                    .tooltip(tr!("下载选中的文件或目录到本地"))
                    .clicked()
                    && let Some(entry) = state.selected_entry()
                {
                    download_targets.push(entry.clone());
                    state.pending_download = download_targets.clone();
                    ui.show_file_dialog(
                        SFTP_DOWNLOAD_DIALOG,
                        FileDialog::open_folder().title(tr!("选择下载保存目录")),
                    );
                }
                ui.spacer();
                if ui
                    .button("")
                    .icon(IconName::Plus)
                    .icon_only()
                    .ghost()
                    .disabled(busy)
                    .tooltip(tr!("新建目录"))
                    .clicked()
                {
                    state.pending_input = Some(SftpInput::Mkdir);
                    state.input_text.clear();
                }
                if ui
                    .button("")
                    .icon(IconName::Edit)
                    .icon_only()
                    .ghost()
                    .disabled(busy || state.selected.is_none())
                    .tooltip(tr!("重命名选中项"))
                    .clicked()
                    && let Some((path, name)) = state
                        .selected_entry()
                        .map(|e| (e.path.clone(), e.name.clone()))
                {
                    state.pending_input = Some(SftpInput::Rename { from: path });
                    state.input_text = name;
                }
                if ui
                    .button("")
                    .icon(IconName::Trash)
                    .icon_only()
                    .ghost()
                    .disabled(busy || state.selected.is_none())
                    .tooltip(tr!("删除选中项"))
                    .clicked()
                    && let Some(entry) = state.selected_entry()
                {
                    state.pending_delete = Some(vec![entry.clone()]);
                }
                if busy
                    && ui
                        .button(tr!("取消"))
                        .ghost()
                        .tooltip(tr!("取消当前传输，已传部分可续传"))
                        .clicked()
                {
                    action = SftpPanelAction::Cancel;
                }
            });

        // 新建目录 / 重命名内联输入
        if let Some(input) = state.pending_input.clone() {
            let label = match input {
                SftpInput::Mkdir => tr!("新目录名"),
                SftpInput::Rename { .. } => tr!("新名称"),
            };
            ui.row()
                .w_fill()
                .items_center()
                .gap(6)
                .px(10)
                .py(4)
                .children(|ui| {
                    ui.text(label).text_sm().muted();
                    let submitted = ui
                        .text_input(&mut state.input_text)
                        .w_fill()
                        .placeholder(tr!("输入名称并按回车"))
                        .submitted();
                    if submitted && !state.input_text.trim().is_empty() {
                        let name = state.input_text.trim().to_string();
                        match input {
                            SftpInput::Mkdir => {
                                action = SftpPanelAction::Mkdir {
                                    parent: state.current_dir.clone(),
                                    name,
                                };
                            }
                            SftpInput::Rename { from } => {
                                action = SftpPanelAction::Rename { from, to: name };
                            }
                        }
                        state.pending_input = None;
                        state.input_text.clear();
                    }
                    if ui
                        .button("")
                        .icon(IconName::Close)
                        .icon_only()
                        .ghost()
                        .clicked()
                    {
                        state.pending_input = None;
                        state.input_text.clear();
                    }
                });
        }

        // 拖放上传区
        let zone_bg = if hover_files {
            t.accent.mix(t.surface, 0.82)
        } else {
            t.surface
        };
        ui.column()
            .w_fill()
            .px(10)
            .py(6)
            .gap(4)
            .rounded(10)
            .bg(zone_bg)
            .bordered()
            .children(|ui| {
                ui.row().w_fill().items_center().gap(6).children(|ui| {
                    ui.text(if hover_files {
                        tr!("松开即可上传到当前目录")
                    } else {
                        tr!("拖拽本地文件或文件夹到此处上传")
                    })
                    .text_sm()
                    .muted()
                    .truncate()
                    .w_fill();
                    if let Some(transfer) = &state.transfer {
                        ui.text(tf!("{}/{} 文件", transfer.files_done, transfer.files_total))
                            .text_sm()
                            .muted();
                    } else {
                        ui.text(tf!("{} 项", state.entries.len())).text_sm().muted();
                    }
                });
            });

        if let Some(err) = &state.error {
            ui.text(err).text_sm().text_color(t.danger).truncate();
        }

        // 远端目录列表（名称 / 大小 / 权限 / 修改时间）
        let columns = [
            TableColumn::new(tr!("名称")).w_fill(),
            TableColumn::new(tr!("大小")).w(62),
            TableColumn::new(tr!("权限")).w(74),
            TableColumn::new(tr!("修改时间")).w(88),
        ];
        let mut table_resp = None;
        let activated = if state.loading {
            ui.text(tr!("正在读取远端目录…")).text_sm().muted();
            None
        } else if state.entries.is_empty() {
            ui.empty(tr!("目录为空"))
                .icon(IconName::FolderOpen)
                .description(tr!("可将本地文件或文件夹拖入上方区域上传"));
            None
        } else {
            let resp = ui
                .table(&columns, state.entries.len())
                .h_fill()
                .selected(&mut state.selected)
                .show(|row, i| {
                    let entry = &state.entries[i];
                    let perm = format_permissions(entry);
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
                            ui.text(&entry.name)
                                .truncate()
                                .w_fill()
                                .tooltip(perm.clone());
                        });
                    });
                    row.text(if entry.is_dir {
                        "--".to_string()
                    } else {
                        format_size(entry.size)
                    })
                    .text_sm()
                    .muted();
                    row.text(perm).text_sm().muted().mono();
                    row.text(
                        entry
                            .modified
                            .map(format_modified)
                            .unwrap_or_else(|| "--".into()),
                    )
                    .text_sm()
                    .muted();
                });
            let activated = resp.activated();
            table_resp = Some(resp);
            activated
        };

        // 右键菜单：下载 / 重命名 / 删除 / 复制路径
        if let Some(resp) = table_resp.as_ref()
            && let Some(entry) = state.selected_entry().cloned()
        {
            ui.context_menu(&resp.response()).children(|ui| {
                if ui.menu_item(tr!("下载")).icon(IconName::Download).clicked() && !busy {
                    download_targets.push(entry.clone());
                    state.pending_download = download_targets.clone();
                    ui.show_file_dialog(
                        SFTP_DOWNLOAD_DIALOG,
                        FileDialog::open_folder().title(tr!("选择下载保存目录")),
                    );
                }
                if ui.menu_item(tr!("重命名")).icon(IconName::Edit).clicked() && !busy {
                    state.pending_input = Some(SftpInput::Rename {
                        from: entry.path.clone(),
                    });
                    state.input_text = entry.name.clone();
                }
                if ui
                    .menu_item(tr!("复制远端路径"))
                    .icon(IconName::Copy)
                    .clicked()
                {
                    action = SftpPanelAction::CopyText(entry.path.clone());
                }
                ui.menu_separator();
                if ui
                    .menu_item(tr!("删除"))
                    .icon(IconName::Trash)
                    .danger()
                    .clicked()
                    && !busy
                {
                    state.pending_delete = Some(vec![entry.clone()]);
                }
            });
        }

        if let Some(index) = activated
            && let Some(entry) = state.entries.get(index)
        {
            if entry.is_dir {
                state.navigate(entry.path.clone());
                action = SftpPanelAction::List(state.current_dir.clone());
            } else {
                action = SftpPanelAction::CopyText(entry.path.clone());
            }
        }

        // 底部传输进度、实时速率与 ETA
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
                    ui.text(tfn!("正在{label}", label => transfer.kind.label()))
                        .font_medium();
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

    // 删除确认对话框
    if let Some(targets) = state.pending_delete.clone() {
        let title = if targets.len() == 1 {
            tf!("删除「{}」？", targets[0].name)
        } else {
            tf!("删除选中的 {} 项？", targets.len())
        };
        let description = tr!("目录将连同全部子内容一并删除，且无法撤销。");
        if ui
            .alert_dialog(SFTP_DELETE_DIALOG, title)
            .description(description)
            .confirm(tr!("删除"))
            .danger()
            .confirmed()
        {
            action = SftpPanelAction::Delete(targets);
            state.pending_delete = None;
        }
    }

    if let Some(paths) = ui.file_dialog_result(SFTP_FILES_DIALOG) {
        enqueue.extend(paths.iter().cloned());
    }
    if let Some(paths) = ui.file_dialog_result(SFTP_FOLDER_DIALOG) {
        enqueue.extend(paths.iter().cloned());
    }
    if !enqueue.is_empty() && !busy && matches!(action, SftpPanelAction::None) {
        action = SftpPanelAction::Upload {
            paths: enqueue,
            remote_dir: upload_dir,
        };
    }
    if let Some(paths) = ui.file_dialog_result(SFTP_DOWNLOAD_DIALOG) {
        let target_dir = paths.first().cloned();
        let targets = std::mem::take(&mut state.pending_download);
        if let (Some(local_dir), Some(_)) = (target_dir, (!targets.is_empty()).then_some(())) {
            action = SftpPanelAction::Download {
                entries: targets,
                local_dir,
            };
        }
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

/// 将 SFTP 权限位格式化为 `-rw-r--r--` / `drwxr-xr-x` 形式。
pub fn format_permissions(entry: &RemoteEntry) -> String {
    let mut out = String::with_capacity(10);
    out.push(if entry.is_symlink {
        'l'
    } else if entry.is_dir {
        'd'
    } else {
        '-'
    });
    if let Some(mode) = entry.permissions {
        for shift in [6, 3, 0] {
            let bits = (mode >> shift) & 0o7;
            out.push(if bits & 0o4 != 0 { 'r' } else { '-' });
            out.push(if bits & 0o2 != 0 { 'w' } else { '-' });
            out.push(if bits & 0o1 != 0 { 'x' } else { '-' });
        }
    } else {
        out.push_str("?????????");
    }
    out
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
    fn formats_unix_permissions() {
        let file = RemoteEntry {
            name: "a.txt".into(),
            path: "/a.txt".into(),
            is_dir: false,
            is_symlink: false,
            size: 1,
            modified: None,
            permissions: Some(0o644),
        };
        assert_eq!(format_permissions(&file), "-rw-r--r--");
        let dir = RemoteEntry {
            name: "docs".into(),
            path: "/docs".into(),
            is_dir: true,
            is_symlink: false,
            size: 0,
            modified: None,
            permissions: Some(0o755),
        };
        assert_eq!(format_permissions(&dir), "drwxr-xr-x");
        let link = RemoteEntry {
            is_symlink: true,
            permissions: None,
            ..dir
        };
        assert_eq!(format_permissions(&link), "l?????????");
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
                    permissions: Some(0o755),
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
                kind: TransferKind::Upload,
                files: 1,
                bytes: 10,
                elapsed_secs: 1.0,
                avg_speed_bps: 10.0,
            },
            "s1"
        ));
        assert!(state.last_result.as_ref().is_some_and(|r| r.ok));
        assert!(state.apply_event(SftpEvent::ActionDone("已删除 1 项".into()), "s1"));
        state.close();
        assert!(!state.open);
    }
}
