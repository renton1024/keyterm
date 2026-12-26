//! SSH 通道与异步 TCP 流之间的桥接，供 ProxyJump 隧道与端口转发复用。

use russh::{Channel, ChannelId, ChannelMsg};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf, split};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;

/// 可直接作为 `russh::client::connect_stream` 输入的 TCP/隧道流。
pub enum SshStream {
    Tcp(TcpStream),
    Channel(ChannelStream),
}

impl AsyncRead for SshStream {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        match &mut *self {
            Self::Tcp(s) => std::pin::Pin::new(s).poll_read(cx, buf),
            Self::Channel(s) => std::pin::Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for SshStream {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        match &mut *self {
            Self::Tcp(s) => std::pin::Pin::new(s).poll_write(cx, buf),
            Self::Channel(s) => std::pin::Pin::new(s).poll_write(cx, buf),
        }
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        match &mut *self {
            Self::Tcp(s) => std::pin::Pin::new(s).poll_flush(cx),
            Self::Channel(s) => std::pin::Pin::new(s).poll_flush(cx),
        }
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        match &mut *self {
            Self::Tcp(s) => std::pin::Pin::new(s).poll_shutdown(cx),
            Self::Channel(s) => std::pin::Pin::new(s).poll_shutdown(cx),
        }
    }
}

/// 把一条已确认的 `direct-tcpip` 通道包装成 `AsyncRead + AsyncWrite` 流，
/// 可直接传给 `russh::client::connect_stream` 建立下一跳 SSH 会话。
pub struct ChannelStream {
    reader: tokio::io::ReadHalf<tokio::io::DuplexStream>,
    writer: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    tasks: Vec<JoinHandle<()>>,
}

impl ChannelStream {
    pub fn new<S>(channel: Channel<S>) -> Self
    where
        S: From<(ChannelId, ChannelMsg)> + Send + Sync + 'static,
    {
        let (mut chan_read, chan_write) = channel.split();
        let (client_io, bridge_io) = tokio::io::duplex(256 * 1024);
        let (mut bridge_read, mut bridge_write) = split(bridge_io);

        let writer_task = tokio::spawn(async move {
            let mut buf = [0u8; 32 * 1024];
            loop {
                match bridge_read.read(&mut buf).await {
                    Ok(0) => {
                        let _ = chan_write.eof().await;
                        break;
                    }
                    Ok(n) => {
                        if chan_write.data_bytes(buf[..n].to_vec()).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        let reader_task = tokio::spawn(async move {
            while let Some(msg) = chan_read.wait().await {
                match msg {
                    ChannelMsg::Data { data } => {
                        if bridge_write.write_all(&data).await.is_err() {
                            break;
                        }
                    }
                    ChannelMsg::Eof | ChannelMsg::Close => break,
                    _ => {}
                }
            }
            let _ = bridge_write.shutdown().await;
        });

        let (reader, writer) = split(client_io);
        Self {
            reader,
            writer,
            tasks: vec![writer_task, reader_task],
        }
    }
}

impl AsyncRead for ChannelStream {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.reader).poll_read(cx, buf)
    }
}

impl AsyncWrite for ChannelStream {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.writer).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.writer).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.writer).poll_shutdown(cx)
    }
}

impl Drop for ChannelStream {
    fn drop(&mut self) {
        for task in self.tasks.drain(..) {
            task.abort();
        }
    }
}

/// 双向转发两条已建立的 TCP/隧道流，任一端结束后优雅关闭另一端。
pub async fn bridge<A, B>(mut a: A, mut b: B)
where
    A: AsyncRead + AsyncWrite + Unpin + Send,
    B: AsyncRead + AsyncWrite + Unpin + Send,
{
    let (mut a_read, mut a_write) = split(&mut a);
    let (mut b_read, mut b_write) = split(&mut b);
    tokio::join!(
        async {
            let _ = tokio::io::copy(&mut a_read, &mut b_write).await;
            let _ = b_write.shutdown().await;
        },
        async {
            let _ = tokio::io::copy(&mut b_read, &mut a_write).await;
            let _ = a_write.shutdown().await;
        }
    );
}
