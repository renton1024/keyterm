use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// 与渲染前端无关的事件循环唤醒回调。
pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

use crate::config::config_dir;
use crate::model::new_id;

const DEFAULT_PORT: u16 = 47311;

/// 单实例之间传递的命令。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum IpcCommand {
    Activate,
    Connect(String),
}

/// 运行在已有实例中的本地回环服务。
pub struct IpcServer {
    rx: Receiver<IpcCommand>,
    waker: Arc<Mutex<Option<WakeFn>>>,
}

impl IpcServer {
    /// 绑定成功表示当前是唯一实例；失败说明已有实例在运行。
    pub fn bind() -> Option<Self> {
        let port = ipc_port();
        let listener = TcpListener::bind(("127.0.0.1", port)).ok()?;
        let token = token()?;
        let (tx, rx) = mpsc::channel();
        let waker: Arc<Mutex<Option<WakeFn>>> = Arc::new(Mutex::new(None));
        let waker_thread = Arc::clone(&waker);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
                let mut reader = BufReader::new(match stream.try_clone() {
                    Ok(s) => s,
                    Err(_) => continue,
                });
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let line = line.trim_end_matches(['\n', '\r']);
                let Some((received_token, payload)) = line.split_once('\t') else {
                    continue;
                };
                if received_token != token {
                    continue;
                }
                if let Ok(cmd) = serde_json::from_str::<IpcCommand>(payload) {
                    let _ = tx.send(cmd);
                    let _ = (&stream).write_all(b"OK\n");
                    if let Ok(guard) = waker_thread.lock()
                        && let Some(waker) = guard.as_ref()
                    {
                        waker();
                    }
                }
            }
        });
        Some(Self { rx, waker })
    }

    /// 注册 UI 事件循环唤醒器，使外部命令能立即唤起主窗口。
    pub fn set_waker(&self, waker: WakeFn) {
        if let Ok(mut guard) = self.waker.lock() {
            *guard = Some(waker);
        }
    }

    pub fn try_recv(&self) -> Option<IpcCommand> {
        self.rx.try_recv().ok()
    }
}

/// 向已有实例发送命令；没有实例或通信失败时返回 false。
pub fn send(cmd: &IpcCommand) -> bool {
    let (Some(token), Ok(payload)) = (token(), serde_json::to_string(cmd)) else {
        return false;
    };
    let addr = format!("127.0.0.1:{}", ipc_port());
    let Ok(mut addrs) = addr.to_socket_addrs() else {
        return false;
    };
    let Some(sock) = addrs.next() else {
        return false;
    };
    let Ok(stream) = TcpStream::connect_timeout(&sock, Duration::from_millis(300)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let mut writer = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return false,
    };
    if writer
        .write_all(format!("{token}\t{payload}\n").as_bytes())
        .is_err()
    {
        return false;
    }
    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader.read_line(&mut response).is_ok() && response.trim() == "OK"
}

fn ipc_port() -> u16 {
    std::env::var("KEYTERM_IPC_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// 同机共享的小令牌，避免与占用同一端口的其他程序串话。
fn token() -> Option<String> {
    let path = config_dir().ok()?.join("ipc.token");
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let trimmed = existing.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let generated = format!("{}-{}", new_id(), std::process::id());
    let dir = path.parent()?;
    std::fs::create_dir_all(dir).ok()?;
    crate::private_fs::private_dir(dir);
    std::fs::write(&path, &generated).ok()?;
    crate::private_fs::private_file(&path);
    Some(generated)
}
