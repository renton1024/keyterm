//! 进程内 russh 服务器端到端测试：主机密钥信任、密码认证、PTY shell 与 exec 通道。

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Handler, Msg, Server as _, Session as ServerSession};
use russh::{Channel, ChannelId, Pty};
use tokio::net::TcpListener;

use super::{
    AuthPrompt, Control, Credentials, HistoryStore, SessionEvent, SessionOptions, SessionStatus,
    spawn,
};
use crate::model::{Host, new_id};

#[derive(Clone)]
struct TestServer;

impl russh::server::Server for TestServer {
    type Handler = Self;

    fn new_client(&mut self, _addr: Option<SocketAddr>) -> Self {
        Self
    }

    fn handle_session_error(&mut self, _error: <Self::Handler as Handler>::Error) {}
}

impl Handler for TestServer {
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

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _term: &str,
        _col_width: u32,
        _row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(Pty, u32)],
        session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        let _ = session.channel_success(channel);
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        let _ = session.channel_success(channel);
        session.data(channel, b"E2E-SHELL-READY\r\n".to_vec())?;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        _data: &[u8],
        session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        let _ = session.channel_success(channel);
        session.data(
            channel,
            b"remote-history-1\r\nremote-history-2\r\n".to_vec(),
        )?;
        session.eof(channel)?;
        Ok(())
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        let mut reply = b"ECHO:".to_vec();
        reply.extend_from_slice(data);
        session.data(channel, reply)?;
        Ok(())
    }
}

fn start_test_server() -> (u16, tokio::sync::oneshot::Sender<()>) {
    let (port_tx, port_rx) = mpsc::channel();
    let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel();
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
            let config = std::sync::Arc::new(config);
            let mut handler = TestServer;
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

fn drain_events(
    events: &mpsc::Receiver<SessionEvent>,
    until: Duration,
) -> (bool, Vec<u8>, Vec<String>, Option<String>) {
    let deadline = Instant::now() + until;
    let mut connected = false;
    let mut output = Vec::new();
    let mut history = Vec::new();
    let mut disconnected = None;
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
            SessionEvent::Status(SessionStatus::Connected) => connected = true,
            SessionEvent::Status(SessionStatus::Disconnected(reason)) => {
                disconnected = Some(reason);
                break;
            }
            SessionEvent::Output(bytes) => output.extend_from_slice(&bytes),
            SessionEvent::History(lines) => history = lines,
            _ => {}
        }
        if connected && !output.is_empty() && !history.is_empty() {
            break;
        }
    }
    (connected, output, history, disconnected)
}

#[test]
fn e2e_password_auth_shell_and_exec() {
    let home: PathBuf = std::env::temp_dir().join(format!("keyterm-e2e-{}", new_id()));
    std::fs::create_dir_all(&home).expect("temp home");
    let original_home = std::env::var_os("HOME");
    let original_userprofile = std::env::var_os("USERPROFILE");
    // 仅本测试临时改写 HOME / USERPROFILE，避免触碰用户真实 known_hosts。
    unsafe {
        std::env::set_var("HOME", &home);
        std::env::set_var("USERPROFILE", &home);
    }

    let (port, stop_server) = start_test_server();
    let host = Host {
        id: "e2e".into(),
        name: "local-test".into(),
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
        fetch_remote_history: true,
        credentials: Credentials {
            password: Some("s3cret".into()),
            passphrase: None,
        },
    };
    let (session, runtime) = spawn(host, options);
    let (connected, output, history, disconnected) =
        drain_events(&session.events, Duration::from_secs(10));
    assert_eq!(disconnected, None, "unexpected disconnect");
    assert!(connected, "session did not reach Connected");
    let text = String::from_utf8_lossy(&output);
    assert!(
        text.contains("E2E-SHELL-READY"),
        "missing shell greeting: {text}"
    );
    // 远端历史按最近优先倒序返回
    assert_eq!(history, vec!["remote-history-2", "remote-history-1"]);

    session
        .control
        .send(Control::Stdin(b"hello\r\n".to_vec()))
        .expect("send stdin");
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut echoed = String::new();
    while Instant::now() < deadline {
        if let Ok(SessionEvent::Output(bytes)) =
            session.events.recv_timeout(deadline - Instant::now())
        {
            echoed.push_str(&String::from_utf8_lossy(&bytes));
            if echoed.contains("ECHO:hello") {
                break;
            }
        }
    }
    assert!(echoed.contains("ECHO:hello"), "missing echo: {echoed}");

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
    let _ = std::fs::remove_dir_all(home);
}
