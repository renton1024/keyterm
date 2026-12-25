//! 基于 `russh-sftp` 的远端目录浏览与文件上传。
//!
//! 每条 SSH 连接复用一个持久 SFTP 子系统会话：目录列表、上传进度与速度
//! 均通过会话事件队列回传给 UI。

use std::path::{Path, PathBuf};
use std::time::Instant;

use russh::client::Handle;
use russh_sftp::client::SftpSession;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::embedded::session::{ClientHandler, EventSender, SessionEvent};

/// 后台 SFTP 任务处理的请求。
#[derive(Debug, Clone)]
pub enum SftpRequest {
    List {
        path: String,
    },
    Upload {
        paths: Vec<PathBuf>,
        remote_dir: String,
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
}

/// 目录列表与传输进度事件。
#[derive(Debug, Clone)]
pub enum SftpEvent {
    Listed {
        path: String,
        entries: Vec<RemoteEntry>,
        error: Option<String>,
    },
    Started {
        files: usize,
        bytes: u64,
    },
    Progress {
        file: String,
        done_bytes: u64,
        total_bytes: u64,
        files_done: usize,
        files_total: usize,
        speed_bps: f64,
        eta_secs: Option<f64>,
    },
    Finished {
        files: usize,
        bytes: u64,
        elapsed_secs: f64,
        avg_speed_bps: f64,
    },
    Failed(String),
}

/// 在已认证的 SSH 连接上打开持久 SFTP 子系统。
pub async fn open(session: &mut Handle<ClientHandler>) -> Result<SftpSession, String> {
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
        });
    }
    sort_entries(&mut entries);
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Listed {
        path: canonical,
        entries,
        error: None,
    }));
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

/// 统计待上传文件总字节数，用于进度显示。
pub fn total_bytes(files: &[(PathBuf, String)]) -> u64 {
    files
        .iter()
        .filter_map(|(local, _)| std::fs::metadata(local).ok())
        .map(|m| m.len())
        .sum()
}

fn join_remote(base: &str, rel: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        rel.to_string()
    } else {
        format!("{base}/{rel}")
    }
}

/// 在持久 SFTP 会话上执行上传，持续回报字节进度、实时速率与预计剩余时间。
pub async fn upload(
    sftp: &SftpSession,
    request: crate::embedded::sftp::SftpUploadRequest,
    events: &EventSender,
) {
    let files = collect_files(&request.paths);
    if files.is_empty() {
        let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
            tr!("没有找到可上传的文件或文件夹").into(),
        )));
        return;
    }
    let total = total_bytes(&files);
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Started {
        files: files.len(),
        bytes: total,
    }));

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

    let started = Instant::now();
    let mut window_start = started;
    let mut window_bytes = 0u64;
    let mut last_emit = started;
    let mut last_speed = 0.0f64;
    let mut done_bytes = 0u64;
    let mut uploaded = 0usize;
    let files_total = files.len();
    let mut buf = vec![0u8; 64 * 1024];

    for (local, rel) in &files {
        let remote = join_remote(&canonical, rel);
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
        let mut dest = match sftp.create(&remote).await {
            Ok(file) => file,
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("创建远端文件「{remote}」失败：{err}", remote => remote, err => err),
                )));
                return;
            }
        };
        loop {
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
            done_bytes += n as u64;
            window_bytes += n as u64;
            let now = Instant::now();
            let window_secs = now.duration_since(window_start).as_secs_f64();
            if window_secs >= 0.25 {
                last_speed = window_bytes as f64 / window_secs;
                window_bytes = 0;
                window_start = now;
            }
            if now.duration_since(last_emit).as_secs_f64() >= 0.1 {
                emit_progress(
                    events,
                    rel,
                    done_bytes,
                    total.max(done_bytes),
                    uploaded,
                    files_total,
                    last_speed,
                );
                last_emit = now;
            }
        }
        if let Err(err) = dest.close().await {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("关闭远端文件「{remote}」失败：{err}", remote => remote, err => err),
            )));
            return;
        }
        uploaded += 1;
        emit_progress(
            events,
            rel,
            done_bytes,
            total.max(done_bytes),
            uploaded,
            files_total,
            last_speed,
        );
        last_emit = Instant::now();
    }
    let elapsed = started.elapsed().as_secs_f64();
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Finished {
        files: uploaded,
        bytes: done_bytes,
        elapsed_secs: elapsed,
        avg_speed_bps: if elapsed > 0.0 {
            done_bytes as f64 / elapsed
        } else {
            0.0
        },
    }));
}

fn emit_progress(
    events: &EventSender,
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
        file: file.to_string(),
        done_bytes,
        total_bytes,
        files_done,
        files_total,
        speed_bps,
        eta_secs,
    }));
}

/// 兼容旧调用点的上传请求结构。
#[derive(Debug, Clone)]
pub struct SftpUploadRequest {
    pub paths: Vec<PathBuf>,
    pub remote_dir: String,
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
        assert_eq!(total_bytes(&files), 5 + 6 + 4);
        assert_eq!(join_remote("/tmp/out", "root/a.txt"), "/tmp/out/root/a.txt");
        assert_eq!(join_remote(".", "a.txt"), "./a.txt");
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
            },
            RemoteEntry {
                name: "alpha".into(),
                path: "/alpha".into(),
                is_dir: true,
                is_symlink: false,
                size: 0,
                modified: None,
            },
            RemoteEntry {
                name: "Beta".into(),
                path: "/Beta".into(),
                is_dir: true,
                is_symlink: false,
                size: 0,
                modified: None,
            },
            RemoteEntry {
                name: "a.txt".into(),
                path: "/a.txt".into(),
                is_dir: false,
                is_symlink: false,
                size: 1,
                modified: None,
            },
        ];
        sort_entries(&mut entries);
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "Beta", "a.txt", "z.txt"]);
    }
}
