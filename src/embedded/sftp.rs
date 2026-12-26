//! 基于 `russh-sftp` 的远端文件管理：目录浏览、上传/下载（含断点续传）、
//! 删除、重命名、新建目录与取消传输。
//!
//! 每条 SSH 连接复用一个持久 SFTP 子系统会话；所有操作通过事件队列回传给 UI。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use russh::client::Handle;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FilePermissions, OpenFlags};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, SeekFrom};

use crate::embedded::session::{ClientHandler, EventSender, SessionEvent};

/// 传输方向。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TransferKind {
    #[default]
    Upload,
    Download,
}

impl TransferKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Upload => tr!("上传"),
            Self::Download => tr!("下载"),
        }
    }
}

/// 后台 SFTP 任务处理的请求。
#[derive(Debug, Clone)]
pub enum SftpRequest {
    List {
        path: String,
    },
    Upload {
        paths: Vec<PathBuf>,
        remote_dir: String,
        cancel: Arc<AtomicBool>,
    },
    Download {
        entries: Vec<RemoteEntry>,
        local_dir: PathBuf,
        cancel: Arc<AtomicBool>,
    },
    Delete {
        entries: Vec<RemoteEntry>,
    },
    Rename {
        from: String,
        to: String,
    },
    Mkdir {
        parent: String,
        name: String,
    },
}

/// 远端目录中的一项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub modified: Option<u64>,
    /// POSIX 权限位（如 `0o644`）；服务器不提供时为 `None`。
    pub permissions: Option<u32>,
}

/// 目录列表、传输进度与文件操作事件。
#[derive(Debug, Clone)]
pub enum SftpEvent {
    Listed {
        path: String,
        entries: Vec<RemoteEntry>,
        error: Option<String>,
    },
    Started {
        kind: TransferKind,
        files: usize,
        bytes: u64,
    },
    Progress {
        kind: TransferKind,
        file: String,
        done_bytes: u64,
        total_bytes: u64,
        files_done: usize,
        files_total: usize,
        speed_bps: f64,
        eta_secs: Option<f64>,
    },
    Finished {
        kind: TransferKind,
        files: usize,
        bytes: u64,
        elapsed_secs: f64,
        avg_speed_bps: f64,
    },
    Cancelled {
        kind: TransferKind,
        files: usize,
        bytes: u64,
    },
    ActionDone(String),
    Failed(String),
}

/// 在已认证的 SSH 连接上打开持久 SFTP 子系统。
pub async fn open(session: &Handle<ClientHandler>) -> Result<SftpSession, String> {
    let channel = session
        .channel_open_session()
        .await
        .map_err(|err| tfn!("打开 SFTP 通道失败：{err}", err => err))?;
    channel
        .request_subsystem(true, "sftp")
        .await
        .map_err(|err| tfn!("启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}", err => err))?;
    SftpSession::new(channel.into_stream())
        .await
        .map_err(|err| tfn!("初始化 SFTP 会话失败：{err}", err => err))
}

/// 读取远端目录并按「目录优先、名称排序」返回。
pub async fn list(sftp: &SftpSession, path: &str, events: &EventSender) {
    let target = if path.trim().is_empty() {
        "."
    } else {
        path.trim()
    };
    let canonical = match sftp.canonicalize(target).await {
        Ok(path) => path.to_string(),
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Listed {
                path: target.to_string(),
                entries: Vec::new(),
                error: Some(
                    tfn!("读取远端目录「{target}」失败：{err}", target => target, err => err),
                ),
            }));
            return;
        }
    };
    let dir = match sftp.read_dir(&canonical).await {
        Ok(dir) => dir,
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Listed {
                path: canonical,
                entries: Vec::new(),
                error: Some(tfn!("读取远端目录失败：{err}", err => err)),
            }));
            return;
        }
    };
    let mut entries = Vec::new();
    for item in dir {
        let name = item.file_name().to_string();
        let meta = item.metadata();
        let file_type = meta.file_type();
        entries.push(RemoteEntry {
            name: name.clone(),
            path: join_remote(&canonical, &name),
            is_dir: file_type.is_dir(),
            is_symlink: file_type.is_symlink(),
            size: meta.len(),
            modified: meta.modified().ok().map(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
            }),
            permissions: unix_mode(&meta.permissions()),
        });
    }
    sort_entries(&mut entries);
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Listed {
        path: canonical,
        entries,
        error: None,
    }));
}

fn unix_mode(perms: &FilePermissions) -> Option<u32> {
    let mut mode = 0u32;
    if perms.owner_read {
        mode |= 0o400;
    }
    if perms.owner_write {
        mode |= 0o200;
    }
    if perms.owner_exec {
        mode |= 0o100;
    }
    if perms.group_read {
        mode |= 0o040;
    }
    if perms.group_write {
        mode |= 0o020;
    }
    if perms.group_exec {
        mode |= 0o010;
    }
    if perms.other_read {
        mode |= 0o004;
    }
    if perms.other_write {
        mode |= 0o002;
    }
    if perms.other_exec {
        mode |= 0o001;
    }
    (mode != 0).then_some(mode)
}

fn sort_entries(entries: &mut [RemoteEntry]) {
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
}

/// 展开本地文件与文件夹，得到 `(本地路径, 相对上传根的路径)` 列表。
///
/// 上传文件夹时保留其目录名与内部层级；上传单个文件时相对路径就是文件名。
pub fn collect_files(paths: &[PathBuf]) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for path in paths {
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if meta.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                out.push((path.clone(), name.to_string()));
            }
        } else if meta.is_dir() {
            let root_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("upload")
                .to_string();
            collect_dir(path, &root_name, &mut out);
        }
    }
    out
}

fn collect_dir(dir: &Path, rel: &str, out: &mut Vec<(PathBuf, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let child_rel = format!("{rel}/{name}");
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            out.push((path, child_rel));
        } else if meta.is_dir() {
            collect_dir(&path, &child_rel, out);
        }
    }
}

fn join_remote(base: &str, rel: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        rel.to_string()
    } else {
        format!("{base}/{rel}")
    }
}

fn join_local(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for part in rel.split('/').filter(|s| !s.is_empty() && *s != ".") {
        out.push(part);
    }
    out
}

/// 滑动窗口速率与 ETA 追踪器，上传与下载共用。
struct ProgressTracker {
    started: Instant,
    window_start: Instant,
    window_bytes: u64,
    last_emit: Instant,
    last_speed: f64,
    done_bytes: u64,
}

impl ProgressTracker {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            window_start: now,
            window_bytes: 0,
            last_emit: now,
            last_speed: 0.0,
            done_bytes: 0,
        }
    }

    fn add(&mut self, bytes: u64) -> (f64, bool) {
        self.done_bytes += bytes;
        self.window_bytes += bytes;
        let now = Instant::now();
        let window_secs = now.duration_since(self.window_start).as_secs_f64();
        if window_secs >= 0.25 {
            self.last_speed = self.window_bytes as f64 / window_secs;
            self.window_bytes = 0;
            self.window_start = now;
        }
        let should_emit = now.duration_since(self.last_emit).as_secs_f64() >= 0.1;
        if should_emit {
            self.last_emit = now;
        }
        (self.last_speed, should_emit)
    }

    fn force_emit(&mut self) {
        self.last_emit = Instant::now();
    }

    fn finish(&self) -> (f64, f64) {
        let elapsed = self.started.elapsed().as_secs_f64();
        (
            elapsed,
            if elapsed > 0.0 {
                self.done_bytes as f64 / elapsed
            } else {
                0.0
            },
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_progress(
    events: &EventSender,
    kind: TransferKind,
    file: &str,
    done_bytes: u64,
    total_bytes: u64,
    files_done: usize,
    files_total: usize,
    speed_bps: f64,
) {
    let eta_secs =
        (speed_bps > 0.0).then(|| (total_bytes.saturating_sub(done_bytes)) as f64 / speed_bps);
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Progress {
        kind,
        file: file.to_string(),
        done_bytes,
        total_bytes,
        files_done,
        files_total,
        speed_bps,
        eta_secs,
    }));
}

fn is_cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Relaxed)
}

/// 在持久 SFTP 会话上执行上传（支持断点续传、取消、进度与实时速率）。
pub async fn upload(sftp: &SftpSession, request: SftpUploadRequest, events: &EventSender) {
    let files = collect_files(&request.paths);
    if files.is_empty() {
        let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
            tr!("没有找到可上传的文件或文件夹").into(),
        )));
        return;
    }
    let base = if request.remote_dir.trim().is_empty() {
        ".".to_string()
    } else {
        request.remote_dir.trim().to_string()
    };
    let canonical = match sftp.canonicalize(&base).await {
        Ok(path) => path.to_string(),
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("远端目录「{base}」不存在或不可访问：{err}", base => base, err => err),
            )));
            return;
        }
    };

    // 计算每个文件需要传输的字节数；远端已有且更短的文件从断点继续。
    let mut plan: Vec<(PathBuf, String, String, u64, u64)> = Vec::new();
    for (local, rel) in &files {
        let Ok(local_len) = std::fs::metadata(local).map(|m| m.len()) else {
            continue;
        };
        let remote = join_remote(&canonical, rel);
        let remote_len = match sftp.metadata(&remote).await {
            Ok(meta) if meta.file_type().is_file() => meta.len(),
            _ => 0,
        };
        let offset = if remote_len < local_len {
            remote_len
        } else {
            0
        };
        plan.push((
            local.clone(),
            rel.clone(),
            remote,
            offset,
            local_len - offset,
        ));
    }
    let total: u64 = plan.iter().map(|(_, _, _, _, remaining)| *remaining).sum();
    let files_total = plan.len();
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Started {
        kind: TransferKind::Upload,
        files: files_total,
        bytes: total,
    }));
    if files_total == 0 {
        let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
            tr!("没有找到可上传的文件或文件夹").into(),
        )));
        return;
    }

    let mut tracker = ProgressTracker::new();
    let mut uploaded = 0usize;
    let mut buf = vec![0u8; 64 * 1024];

    for (local, rel, remote, offset, _) in &plan {
        if is_cancelled(&request.cancel) {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Cancelled {
                kind: TransferKind::Upload,
                files: uploaded,
                bytes: tracker.done_bytes,
            }));
            return;
        }
        if let Some(parent) = remote.rsplit_once('/').map(|(p, _)| p)
            && let Err(err) = ensure_dir(sftp, parent).await
        {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("创建远端目录「{parent}」失败：{err}", parent => parent, err => err),
            )));
            return;
        }
        let mut source = match tokio::fs::File::open(local).await {
            Ok(file) => file,
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("读取本地文件「{}」失败：{err}", err => err ; local.display()),
                )));
                return;
            }
        };
        if *offset > 0 && source.seek(SeekFrom::Start(*offset)).await.is_err() {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(tf!(
                "定位本地文件「{}」失败",
                local.display()
            ))));
            return;
        }
        let flags = if *offset > 0 {
            OpenFlags::WRITE | OpenFlags::CREATE
        } else {
            OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::TRUNCATE
        };
        let mut dest = match sftp.open_with_flags(remote.as_str(), flags).await {
            Ok(file) => file,
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("创建远端文件「{remote}」失败：{err}", remote => remote, err => err),
                )));
                return;
            }
        };
        if *offset > 0 && dest.seek(SeekFrom::Start(*offset)).await.is_err() {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("定位远端文件「{remote}」失败", remote => remote),
            )));
            return;
        }
        loop {
            if is_cancelled(&request.cancel) {
                let _ = dest.close().await;
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Cancelled {
                    kind: TransferKind::Upload,
                    files: uploaded,
                    bytes: tracker.done_bytes,
                }));
                return;
            }
            let n = match source.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(err) => {
                    let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                        tfn!("读取「{}」失败：{err}", err => err ; local.display()),
                    )));
                    return;
                }
            };
            if let Err(err) = dest.write_all(&buf[..n]).await {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("写入「{remote}」失败：{err}", remote => remote, err => err),
                )));
                return;
            }
            let (speed, should_emit) = tracker.add(n as u64);
            if should_emit {
                emit_progress(
                    events,
                    TransferKind::Upload,
                    rel,
                    tracker.done_bytes,
                    total.max(tracker.done_bytes),
                    uploaded,
                    files_total,
                    speed,
                );
            }
        }
        if let Err(err) = dest.close().await {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("关闭远端文件「{remote}」失败：{err}", remote => remote, err => err),
            )));
            return;
        }
        uploaded += 1;
        let (speed, _) = tracker.add(0);
        tracker.force_emit();
        emit_progress(
            events,
            TransferKind::Upload,
            rel,
            tracker.done_bytes,
            total.max(tracker.done_bytes),
            uploaded,
            files_total,
            speed,
        );
    }
    let (elapsed, avg_speed_bps) = tracker.finish();
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Finished {
        kind: TransferKind::Upload,
        files: uploaded,
        bytes: tracker.done_bytes,
        elapsed_secs: elapsed,
        avg_speed_bps,
    }));
}

/// 展开远端文件与目录（递归），得到 `(远端路径, 相对下载根路径, 文件字节数)`。
pub async fn collect_remote_files(
    sftp: &SftpSession,
    entries: &[RemoteEntry],
) -> Result<Vec<(String, String, u64)>, String> {
    let mut out = Vec::new();
    for entry in entries {
        collect_remote_entry(sftp, entry, &entry.name, &mut out, 0).await?;
    }
    Ok(out)
}

fn collect_remote_entry<'a>(
    sftp: &'a SftpSession,
    entry: &'a RemoteEntry,
    rel: &'a str,
    out: &'a mut Vec<(String, String, u64)>,
    depth: usize,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>> {
    Box::pin(async move {
        if depth > 32 {
            return Err(tr!("远端目录层级过深，已停止递归").into());
        }
        if entry.is_symlink {
            // 符号链接按普通文件读取，不递归以避免循环。
            out.push((entry.path.clone(), rel.to_string(), entry.size));
            return Ok(());
        }
        if entry.is_dir {
            let dir = sftp
                .read_dir(&entry.path)
                .await
                .map_err(|err| tfn!("读取远端目录「{}」失败：{err}", err => err ; entry.path))?;
            let mut children = Vec::new();
            for item in dir {
                let name = item.file_name().to_string();
                let meta = item.metadata();
                let file_type = meta.file_type();
                children.push(RemoteEntry {
                    name: name.clone(),
                    path: join_remote(&entry.path, &name),
                    is_dir: file_type.is_dir(),
                    is_symlink: file_type.is_symlink(),
                    size: meta.len(),
                    modified: None,
                    permissions: unix_mode(&meta.permissions()),
                });
            }
            sort_entries(&mut children);
            for child in children {
                let child_rel = format!("{rel}/{}", child.name);
                collect_remote_entry(sftp, &child, &child_rel, out, depth + 1).await?;
            }
            return Ok(());
        }
        out.push((entry.path.clone(), rel.to_string(), entry.size));
        Ok(())
    })
}

/// 下载单个文件或整个目录到本地目录；支持断点续传与取消。
pub async fn download(sftp: &SftpSession, request: SftpDownloadRequest, events: &EventSender) {
    let files = match collect_remote_files(sftp, &request.entries).await {
        Ok(files) => files,
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(err)));
            return;
        }
    };
    if files.is_empty() {
        let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
            tr!("所选目录为空，没有可下载的文件").into(),
        )));
        return;
    }
    let mut plan = Vec::new();
    for (remote, rel, remote_len) in &files {
        let local = join_local(&request.local_dir, rel);
        let local_len = tokio::fs::metadata(&local)
            .await
            .map(|m| if m.is_file() { m.len() } else { 0 })
            .unwrap_or(0);
        let offset = if local_len < *remote_len {
            local_len
        } else {
            0
        };
        plan.push((
            remote.clone(),
            rel.clone(),
            local,
            offset,
            remote_len - offset,
        ));
    }
    let total: u64 = plan.iter().map(|(_, _, _, _, remaining)| *remaining).sum();
    let files_total = plan.len();
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Started {
        kind: TransferKind::Download,
        files: files_total,
        bytes: total,
    }));

    let mut tracker = ProgressTracker::new();
    let mut downloaded = 0usize;
    let mut buf = vec![0u8; 64 * 1024];

    for (remote, rel, local, offset, _remaining) in &plan {
        if is_cancelled(&request.cancel) {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Cancelled {
                kind: TransferKind::Download,
                files: downloaded,
                bytes: tracker.done_bytes,
            }));
            return;
        }
        if let Some(parent) = local.parent()
            && let Err(err) = tokio::fs::create_dir_all(parent).await
        {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("创建本地目录「{}」失败：{err}", err => err ; parent.display()),
            )));
            return;
        }
        let mut source = match sftp.open(remote.as_str()).await {
            Ok(file) => file,
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("打开远端文件「{remote}」失败：{err}", remote => remote, err => err),
                )));
                return;
            }
        };
        if *offset > 0 && source.seek(SeekFrom::Start(*offset)).await.is_err() {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("定位远端文件「{remote}」失败", remote => remote),
            )));
            return;
        }
        let mut dest = match tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(*offset == 0)
            .open(local)
            .await
        {
            Ok(file) => file,
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("创建本地文件「{}」失败：{err}", err => err ; local.display()),
                )));
                return;
            }
        };
        if *offset > 0 && dest.seek(SeekFrom::End(0)).await.is_err() {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(tf!(
                "定位本地文件「{}」失败",
                local.display()
            ))));
            return;
        }
        loop {
            if is_cancelled(&request.cancel) {
                let _ = dest.flush().await;
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Cancelled {
                    kind: TransferKind::Download,
                    files: downloaded,
                    bytes: tracker.done_bytes,
                }));
                return;
            }
            let n = match source.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(err) => {
                    let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                        tfn!("读取远端文件「{remote}」失败：{err}", remote => remote, err => err),
                    )));
                    return;
                }
            };
            if let Err(err) = dest.write_all(&buf[..n]).await {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("写入本地文件「{}」失败：{err}", err => err ; local.display()),
                )));
                return;
            }
            let (speed, should_emit) = tracker.add(n as u64);
            if should_emit {
                emit_progress(
                    events,
                    TransferKind::Download,
                    rel,
                    tracker.done_bytes,
                    total.max(tracker.done_bytes),
                    downloaded,
                    files_total,
                    speed,
                );
            }
        }
        if let Err(err) = dest.flush().await {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("保存本地文件「{}」失败：{err}", err => err ; local.display()),
            )));
            return;
        }
        downloaded += 1;
        let (speed, _) = tracker.add(0);
        tracker.force_emit();
        emit_progress(
            events,
            TransferKind::Download,
            rel,
            tracker.done_bytes,
            total.max(tracker.done_bytes),
            downloaded,
            files_total,
            speed,
        );
    }
    let (elapsed, avg_speed_bps) = tracker.finish();
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Finished {
        kind: TransferKind::Download,
        files: downloaded,
        bytes: tracker.done_bytes,
        elapsed_secs: elapsed,
        avg_speed_bps,
    }));
}

/// 递归删除远端文件或目录（先清空目录内容再删除目录本身）。
pub async fn delete(sftp: &SftpSession, entries: &[RemoteEntry], events: &EventSender) {
    let mut removed = 0usize;
    for entry in entries {
        if let Err(err) = remove_entry(sftp, entry, 0).await {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(err)));
            return;
        }
        removed += 1;
    }
    let _ = events.send(SessionEvent::Sftp(SftpEvent::ActionDone(tf!(
        "已删除 {} 项",
        removed
    ))));
}

fn remove_entry<'a>(
    sftp: &'a SftpSession,
    entry: &'a RemoteEntry,
    depth: usize,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>> {
    Box::pin(async move {
        if depth > 32 {
            return Err(tr!("远端目录层级过深，已停止删除").into());
        }
        if entry.is_dir && !entry.is_symlink {
            let dir = sftp
                .read_dir(&entry.path)
                .await
                .map_err(|err| tfn!("读取远端目录「{}」失败：{err}", err => err ; entry.path))?;
            let mut children = Vec::new();
            for item in dir {
                let name = item.file_name().to_string();
                let meta = item.metadata();
                let file_type = meta.file_type();
                children.push(RemoteEntry {
                    name: name.clone(),
                    path: join_remote(&entry.path, &name),
                    is_dir: file_type.is_dir(),
                    is_symlink: file_type.is_symlink(),
                    size: meta.len(),
                    modified: None,
                    permissions: unix_mode(&meta.permissions()),
                });
            }
            for child in children {
                remove_entry(sftp, &child, depth + 1).await?;
            }
            sftp.remove_dir(&entry.path)
                .await
                .map_err(|err| tfn!("删除远端目录「{}」失败：{err}", err => err ; entry.path))
        } else {
            sftp.remove_file(&entry.path)
                .await
                .map_err(|err| tfn!("删除远端文件「{}」失败：{err}", err => err ; entry.path))
        }
    })
}

/// 重命名远端文件/目录。
pub async fn rename(sftp: &SftpSession, from: &str, to: &str, events: &EventSender) {
    match sftp.rename(from, to).await {
        Ok(()) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::ActionDone(tfn!(
                "已重命名为「{to}」",
                to => to
            ))));
        }
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("重命名「{from}」失败：{err}", from => from, err => err),
            )));
        }
    }
}

/// 在当前目录下新建子目录。
pub async fn mkdir(sftp: &SftpSession, parent: &str, name: String, events: &EventSender) {
    let target = join_remote(parent, &name);
    if sftp.metadata(&target).await.is_ok() {
        let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
            tfn!("「{target}」已存在", target => target),
        )));
        return;
    }
    match sftp.create_dir(&target).await {
        Ok(()) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::ActionDone(tfn!(
                "已创建目录「{name}」",
                name => name
            ))));
        }
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("创建目录「{target}」失败：{err}", target => target, err => err),
            )));
        }
    }
}

/// 兼容旧调用点的上传请求结构。
#[derive(Debug, Clone)]
pub struct SftpUploadRequest {
    pub paths: Vec<PathBuf>,
    pub remote_dir: String,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug, Clone)]
pub struct SftpDownloadRequest {
    pub entries: Vec<RemoteEntry>,
    pub local_dir: PathBuf,
    pub cancel: Arc<AtomicBool>,
}

/// 按层级创建远端目录；已存在则直接跳过。
async fn ensure_dir(sftp: &SftpSession, path: &str) -> Result<(), String> {
    if path.is_empty() || path == "." || path == "/" {
        return Ok(());
    }
    let mut current = if path.starts_with('/') {
        String::from("/")
    } else {
        String::new()
    };
    for part in path.split('/').filter(|s| !s.is_empty() && *s != ".") {
        if !current.is_empty() && !current.ends_with('/') {
            current.push('/');
        }
        current.push_str(part);
        if sftp.metadata(&current).await.is_ok() {
            continue;
        }
        if let Err(err) = sftp.create_dir(&current).await
            && sftp.metadata(&current).await.is_err()
        {
            return Err(err.to_string());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_files_and_folders_recursively() {
        let dir = std::env::temp_dir().join(format!("keyterm-sftp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("root/sub")).unwrap();
        std::fs::write(dir.join("root/a.txt"), b"hello").unwrap();
        std::fs::write(dir.join("root/sub/b.txt"), b"world!").unwrap();
        std::fs::write(dir.join("single.log"), b"1234").unwrap();

        let paths = vec![dir.join("root"), dir.join("single.log")];
        let files = collect_files(&paths);
        assert_eq!(files.len(), 3);
        assert!(files.iter().any(|(_, rel)| rel == "root/a.txt"));
        assert!(files.iter().any(|(_, rel)| rel == "root/sub/b.txt"));
        assert!(files.iter().any(|(_, rel)| rel == "single.log"));
        assert_eq!(join_remote("/tmp/out", "root/a.txt"), "/tmp/out/root/a.txt");
        assert_eq!(join_remote(".", "a.txt"), "./a.txt");
        assert_eq!(
            join_local(Path::new("/tmp/dl"), "sub/a.txt"),
            PathBuf::from("/tmp/dl/sub/a.txt")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sorts_directories_before_files() {
        let mut entries = vec![
            RemoteEntry {
                name: "z.txt".into(),
                path: "/z.txt".into(),
                is_dir: false,
                is_symlink: false,
                size: 10,
                modified: None,
                permissions: None,
            },
            RemoteEntry {
                name: "alpha".into(),
                path: "/alpha".into(),
                is_dir: true,
                is_symlink: false,
                size: 0,
                modified: None,
                permissions: None,
            },
            RemoteEntry {
                name: "Beta".into(),
                path: "/Beta".into(),
                is_dir: true,
                is_symlink: false,
                size: 0,
                modified: None,
                permissions: None,
            },
            RemoteEntry {
                name: "a.txt".into(),
                path: "/a.txt".into(),
                is_dir: false,
                is_symlink: false,
                size: 1,
                modified: None,
                permissions: None,
            },
        ];
        sort_entries(&mut entries);
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "Beta", "a.txt", "z.txt"]);
    }
}
