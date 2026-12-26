//! ProxyJump（`-J`）多跳隧道：在每一跳上打开 `direct-tcpip` 通道，
//! 将通道包装成异步流交给下一跳的 `connect_stream`。

use std::sync::Arc;

use russh::client::{self, Config as ClientConfig, Handle};
use tokio::net::TcpStream;

use crate::model::Host;

use super::options::{JumpSpec, SshOptions};
use super::session::{ClientHandler, Credentials, EventSender, SessionEvent};
use super::session_auth;
use super::tunnel::{ChannelStream, SshStream};

fn jump_host(spec: &JumpSpec, options: &SshOptions) -> Host {
    let user = if spec.user.is_empty() {
        options.user.clone()
    } else {
        spec.user.clone()
    };
    Host {
        id: String::new(),
        name: format!("{user}@{}:{}", spec.host, spec.port),
        host: spec.host.clone(),
        port: spec.port,
        user,
        identity: options.identity.clone(),
        ..Default::default()
    }
}

fn hop_label(host: &Host) -> String {
    tf!("{}@{}:{}", host.user, host.host, host.port)
}

/// 建立到最终目标主机的传输流；若配置了跳板机，则串接多跳隧道。
pub async fn open_target_stream(
    options: &SshOptions,
    config: Arc<ClientConfig>,
    events: &EventSender,
    credentials: &Credentials,
    make_handler: impl Fn(Host, Option<String>) -> ClientHandler,
) -> Result<(Vec<Handle<ClientHandler>>, SshStream), String> {
    let Some(first) = options.jumps.first() else {
        let socket = TcpStream::connect((options.host.as_str(), options.port))
            .await
            .map_err(|e| {
                tfn!(
                    "连接 {host}:{port} 失败：{e}",
                    host => options.host,
                    port => options.port,
                    e => e
                )
            })?;
        let _ = socket.set_nodelay(true);
        return Ok((Vec::new(), SshStream::Tcp(socket)));
    };

    let first_host = jump_host(first, options);
    let first_label = hop_label(&first_host);
    let mut hops = vec![
        connect_tcp_hop(
            &first_host,
            &first_label,
            config.clone(),
            events,
            credentials,
            &make_handler,
        )
        .await?,
    ];

    for spec in options.jumps.iter().skip(1) {
        let host = jump_host(spec, options);
        let label = hop_label(&host);
        let previous = hops.last().expect("at least one hop");
        hops.push(
            connect_tunnel_hop(
                previous,
                &host,
                &label,
                config.clone(),
                events,
                credentials,
                &make_handler,
            )
            .await?,
        );
    }

    let last = options.jumps.last().expect("jumps not empty");
    let origin = jump_host(last, options);
    let previous = hops.last().expect("at least one hop");
    let channel = previous
        .channel_open_direct_tcpip(
            options.host.as_str(),
            u32::from(options.port),
            "127.0.0.1",
            0,
        )
        .await
        .map_err(|e| {
            tfn!(
                "跳板机 {} 无法连接到 {host}:{port}：{e}",
                label => hop_label(&origin),
                host => options.host,
                port => options.port,
                e => e
            )
        })?;
    let _ = events.send(SessionEvent::Output(
        tfn!(
            "\x1b[90m[经跳板机 {jump} 连接到 {target}]\x1b[0m\r\n",
            jump => hop_label(&origin),
            target => format!("{}:{}", options.host, options.port)
        )
        .into_bytes(),
    ));
    Ok((hops, SshStream::Channel(ChannelStream::new(channel))))
}

async fn connect_tcp_hop(
    host: &Host,
    label: &str,
    config: Arc<ClientConfig>,
    events: &EventSender,
    credentials: &Credentials,
    make_handler: &impl Fn(Host, Option<String>) -> ClientHandler,
) -> Result<Handle<ClientHandler>, String> {
    let stream: SshStream = {
        let socket = TcpStream::connect((host.host.as_str(), host.port))
            .await
            .map_err(|e| tfn!("连接跳板机 {label} 失败：{e}", label => label, e => e))?;
        let _ = socket.set_nodelay(true);
        SshStream::Tcp(socket)
    };
    authenticate_hop(
        host,
        label,
        stream,
        config,
        events,
        credentials,
        make_handler,
    )
    .await
}

async fn connect_tunnel_hop(
    previous: &Handle<ClientHandler>,
    host: &Host,
    label: &str,
    config: Arc<ClientConfig>,
    events: &EventSender,
    credentials: &Credentials,
    make_handler: &impl Fn(Host, Option<String>) -> ClientHandler,
) -> Result<Handle<ClientHandler>, String> {
    let channel = previous
        .channel_open_direct_tcpip(host.host.as_str(), u32::from(host.port), "127.0.0.1", 0)
        .await
        .map_err(|e| tfn!("跳板机隧道无法连接 {label}：{e}", label => label, e => e))?;
    let stream: SshStream = SshStream::Channel(ChannelStream::new(channel));
    authenticate_hop(
        host,
        label,
        stream,
        config,
        events,
        credentials,
        make_handler,
    )
    .await
}

async fn authenticate_hop(
    host: &Host,
    label: &str,
    stream: SshStream,
    config: Arc<ClientConfig>,
    events: &EventSender,
    credentials: &Credentials,
    make_handler: &impl Fn(Host, Option<String>) -> ClientHandler,
) -> Result<Handle<ClientHandler>, String> {
    let _ = events.send(SessionEvent::Output(
        tf!("\x1b[90m[正在连接跳板机 {}]\x1b[0m\r\n", label).into_bytes(),
    ));
    let mut handle = client::connect_stream(
        config,
        stream,
        make_handler(host.clone(), Some(label.to_string())),
    )
    .await
    .map_err(|e| tfn!("跳板机 {label} 握手失败：{e}", label => label, e => e))?;
    session_auth::authenticate(
        &mut handle,
        &host.user,
        label,
        &host.identity,
        events,
        credentials.clone(),
    )
    .await?;
    Ok(handle)
}
