//! 内置 SSH 端口转发：本地（`-L`）、动态 SOCKS5（`-D`）与远程（`-R`）。

use std::sync::{Arc, Mutex};

use russh::client::Handle;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use super::options::{DynamicForwardSpec, ForwardSpec, SshOptions};
use super::session::{ClientHandler, EventSender, SessionEvent};
use super::tunnel::{ChannelStream, bridge};

/// 远程转发映射表，由 `ClientHandler` 在收到 `forwarded-tcpip` 时查询。
pub type RemoteForwardTable = Arc<Mutex<Vec<(String, u16, ForwardSpec)>>>;

pub struct ForwardRuntime {
    tasks: Vec<JoinHandle<()>>,
    handle: Arc<Handle<ClientHandler>>,
    remote: Vec<(String, u16)>,
}

impl ForwardRuntime {
    pub async fn start(
        options: &SshOptions,
        handle: Arc<Handle<ClientHandler>>,
        events: &EventSender,
        remote_table: &RemoteForwardTable,
    ) -> Self {
        let mut tasks = Vec::new();
        let mut remote = Vec::new();

        for spec in &options.local_forwards {
            match TcpListener::bind((spec.bind.as_str(), spec.listen_port)).await {
                Ok(listener) => {
                    let port = listener
                        .local_addr()
                        .map(|a| a.port())
                        .unwrap_or(spec.listen_port);
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[90m[本地转发 {}:{} → {}:{}]\x1b[0m\r\n",
                            spec.bind,
                            port,
                            spec.target_host,
                            spec.target_port
                        )
                        .into_bytes(),
                    ));
                    let h = Arc::clone(&handle);
                    let spec = spec.clone();
                    let events = events.clone();
                    tasks.push(tokio::spawn(async move {
                        serve_local(listener, h, spec, events).await;
                    }));
                }
                Err(err) => {
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[31m[本地转发 {}:{} 监听失败：{}]\x1b[0m\r\n",
                            spec.bind,
                            spec.listen_port,
                            err
                        )
                        .into_bytes(),
                    ));
                }
            }
        }

        for spec in &options.dynamic_forwards {
            let spec = spec.clone();
            match TcpListener::bind((spec.bind.as_str(), spec.listen_port)).await {
                Ok(listener) => {
                    let port = listener
                        .local_addr()
                        .map(|a| a.port())
                        .unwrap_or(spec.listen_port);
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[90m[动态转发（SOCKS5）{}:{}]\x1b[0m\r\n",
                            spec.bind,
                            port
                        )
                        .into_bytes(),
                    ));
                    let h = Arc::clone(&handle);
                    let events = events.clone();
                    tasks.push(tokio::spawn(async move {
                        serve_dynamic(listener, h, spec, events).await;
                    }));
                }
                Err(err) => {
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[31m[动态转发 {}:{} 监听失败：{}]\x1b[0m\r\n",
                            spec.bind,
                            spec.listen_port,
                            err
                        )
                        .into_bytes(),
                    ));
                }
            }
        }

        for spec in &options.remote_forwards {
            match handle
                .tcpip_forward(spec.bind.as_str(), u32::from(spec.listen_port))
                .await
            {
                Ok(port) => {
                    let port = u16::try_from(port).unwrap_or(spec.listen_port);
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[90m[远程转发 {}:{} → {}:{}]\x1b[0m\r\n",
                            spec.bind,
                            port,
                            spec.target_host,
                            spec.target_port
                        )
                        .into_bytes(),
                    ));
                    remote_table
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push((spec.bind.clone(), port, spec.clone()));
                    remote.push((spec.bind.clone(), port));
                }
                Err(err) => {
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[31m[远程转发 {}:{} 请求被拒绝：{}]\x1b[0m\r\n",
                            spec.bind,
                            spec.listen_port,
                            err
                        )
                        .into_bytes(),
                    ));
                }
            }
        }

        Self {
            tasks,
            handle,
            remote,
        }
    }

    pub async fn stop(self) {
        for task in self.tasks {
            task.abort();
        }
        for (bind, port) in self.remote {
            let _ = self
                .handle
                .cancel_tcpip_forward(bind, u32::from(port))
                .await;
        }
    }
}

async fn serve_local(
    listener: TcpListener,
    handle: Arc<Handle<ClientHandler>>,
    spec: ForwardSpec,
    events: EventSender,
) {
    loop {
        let Ok((local, peer)) = listener.accept().await else {
            break;
        };
        let h = Arc::clone(&handle);
        let spec = spec.clone();
        let events = events.clone();
        let origin = peer.ip().to_string();
        tokio::spawn(async move {
            match h
                .channel_open_direct_tcpip(
                    spec.target_host.as_str(),
                    u32::from(spec.target_port),
                    origin.as_str(),
                    u32::from(peer.port()),
                )
                .await
            {
                Ok(channel) => bridge(local, ChannelStream::new(channel)).await,
                Err(err) => {
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[31m[本地转发到 {}:{} 失败：{}]\x1b[0m\r\n",
                            spec.target_host,
                            spec.target_port,
                            err
                        )
                        .into_bytes(),
                    ));
                }
            }
        });
    }
}

async fn serve_dynamic(
    listener: TcpListener,
    handle: Arc<Handle<ClientHandler>>,
    _spec: DynamicForwardSpec,
    events: EventSender,
) {
    loop {
        let Ok((mut local, peer)) = listener.accept().await else {
            break;
        };
        let h = Arc::clone(&handle);
        let events = events.clone();
        let origin = peer.ip().to_string();
        tokio::spawn(async move {
            let target = match tokio::time::timeout(
                std::time::Duration::from_secs(10),
                read_socks5_connect(&mut local),
            )
            .await
            {
                Ok(Ok(target)) => {
                    let reply = [0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
                    if local.write_all(&reply).await.is_err() {
                        return;
                    }
                    target
                }
                _ => {
                    let _ = local
                        .write_all(&[0x05, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                        .await;
                    return;
                }
            };
            match h
                .channel_open_direct_tcpip(
                    target.0.as_str(),
                    u32::from(target.1),
                    origin.as_str(),
                    u32::from(peer.port()),
                )
                .await
            {
                Ok(channel) => bridge(local, ChannelStream::new(channel)).await,
                Err(err) => {
                    let _ = events.send(SessionEvent::Output(
                        tf!(
                            "\x1b[31m[动态转发到 {}:{} 失败：{}]\x1b[0m\r\n",
                            target.0,
                            target.1,
                            err
                        )
                        .into_bytes(),
                    ));
                }
            }
        });
    }
}

/// 读取 SOCKS5 CONNECT 请求（仅支持无认证方式 0x00 与 CONNECT 0x01）。
async fn read_socks5_connect<S>(stream: &mut S) -> std::io::Result<(String, u16)>
where
    S: AsyncReadExt + AsyncWriteExt + Unpin,
{
    let mut header = [0u8; 2];
    stream.read_exact(&mut header).await?;
    if header[0] != 0x05 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "unsupported SOCKS version",
        ));
    }
    let mut methods = vec![0u8; usize::from(header[1])];
    stream.read_exact(&mut methods).await?;
    if !methods.contains(&0x00) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "no acceptable SOCKS auth method",
        ));
    }
    stream.write_all(&[0x05, 0x00]).await?;

    let mut request = [0u8; 4];
    stream.read_exact(&mut request).await?;
    if request[0] != 0x05 || request[1] != 0x01 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "only SOCKS5 CONNECT is supported",
        ));
    }
    let host = match request[3] {
        0x01 => {
            let mut ip = [0u8; 4];
            stream.read_exact(&mut ip).await?;
            ip.iter().map(u8::to_string).collect::<Vec<_>>().join(".")
        }
        0x03 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await?;
            let mut bytes = vec![0u8; usize::from(len[0])];
            stream.read_exact(&mut bytes).await?;
            String::from_utf8(bytes).map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid domain")
            })?
        }
        0x04 => {
            let mut ip = [0u8; 16];
            stream.read_exact(&mut ip).await?;
            format!(
                "{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}",
                u16::from_be_bytes([ip[0], ip[1]]),
                u16::from_be_bytes([ip[2], ip[3]]),
                u16::from_be_bytes([ip[4], ip[5]]),
                u16::from_be_bytes([ip[6], ip[7]]),
                u16::from_be_bytes([ip[8], ip[9]]),
                u16::from_be_bytes([ip[10], ip[11]]),
                u16::from_be_bytes([ip[12], ip[13]]),
                u16::from_be_bytes([ip[14], ip[15]]),
            )
        }
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "unsupported SOCKS address type",
            ));
        }
    };
    let mut port = [0u8; 2];
    stream.read_exact(&mut port).await?;
    Ok((host, u16::from_be_bytes(port)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[tokio::test]
    async fn socks5_connect_parses_domain_and_ipv4() {
        let (mut client, mut server) = tokio::io::duplex(1024);
        let task = tokio::spawn(async move { read_socks5_connect(&mut server).await });
        client.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        let mut greeting = [0u8; 2];
        client.read_exact(&mut greeting).await.unwrap();
        assert_eq!(greeting, [0x05, 0x00]);
        client
            .write_all(&[
                0x05, 0x01, 0x00, 0x03, 0x0b, b'e', b'x', b'a', b'm', b'p', b'l', b'e', b'.', b'c',
                b'o', b'm', 0x1f, 0x90,
            ])
            .await
            .unwrap();
        assert_eq!(task.await.unwrap().unwrap(), ("example.com".into(), 8080));

        let (mut client, mut server) = tokio::io::duplex(1024);
        let task = tokio::spawn(async move { read_socks5_connect(&mut server).await });
        client.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        client.read_exact(&mut [0u8; 2]).await.unwrap();
        client
            .write_all(&[0x05, 0x01, 0x00, 0x01, 127, 0, 0, 1, 0x00, 0x50])
            .await
            .unwrap();
        assert_eq!(task.await.unwrap().unwrap(), ("127.0.0.1".into(), 80));
    }
}
