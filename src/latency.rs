use std::collections::HashMap;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::model::Host;

/// 单次 TCP 握手探测的最长等待时间。
const PROBE_TIMEOUT: Duration = Duration::from_millis(2500);
/// 自动刷新延迟的间隔。
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// 某台主机的 SSH 端口探测状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Latency {
    Pending,
    Ok(u128),
    Unreachable,
}

pub type LatencyMap = HashMap<String, Latency>;

/// 在后台线程并发探测 SSH 端口的 TCP 握手耗时，避免阻塞界面。
#[derive(Clone, Default)]
pub struct LatencyProber {
    results: Arc<Mutex<LatencyMap>>,
}

impl LatencyProber {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> LatencyMap {
        self.results
            .lock()
            .map(|map| map.clone())
            .unwrap_or_default()
    }

    pub fn has_pending(&self) -> bool {
        self.results
            .lock()
            .map(|map| map.values().any(|v| *v == Latency::Pending))
            .unwrap_or(false)
    }

    pub fn probe_all(&self, hosts: &[Host]) {
        for host in hosts {
            self.probe(host);
        }
    }

    pub fn probe(&self, host: &Host) {
        self.set(&host.id, Latency::Pending);
        let results = Arc::clone(&self.results);
        let id = host.id.clone();
        let addr = (host.host.trim().to_string(), host.port);
        thread::spawn(move || {
            let result = measure(&addr);
            if let Ok(mut map) = results.lock()
                && map.get(&id) == Some(&Latency::Pending)
            {
                map.insert(id, result);
            }
        });
    }

    pub fn forget(&self, id: &str) {
        if let Ok(mut map) = self.results.lock() {
            map.remove(id);
        }
    }

    fn set(&self, id: &str, value: Latency) {
        if let Ok(mut map) = self.results.lock() {
            map.insert(id.to_string(), value);
        }
    }
}

/// 直接对 SSH 端口做 TCP 连接测时，比 ICMP ping 更贴近实际可连接性，且无需管理员权限。
fn measure(addr: &(String, u16)) -> Latency {
    let start = Instant::now();
    let Ok(addrs) = (addr.0.as_str(), addr.1).to_socket_addrs() else {
        return Latency::Unreachable;
    };
    let deadline = start + PROBE_TIMEOUT;
    for socket_addr in addrs {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        if TcpStream::connect_timeout(&socket_addr, remaining).is_ok() {
            return Latency::Ok(start.elapsed().as_millis());
        }
    }
    Latency::Unreachable
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn measures_open_ssh_port() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let accept = thread::spawn(move || {
            let _ = listener.accept();
        });
        let latency = measure(&("127.0.0.1".into(), port));
        assert!(matches!(latency, Latency::Ok(_)));
        accept.join().unwrap();
    }
}
