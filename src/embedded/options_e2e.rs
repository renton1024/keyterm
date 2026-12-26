//! 进程内 russh 服务器端到端测试：ProxyJump 多跳隧道、-L / -D / -R 端口转发。

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Handler, Msg, Server as _, Session as ServerSession};
use russh::{Channel, ChannelId, Pty};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc as tokio_mpsc;

use super::history::HistoryStore;
use super::session::{
    AuthPrompt, Control, Credentials, SessionEvent, SessionOptions, SessionStatus, spawn,
};
use crate::model::{Host, new_id};

#[derive(Debug)]
#[allow(dead_code)]
enum ServerEvent {
    DirectOpened(String),
    ForwardRegistered(String, u32),
    ForwardCancelled(String, u32),
    ChannelData(Vec<u8>),
}

#[derive(Clone)]
struct ForwardServer {
    label: &'static str,
    bridge_port: Arc<Mutex<Option<u16>>>,
    events: Arc<tokio_mpsc::UnboundedSender<ServerEvent>>,
    tags: Arc<Mutex<HashMap<ChannelId, String>>>,
    bridged: Arc<Mutex<HashSet<ChannelId>>>,
    handles: Arc<Mutex<Option<russh::server::Handle>>>,
}

impl russh::server::Server for ForwardServer {
    type Handler = Self;

    fn new_client(&mut self, _addr: Option<SocketAddr>) -> Self {
        self.clone()
    }

    fn handle_session_error(&mut self, _error: <Self::Handler as Handler>::Error) {}
}

impl Handler for ForwardServer {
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
        session.data(
            channel,
            format!("E2E-SHELL-READY:{}\r\n", self.label).into_bytes(),
        )?;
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

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host_to_connect: &str,
        port_to_connect: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: ChannelOpenHandle,
        _session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        let bridge = self
            .bridge_port
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|p| u32::from(p) == port_to_connect);
        if bridge {
            // 跳板隧道：真实桥接到本 SSH 服务器，供下一跳握手。
            let Ok(upstream) =
                tokio::net::TcpStream::connect((host_to_connect, port_to_connect as u16)).await
            else {
                return Ok(());
            };
            self.bridged
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(channel.id());
            tokio::spawn(async move {
                super::tunnel::bridge(upstream, super::tunnel::ChannelStream::new(channel)).await;
            });
            return Ok(());
        }
        let id = channel.id();
        let tag = format!("DIRECT:{}:{}\r\n", host_to_connect, port_to_connect);
        self.tags
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tag.clone());
        let _ = self.events.send(ServerEvent::DirectOpened(tag));
        Ok(())
    }

    async fn channel_open_confirmation(
        &mut self,
        id: ChannelId,
        _max_packet_size: u32,
        _window_size: u32,
        session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        let tag = self
            .tags
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned();
        if tag.is_some() {
            session.data(id, b"REMOTE-PING\r\n".to_vec())?;
        }
        Ok(())
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut ServerSession,
    ) -> Result<(), Self::Error> {
        let tagged = self
            .tags
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(&channel);
        if tagged {
            let _ = self.events.send(ServerEvent::ChannelData(data.to_vec()));
        }
        if self
            .bridged
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&channel)
        {
            return Ok(());
        }
        let tag = self
            .tags
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&channel)
            .cloned();
        let mut reply = tag.map(|t| t.into_bytes()).unwrap_or_default();
        reply.extend_from_slice(b"ECHO:");
        reply.extend_from_slice(data);
        session.data(channel, reply)?;
        Ok(())
    }

    async fn tcpip_forward(
        &mut self,
        address: &str,
        port: &mut u32,
        session: &mut ServerSession,
    ) -> Result<bool, Self::Error> {
        if *port == 0 {
            *port = 19000;
        }
        *self.handles.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.handle());
        let _ = self
            .events
            .send(ServerEvent::ForwardRegistered(address.to_string(), *port));
        Ok(true)
    }

    async fn cancel_tcpip_forward(
        &mut self,
        address: &str,
        port: u32,
        _session: &mut ServerSession,
    ) -> Result<bool, Self::Error> {
        let _ = self
            .events
            .send(ServerEvent::ForwardCancelled(address.to_string(), port));
        Ok(true)
    }
}

struct RunningServer {
    port: u16,
    events: tokio_mpsc::UnboundedReceiver<ServerEvent>,
    handles: Arc<Mutex<Option<russh::server::Handle>>>,
    bridge_port: Arc<Mutex<Option<u16>>>,
    stop: tokio::sync::oneshot::Sender<()>,
}

fn start_server(label: &'static str) -> RunningServer {
    let (port_tx, port_rx) = mpsc::channel();
    let (event_tx, event_rx) = tokio_mpsc::unbounded_channel();
    let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel();
    let handles: Arc<Mutex<Option<russh::server::Handle>>> = Arc::new(Mutex::new(None));
    let handler_handles = Arc::clone(&handles);
    let bridge_port: Arc<Mutex<Option<u16>>> = Arc::new(Mutex::new(None));
    let handler_bridge_port = Arc::clone(&bridge_port);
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
            let mut handler = ForwardServer {
                label,
                bridge_port: handler_bridge_port,
                events: Arc::new(event_tx),
                tags: Arc::new(Mutex::new(HashMap::new())),
                bridged: Arc::new(Mutex::new(HashSet::new())),
                handles: handler_handles,
            };
            let server = handler.run_on_socket(config, &listener);
            let handle = server.handle();
            tokio::spawn(async move {
                let _ = (&mut stop_rx).await;
                handle.shutdown("test finished".into());
            });
            let _ = server.await;
        });
    });
    RunningServer {
        port: port_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("server port"),
        events: event_rx,
        handles,
        bridge_port,
        stop: stop_tx,
    }
}

fn next_event(
    receiver: &mut tokio_mpsc::UnboundedReceiver<ServerEvent>,
    timeout: Duration,
) -> ServerEvent {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("event runtime");
    rt.block_on(async move {
        tokio::time::timeout(timeout, receiver.recv())
            .await
            .expect("server event timeout")
            .expect("server event channel closed")
    })
}

fn wait_event<P>(
    receiver: &mut tokio_mpsc::UnboundedReceiver<ServerEvent>,
    timeout: Duration,
    mut predicate: P,
) -> ServerEvent
where
    P: FnMut(&ServerEvent) -> bool,
{
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "server event predicate timeout");
        let event = next_event(receiver, remaining);
        if predicate(&event) {
            return event;
        }
    }
}

fn drain_until_ready(
    events: &mpsc::Receiver<SessionEvent>,
    timeout: Duration,
) -> (bool, String, Option<String>) {
    let deadline = Instant::now() + timeout;
    let mut connected = false;
    let mut output = String::new();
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
            SessionEvent::Output(bytes) => output.push_str(&String::from_utf8_lossy(&bytes)),
            _ => {}
        }
        if connected && output.contains("E2E-SHELL-READY") && output.contains("Remote forward") {
            break;
        }
    }
    (connected, output, disconnected)
}

fn tcp_roundtrip(addr: SocketAddr, payload: &[u8], expect: &str) -> String {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("client runtime");
    rt.block_on(async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
        stream.write_all(payload).await.expect("write");
        let mut buf = vec![0u8; 4096];
        let mut received = String::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && !received.contains(expect) {
            let n = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut buf))
                .await
                .expect("read timeout")
                .expect("read error");
            if n == 0 {
                break;
            }
            received.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        received
    })
}

fn socks5_roundtrip(
    addr: SocketAddr,
    host: &str,
    port: u16,
    payload: &[u8],
    expect: &str,
) -> String {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("client runtime");
    rt.block_on(async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
        stream
            .write_all(&[0x05, 0x01, 0x00])
            .await
            .expect("greeting");
        let mut reply = [0u8; 2];
        stream.read_exact(&mut reply).await.expect("greeting reply");
        assert_eq!(reply, [0x05, 0x00]);
        let mut req = vec![0x05, 0x01, 0x00, 0x03, host.len() as u8];
        req.extend_from_slice(host.as_bytes());
        req.extend_from_slice(&port.to_be_bytes());
        stream.write_all(&req).await.expect("connect req");
        let mut connect_reply = [0u8; 10];
        stream
            .read_exact(&mut connect_reply)
            .await
            .expect("connect reply");
        assert_eq!(connect_reply[1], 0x00);
        stream.write_all(payload).await.expect("payload");
        let mut buf = vec![0u8; 4096];
        let mut received = String::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && !received.contains(expect) {
            let n = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut buf))
                .await
                .expect("read timeout")
                .expect("read error");
            if n == 0 {
                break;
            }
            received.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        received
    })
}

fn free_port() -> u16 {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        listener.local_addr().expect("addr").port()
    })
}

#[test]
fn e2e_jump_local_dynamic_and_remote_forwards() {
    let _home_guard = crate::embedded::ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let home: PathBuf = std::env::temp_dir().join(format!("keyterm-options-e2e-{}", new_id()));
    std::fs::create_dir_all(&home).expect("temp home");
    let original_home = std::env::var_os("HOME");
    let original_userprofile = std::env::var_os("USERPROFILE");
    unsafe {
        std::env::set_var("HOME", &home);
        std::env::set_var("USERPROFILE", &home);
    }

    let jump = start_server("jump");
    let mut target = start_server("target");
    *jump.bridge_port.lock().unwrap_or_else(|e| e.into_inner()) = Some(target.port);
    let local_port = free_port();
    let socks_port = free_port();
    let echo_port = free_port();

    let host = Host {
        id: "e2e-options".into(),
        name: "options-test".into(),
        host: "127.0.0.1".into(),
        port: target.port,
        user: "tester".into(),
        jump: format!("tester@127.0.0.1:{}", jump.port),
        extra_args: format!(
            "-L 127.0.0.1:{local_port}:127.0.0.1:{echo_port} -D 127.0.0.1:{socks_port} -R 127.0.0.1:0:127.0.0.1:{echo_port}"
        ),
        ..Default::default()
    };
    let options = SessionOptions {
        connect_timeout: 8,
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
    let (connected, output, disconnected) =
        drain_until_ready(&session.events, Duration::from_secs(12));
    assert_eq!(disconnected, None, "unexpected disconnect: {output}");
    assert!(connected, "session did not connect: {output}");
    assert!(
        output.contains("Connecting to jump host"),
        "missing jump status: {output}"
    );
    assert!(
        output.contains("via jump host"),
        "missing jump tunnel status: {output}"
    );
    assert!(
        output.contains("E2E-SHELL-READY:target"),
        "did not connect to target through jump: {output}"
    );
    assert!(
        output.contains("Local forward"),
        "missing local forward status: {output}"
    );
    assert!(
        output.contains("Dynamic forward"),
        "missing dynamic forward status: {output}"
    );
    assert!(
        output.contains("Remote forward"),
        "missing remote forward status: {output}"
    );

    // -R：服务端应先收到 tcpip-forward 注册
    let ServerEvent::ForwardRegistered(bind, port) =
        wait_event(&mut target.events, Duration::from_secs(5), |e| {
            matches!(e, ServerEvent::ForwardRegistered(_, _))
        })
    else {
        unreachable!()
    };
    assert_eq!(bind, "127.0.0.1");
    assert_eq!(port, 19000);

    // -L：本地端口 → 目标服务器 direct-tcpip
    let local_addr = SocketAddr::from(([127, 0, 0, 1], local_port));
    let reply = tcp_roundtrip(local_addr, b"local-ping\r\n", "ECHO:local-ping");
    assert!(
        reply.contains(&format!("DIRECT:127.0.0.1:{echo_port}\r\n")),
        "local forward did not reach target: {reply}"
    );
    assert!(
        reply.contains("ECHO:local-ping"),
        "local forward echo: {reply}"
    );
    let _ = wait_event(&mut target.events, Duration::from_secs(3), |e| {
        matches!(e, ServerEvent::DirectOpened(_))
    });

    // -D：SOCKS5 CONNECT → 目标服务器 direct-tcpip
    let socks_addr = SocketAddr::from(([127, 0, 0, 1], socks_port));
    let reply = socks5_roundtrip(
        socks_addr,
        "internal.example",
        8443,
        b"socks-ping\r\n",
        "ECHO:socks-ping",
    );
    assert!(
        reply.contains("DIRECT:internal.example:8443\r\n"),
        "dynamic forward did not reach target: {reply}"
    );
    assert!(
        reply.contains("ECHO:socks-ping"),
        "dynamic forward echo: {reply}"
    );

    // -R：目标服务器通过 forwarded-tcpip 反向连回本地 echo 服务

    // 由目标服务器向内置客户端发起 forwarded-tcpip，验证 -R 反向转发链路。
    let handle = target
        .handles
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .expect("stored server handle");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async move {
        let echo = TcpListener::bind(("127.0.0.1", echo_port))
            .await
            .expect("bind echo");
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = echo.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    while let Ok(n) = socket.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        if socket.write_all(&buf[..n]).await.is_err() {
                            break;
                        }
                    }
                });
            }
        });
        let mut ch = handle
            .channel_open_forwarded_tcpip("127.0.0.1", port, "127.0.0.1", 43210)
            .await
            .expect("open forwarded-tcpip");
        ch.data_bytes(b"remote-ping\r\n".to_vec())
            .await
            .expect("send remote ping");
        let mut received = String::new();
        while let Some(msg) = ch.wait().await {
            if let russh::ChannelMsg::Data { data } = msg {
                received.push_str(&String::from_utf8_lossy(&data));
                if received.contains("ECHO:remote-ping") {
                    break;
                }
            }
        }
        assert!(
            received.contains("ECHO:remote-ping"),
            "remote forward echo: {received}"
        );
    });
    assert!(
        matches!(
            next_event(&mut target.events, Duration::from_secs(3)),
            ServerEvent::ChannelData(_)
        ),
        "remote forward did not deliver data"
    );

    let _ = session.control.send(Control::Disconnect);
    drop(runtime);
    let _ = jump.stop.send(());
    let _ = target.stop.send(());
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
