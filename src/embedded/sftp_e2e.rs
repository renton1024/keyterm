//! 使用系统 OpenSSH `sftp-server` 做进程内端到端测试：
//! 目录列表、新建目录、上传、下载、断点续传、重命名、删除与取消传输。

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Handler, Msg, Server as _, Session as ServerSession};
use russh::{Channel, ChannelId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::process::{ChildStdin, Command};
use tokio::sync::oneshot;

use super::history::HistoryStore;
use super::session::{
    AuthPrompt, Control, Credentials, SessionEvent, SessionOptions, SessionStatus, spawn,
};
use super::sftp::{RemoteEntry, SftpEvent, SftpRequest};
use crate::model::{Host, new_id};

struct TestSftpServer {
    root: PathBuf,
}

impl russh::server::Server for TestSftpServer {
    type Handler = TestSftpHandler;

    fn new_client(&mut self, _addr: Option<SocketAddr>) -> Self::Handler {
        TestSftpHandler {
            root: self.root.clone(),
            child: None,
            stdin: None,
        }
    }

    fn handle_session_error(&mut self, _error: <Self::Handler as Handler>::Error) {}
}

struct TestSftpHandler {
    root: PathBuf,
    child: Option<tokio::process::Child>,
    stdin: Option<ChildStdin>,
}

impl Handler for TestSftpHandler {
    type Error = russh::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        if user == "tester" && password == "s3cret" {
            Ok(Auth::Accept)
        } else {
            Ok(Auth::reject())
        }
    }

    async fn channel_open_session(
        &mut self,
        _channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel: ChannelId,
        name: &str,
        session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        if name != "sftp" {
            return Ok(());
        }
        let _ = session.channel_success(channel);
        let mut child = Command::new("/usr/libexec/sftp-server")
            .args(["-d", self.root.to_str().expect("utf8 root"), "-e"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| russh::Error::Disconnect)?;
        let stdin = child.stdin.take().expect("sftp stdin");
        let mut stdout = child.stdout.take().expect("sftp stdout");
        self.child = Some(child);
        self.stdin = Some(stdin);
        let handle = session.handle();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 32 * 1024];
            loop {
                match stdout.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if handle.data(channel, buf[..n].to_vec()).await.is_err() {
                            break;
                        }
                    }
                }
            }
            let _ = handle.eof(channel).await;
        });
        Ok(())
    }

    async fn data(
        &mut self,
        _channel: ChannelId,
        data: &[u8],
        _session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        if let Some(stdin) = &mut self.stdin {
            let _ = stdin.write_all(data).await;
        }
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        _channel: ChannelId,
        _session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        self.stdin = None;
        Ok(())
    }
}

fn start_server(root: PathBuf) -> (u16, oneshot::Sender<()>) {
    let (port_tx, port_rx) = mpsc::channel();
    let (stop_tx, mut stop_rx) = oneshot::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test server runtime");
        rt.block_on(async move {
            let mut config = russh::server::Config::default();
            config.auth_rejection_time_initial = Some(Duration::ZERO);
            config.keys =
                vec![PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).expect("host key")];
            let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
            let port = listener.local_addr().expect("local addr").port();
            let _ = port_tx.send(port);
            let config = Arc::new(config);
            let mut handler = TestSftpServer { root };
            let server = handler.run_on_socket(config, &listener);
            let handle = server.handle();
            tokio::spawn(async move {
                let _ = (&mut stop_rx).await;
                handle.shutdown("test finished".into());
            });
            let _ = server.await;
        });
    });
    (
        port_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("server port"),
        stop_tx,
    )
}

fn wait_sftp_event(
    events: &mpsc::Receiver<SessionEvent>,
    until: Duration,
    mut predicate: impl FnMut(&SftpEvent) -> bool,
) -> SftpEvent {
    let deadline = Instant::now() + until;
    while Instant::now() < deadline {
        let Ok(event) = events.recv_timeout(deadline - Instant::now()) else {
            break;
        };
        match event {
            SessionEvent::Prompt(prompt) => match prompt.prompt {
                AuthPrompt::HostKey { .. } => prompt.answer(vec!["trust".into()]),
                AuthPrompt::Password { .. } => prompt.answer(vec!["s3cret".into()]),
                AuthPrompt::KeyboardInteractive { .. } => prompt.answer(vec!["s3cret".into()]),
            },
            SessionEvent::Sftp(sftp_event) if predicate(&sftp_event) => return sftp_event,
            _ => {}
        }
    }
    panic!("timed out waiting for SFTP event");
}

fn wait_connected(events: &mpsc::Receiver<SessionEvent>, until: Duration) {
    let deadline = Instant::now() + until;
    while Instant::now() < deadline {
        let Ok(event) = events.recv_timeout(deadline - Instant::now()) else {
            break;
        };
        match event {
            SessionEvent::Prompt(prompt) => match prompt.prompt {
                AuthPrompt::HostKey { .. } => prompt.answer(vec!["trust".into()]),
                AuthPrompt::Password { .. } => prompt.answer(vec!["s3cret".into()]),
                AuthPrompt::KeyboardInteractive { .. } => prompt.answer(vec!["s3cret".into()]),
            },
            SessionEvent::Status(SessionStatus::Connected) => return,
            SessionEvent::Status(SessionStatus::Disconnected(reason)) => {
                panic!("unexpected disconnect: {reason}");
            }
            _ => {}
        }
    }
    panic!("timed out waiting for Connected");
}

#[test]
fn e2e_sftp_file_manager_operations() {
    let _home_guard = crate::embedded::ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = std::env::temp_dir().join(format!("keyterm-sftp-e2e-{}", new_id()));
    let home = base.join("home");
    let remote_root = base.join("remote");
    let local = base.join("local");
    for dir in [&home, &remote_root, &local] {
        std::fs::create_dir_all(dir).expect("temp dir");
    }
    let original_home = std::env::var_os("HOME");
    let original_userprofile = std::env::var_os("USERPROFILE");
    unsafe {
        std::env::set_var("HOME", &home);
        std::env::set_var("USERPROFILE", &home);
    }

    let (port, stop_server) = start_server(remote_root.clone());
    let host = Host {
        id: "sftp-e2e".into(),
        name: "sftp-test".into(),
        host: "127.0.0.1".into(),
        port,
        user: "tester".into(),
        ..Default::default()
    };
    let options = SessionOptions {
        connect_timeout: 5,
        rows: 24,
        cols: 80,
        history: HistoryStore::default(),
        fetch_remote_history: false,
        credentials: Credentials {
            password: Some("s3cret".into()),
            passphrase: None,
        },
        auto_reconnect: false,
    };
    let (session, runtime) = spawn(host, options);
    wait_connected(&session.events, Duration::from_secs(8));

    // 1. 列目录
    session
        .sftp_tx
        .send(SftpRequest::List { path: ".".into() })
        .expect("send list");
    let SftpEvent::Listed {
        path,
        entries,
        error,
    } = wait_sftp_event(&session.events, Duration::from_secs(8), |e| {
        matches!(e, SftpEvent::Listed { .. })
    })
    else {
        unreachable!()
    };
    assert_eq!(error, None);
    assert!(entries.is_empty(), "expected empty root: {entries:?}");
    let cwd = path;

    // 2. 新建目录 + 权限查看
    session
        .sftp_tx
        .send(SftpRequest::Mkdir {
            parent: cwd.clone(),
            name: "docs".into(),
        })
        .expect("send mkdir");
    let SftpEvent::ActionDone(_) = wait_sftp_event(&session.events, Duration::from_secs(8), |e| {
        matches!(e, SftpEvent::ActionDone(_) | SftpEvent::Failed(_))
    }) else {
        panic!("mkdir failed");
    };
    assert!(remote_root.join("docs").is_dir());

    session
        .sftp_tx
        .send(SftpRequest::List { path: cwd.clone() })
        .expect("send list");
    let SftpEvent::Listed { entries, .. } =
        wait_sftp_event(&session.events, Duration::from_secs(8), |e| {
            matches!(e, SftpEvent::Listed { .. })
        })
    else {
        unreachable!()
    };
    let docs = entries.iter().find(|e| e.name == "docs").expect("docs dir");
    assert!(docs.is_dir);
    assert!(
        docs.permissions.unwrap_or(0) & 0o700 != 0,
        "missing permissions"
    );

    // 3. 上传文件
    let upload_src = local.join("source.bin");
    let payload: Vec<u8> = (0..(512 * 1024)).map(|i| (i % 251) as u8).collect();
    std::fs::write(&upload_src, &payload).expect("write source");
    let cancel = Arc::new(AtomicBool::new(false));
    session
        .sftp_tx
        .send(SftpRequest::Upload {
            paths: vec![upload_src.clone()],
            remote_dir: cwd.clone(),
            cancel: Arc::clone(&cancel),
        })
        .expect("send upload");
    let SftpEvent::Finished {
        kind, files, bytes, ..
    } = wait_sftp_event(&session.events, Duration::from_secs(10), |e| {
        matches!(
            e,
            SftpEvent::Finished { .. } | SftpEvent::Failed(_) | SftpEvent::Cancelled { .. }
        )
    })
    else {
        panic!("upload failed");
    };
    assert_eq!(kind, super::sftp::TransferKind::Upload);
    assert_eq!(files, 1);
    assert_eq!(bytes, payload.len() as u64);
    assert_eq!(
        std::fs::read(remote_root.join("source.bin")).expect("remote file"),
        payload
    );

    // 4. 下载文件
    let dl_dir = local.join("download");
    std::fs::create_dir_all(&dl_dir).expect("dl dir");
    let remote_entry = RemoteEntry {
        name: "source.bin".into(),
        path: Path::new(&cwd).join("source.bin").display().to_string(),
        is_dir: false,
        is_symlink: false,
        size: payload.len() as u64,
        modified: None,
        permissions: Some(0o644),
    };
    session
        .sftp_tx
        .send(SftpRequest::Download {
            entries: vec![remote_entry.clone()],
            local_dir: dl_dir.clone(),
            cancel: Arc::clone(&cancel),
        })
        .expect("send download");
    let SftpEvent::Finished { kind, .. } =
        wait_sftp_event(&session.events, Duration::from_secs(10), |e| {
            matches!(
                e,
                SftpEvent::Finished { .. } | SftpEvent::Failed(_) | SftpEvent::Cancelled { .. }
            )
        })
    else {
        panic!("download failed");
    };
    assert_eq!(kind, super::sftp::TransferKind::Download);
    assert_eq!(
        std::fs::read(dl_dir.join("source.bin")).expect("downloaded file"),
        payload
    );

    // 5. 断点续传：本地已有前半段，只补剩余字节
    let partial = &payload[..payload.len() / 2];
    std::fs::write(dl_dir.join("source.bin"), partial).expect("partial file");
    session
        .sftp_tx
        .send(SftpRequest::Download {
            entries: vec![remote_entry],
            local_dir: dl_dir.clone(),
            cancel: Arc::clone(&cancel),
        })
        .expect("send resume download");
    let SftpEvent::Finished { bytes, .. } =
        wait_sftp_event(&session.events, Duration::from_secs(10), |e| {
            matches!(
                e,
                SftpEvent::Finished { .. } | SftpEvent::Failed(_) | SftpEvent::Cancelled { .. }
            )
        })
    else {
        panic!("resume download failed");
    };
    assert_eq!(bytes, (payload.len() - partial.len()) as u64);
    assert_eq!(
        std::fs::read(dl_dir.join("source.bin")).expect("resumed file"),
        payload
    );

    // 6. 重命名 + 删除目录（含递归）
    session
        .sftp_tx
        .send(SftpRequest::Rename {
            from: Path::new(&cwd).join("source.bin").display().to_string(),
            to: Path::new(&cwd).join("renamed.bin").display().to_string(),
        })
        .expect("send rename");
    let SftpEvent::ActionDone(_) = wait_sftp_event(&session.events, Duration::from_secs(8), |e| {
        matches!(e, SftpEvent::ActionDone(_) | SftpEvent::Failed(_))
    }) else {
        panic!("rename failed");
    };
    assert!(remote_root.join("renamed.bin").is_file());

    std::fs::write(remote_root.join("docs/nested.txt"), b"nested").expect("nested file");
    session
        .sftp_tx
        .send(SftpRequest::Delete {
            entries: vec![RemoteEntry {
                name: "docs".into(),
                path: Path::new(&cwd).join("docs").display().to_string(),
                is_dir: true,
                is_symlink: false,
                size: 0,
                modified: None,
                permissions: Some(0o755),
            }],
        })
        .expect("send delete");
    let SftpEvent::ActionDone(_) = wait_sftp_event(&session.events, Duration::from_secs(8), |e| {
        matches!(e, SftpEvent::ActionDone(_) | SftpEvent::Failed(_))
    }) else {
        panic!("delete failed");
    };
    assert!(!remote_root.join("docs").exists());

    // 7. 取消传输：收到首个进度后取消，随后续传补齐
    let large: Vec<u8> = (0..(24 * 1024 * 1024)).map(|i| (i % 97) as u8).collect();
    std::fs::write(&upload_src, &large).expect("write large source");
    let cancel_large = Arc::new(AtomicBool::new(false));
    let cancel_flag = Arc::clone(&cancel_large);
    session
        .sftp_tx
        .send(SftpRequest::Upload {
            paths: vec![upload_src.clone()],
            remote_dir: cwd.clone(),
            cancel: Arc::clone(&cancel_large),
        })
        .expect("send large upload");
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut cancelled = false;
    while Instant::now() < deadline {
        match session.events.recv_timeout(deadline - Instant::now()) {
            Ok(SessionEvent::Sftp(SftpEvent::Progress { done_bytes, .. })) if done_bytes > 0 => {
                cancel_flag.store(true, Ordering::Relaxed);
            }
            Ok(SessionEvent::Sftp(SftpEvent::Cancelled { .. })) => {
                cancelled = true;
                break;
            }
            Ok(SessionEvent::Sftp(SftpEvent::Failed(err))) => panic!("cancel upload failed: {err}"),
            Ok(SessionEvent::Sftp(SftpEvent::Finished { .. })) => {
                panic!("upload finished before it could be cancelled")
            }
            _ => {}
        }
    }
    assert!(cancelled, "upload was not cancelled");
    let partial_len = std::fs::metadata(remote_root.join("source.bin"))
        .map(|m| m.len())
        .unwrap_or(0);
    assert!(
        partial_len > 0 && partial_len < large.len() as u64,
        "unexpected partial size: {partial_len}"
    );

    cancel_large.store(false, Ordering::Relaxed);
    session
        .sftp_tx
        .send(SftpRequest::Upload {
            paths: vec![upload_src],
            remote_dir: cwd,
            cancel: cancel_large,
        })
        .expect("send resume upload");
    wait_sftp_event(&session.events, Duration::from_secs(10), |e| {
        matches!(e, SftpEvent::Finished { .. })
    });
    assert_eq!(
        std::fs::read(remote_root.join("source.bin")).expect("resumed upload"),
        large
    );

    let _ = session.control.send(Control::Disconnect);
    drop(runtime);
    let _ = stop_server.send(());
    match original_home {
        Some(value) => unsafe { std::env::set_var("HOME", value) },
        None => unsafe { std::env::remove_var("HOME") },
    }
    match original_userprofile {
        Some(value) => unsafe { std::env::set_var("USERPROFILE", value) },
        None => unsafe { std::env::remove_var("USERPROFILE") },
    }
    let _ = std::fs::remove_dir_all(base);
}
