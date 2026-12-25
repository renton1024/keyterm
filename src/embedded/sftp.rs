//! 基于 `russh-sftp` 的 SFTP 文件上传：支持单个/多个文件与整个文件夹递归上传。

use std::path::{Path, PathBuf};

use russh::client::Handle;
use russh_sftp::client::SftpSession;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::embedded::session::{ClientHandler, EventSender, SessionEvent};

/// 一次上传请求：本地文件/文件夹列表 + 远端目标目录。
#[derive(Debug, Clone)]
pub struct SftpUploadRequest {
    pub paths: Vec<PathBuf>,
    pub remote_dir: String,
}

/// 上传进度事件，通过会话事件队列回传给 UI。
#[derive(Debug, Clone)]
pub enum SftpEvent {
    Started {
        files: usize,
        bytes: u64,
    },
    Progress {
        file: String,
        done_bytes: u64,
        total_bytes: u64,
    },
    Finished {
        files: usize,
        bytes: u64,
    },
    Failed(String),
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

/// 在现有已认证的 SSH 会话上打开 SFTP 子系统并执行上传。
pub async fn upload(
    session: &mut Handle<ClientHandler>,
    request: SftpUploadRequest,
    events: EventSender,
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

    let channel = match session.channel_open_session().await {
        Ok(channel) => channel,
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("打开 SFTP 通道失败：{err}", err => err),
            )));
            return;
        }
    };
    if let Err(err) = channel.request_subsystem(true, "sftp").await {
        let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
            tfn!("启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}", err => err),
        )));
        return;
    }
    let sftp = match SftpSession::new(channel.into_stream()).await {
        Ok(sftp) => sftp,
        Err(err) => {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("初始化 SFTP 会话失败：{err}", err => err),
            )));
            return;
        }
    };

    let base = if request.remote_dir.trim().is_empty() {
        ".".to_string()
    } else {
        request.remote_dir.trim().to_string()
    };
    if let Err(err) = sftp.canonicalize(&base).await {
        let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
            tfn!("远端目录「{base}」不存在或不可访问：{err}", base => base, err => err),
        )));
        let _ = sftp.close().await;
        return;
    }

    let mut done_bytes = 0u64;
    let mut uploaded = 0usize;
    for (local, rel) in &files {
        let remote = join_remote(&base, rel);
        if let Some(parent) = remote.rsplit_once('/').map(|(p, _)| p)
            && let Err(err) = ensure_dir(&sftp, parent).await
        {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("创建远端目录「{parent}」失败：{err}", parent => parent, err => err),
            )));
            let _ = sftp.close().await;
            return;
        }
        let mut source = match tokio::fs::File::open(local).await {
            Ok(file) => file,
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("读取本地文件「{}」失败：{err}", err => err ; local.display()),
                )));
                let _ = sftp.close().await;
                return;
            }
        };
        let mut dest = match sftp.create(&remote).await {
            Ok(file) => file,
            Err(err) => {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("创建远端文件「{remote}」失败：{err}", remote => remote, err => err),
                )));
                let _ = sftp.close().await;
                return;
            }
        };
        let mut buf = vec![0u8; 32 * 1024];
        loop {
            let n = match source.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(err) => {
                    let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                        tfn!("读取「{}」失败：{err}", err => err ; local.display()),
                    )));
                    let _ = sftp.close().await;
                    return;
                }
            };
            if let Err(err) = dest.write_all(&buf[..n]).await {
                let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                    tfn!("写入「{remote}」失败：{err}", remote => remote, err => err),
                )));
                let _ = sftp.close().await;
                return;
            }
            done_bytes += n as u64;
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Progress {
                file: rel.clone(),
                done_bytes,
                total_bytes: total.max(done_bytes),
            }));
        }
        if let Err(err) = dest.close().await {
            let _ = events.send(SessionEvent::Sftp(SftpEvent::Failed(
                tfn!("关闭远端文件「{remote}」失败：{err}", remote => remote, err => err),
            )));
            let _ = sftp.close().await;
            return;
        }
        uploaded += 1;
    }
    let _ = sftp.close().await;
    let _ = events.send(SessionEvent::Sftp(SftpEvent::Finished {
        files: uploaded,
        bytes: done_bytes,
    }));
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
}
