//! SFTP 上传对话框：选择本地文件/文件夹与远端目标目录，显示上传进度。

use std::path::PathBuf;

use cpui::{FileDialog, IconName, Key, Ui};

use crate::embedded::sftp::{SftpEvent, collect_files, total_bytes};

use super::{SFTP_DIALOG, SFTP_FILES_DIALOG, SFTP_FOLDER_DIALOG};

#[derive(Default)]
pub struct SftpState {
    pub session_id: Option<String>,
    pub host_label: String,
    pub paths: Vec<PathBuf>,
    pub remote_dir: String,
    pub uploading: bool,
}

impl SftpState {
    pub fn begin(&mut self, session_id: String, host_label: String) {
        self.session_id = Some(session_id);
        self.host_label = host_label;
        self.remote_dir = ".".into();
        self.uploading = false;
    }

    pub fn clear(&mut self) {
        self.session_id = None;
        self.host_label.clear();
        self.paths.clear();
        self.remote_dir.clear();
        self.uploading = false;
    }
}

pub enum SftpAction {
    None,
    Start {
        session_id: String,
        paths: Vec<PathBuf>,
        remote_dir: String,
    },
    Close,
}

pub fn show(ui: &mut Ui<'_>, state: &mut SftpState, status: Option<&SftpEvent>) -> SftpAction {
    if state.session_id.is_none() {
        return SftpAction::None;
    }
    if matches!(status, Some(SftpEvent::Started { .. })) {
        state.uploading = true;
    } else if matches!(
        status,
        Some(SftpEvent::Finished { .. } | SftpEvent::Failed(_))
    ) {
        state.uploading = false;
    }

    let mut action = SftpAction::None;
    let mut close = false;
    let files = collect_files(&state.paths);
    let bytes = total_bytes(&files);

    ui.dialog(SFTP_DIALOG).title("SFTP 上传").children(|ui| {
        ui.column().w_fill().gap(12).children(|ui| {
            ui.column().w_fill().gap(3).children(|ui| {
                ui.text("上传文件到远端主机").font_semibold();
                ui.text(&state.host_label).text_sm().mono().muted();
            });

            ui.row().w_fill().gap(8).children(|ui| {
                if ui
                    .button("选择文件…")
                    .icon(IconName::File)
                    .disabled(state.uploading)
                    .clicked()
                {
                    ui.show_file_dialog(
                        SFTP_FILES_DIALOG,
                        FileDialog::open_files().title("选择要上传的文件"),
                    );
                }
                if ui
                    .button("选择文件夹…")
                    .icon(IconName::FolderOpen)
                    .disabled(state.uploading)
                    .clicked()
                {
                    ui.show_file_dialog(
                        SFTP_FOLDER_DIALOG,
                        FileDialog::open_folder().title("选择要上传的文件夹（含子目录）"),
                    );
                }
                ui.spacer();
                if !state.paths.is_empty()
                    && !state.uploading
                    && ui.button("清空").ghost().clicked()
                {
                    state.paths.clear();
                }
            });

            if state.paths.is_empty() {
                ui.text("尚未选择本地文件或文件夹").text_sm().muted();
            } else {
                let mut remove_index = None;
                ui.column().w_fill().gap(4).children(|ui| {
                    for (idx, path) in state.paths.iter().enumerate() {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            ui.text(path.display().to_string())
                                .text_sm()
                                .mono()
                                .truncate()
                                .w_fill();
                            if !state.uploading
                                && ui
                                    .button("")
                                    .icon(IconName::Close)
                                    .icon_only()
                                    .ghost()
                                    .tooltip("移除该项")
                                    .clicked()
                            {
                                remove_index = Some(idx);
                            }
                        });
                    }
                    ui.text(format!(
                        "共 {} 个文件 · {}（文件夹将保留原有层级）",
                        files.len(),
                        format_size(bytes)
                    ))
                    .text_sm()
                    .muted();
                });
                if let Some(idx) = remove_index {
                    state.paths.remove(idx);
                }
            }

            ui.column().w_fill().gap(5).children(|ui| {
                ui.text("远端目标目录").text_sm().font_medium();
                ui.text_input(&mut state.remote_dir)
                    .disabled(state.uploading)
                    .w_fill()
                    .placeholder("例如 /tmp/uploads 或 . （远端家目录）");
            });

            if let Some(status) = status {
                let text = match status {
                    SftpEvent::Started { files, bytes } => {
                        format!("正在准备上传 {files} 个文件（{}）…", format_size(*bytes))
                    }
                    SftpEvent::Progress {
                        file,
                        done_bytes,
                        total_bytes,
                    } => format!(
                        "正在上传 {file} · {} / {}（{}%）",
                        format_size(*done_bytes),
                        format_size(*total_bytes),
                        (*done_bytes * 100)
                            .checked_div(*total_bytes)
                            .unwrap_or(100)
                            .min(100)
                    ),
                    SftpEvent::Finished { files, bytes } => {
                        format!("✓ 上传完成：{files} 个文件，{}", format_size(*bytes))
                    }
                    SftpEvent::Failed(err) => format!("✗ 上传失败：{err}"),
                };
                ui.text(text).text_sm().muted();
            }

            ui.row().w_fill().justify_end().gap(8).children(|ui| {
                close = ui
                    .button(if state.uploading {
                        "后台上传"
                    } else {
                        "关闭"
                    })
                    .clicked();
                if !state.uploading
                    && ui
                        .button("开始上传")
                        .primary()
                        .disabled(files.is_empty())
                        .clicked()
                    && let Some(session_id) = state.session_id.clone()
                {
                    action = SftpAction::Start {
                        session_id,
                        paths: state.paths.clone(),
                        remote_dir: state.remote_dir.clone(),
                    };
                }
            });
        })
    });

    if ui.take_key(Key::Escape) && !state.uploading {
        close = true;
    }

    if let Some(paths) = ui.file_dialog_result(SFTP_FILES_DIALOG) {
        state.paths.extend(paths.iter().cloned());
    }
    if let Some(paths) = ui.file_dialog_result(SFTP_FOLDER_DIALOG) {
        state.paths.extend(paths.iter().cloned());
    }

    if close {
        return SftpAction::Close;
    }
    action
}

fn format_size(bytes: u64) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(1024 * 1024 * 2), "2.0 MB");
    }

    #[test]
    fn state_begin_and_clear() {
        let mut state = SftpState::default();
        state.begin("s1".into(), "root@host:22".into());
        state.paths.push(PathBuf::from("/tmp/a.txt"));
        state.uploading = true;
        assert_eq!(state.session_id.as_deref(), Some("s1"));
        assert_eq!(state.remote_dir, ".");
        state.clear();
        assert!(state.session_id.is_none());
        assert!(state.paths.is_empty());
        assert!(!state.uploading);
    }
}
