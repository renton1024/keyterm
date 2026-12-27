//! 内置 SSH 客户端与内嵌终端会话管理。

pub mod cwd;
pub mod history;
pub mod jump;
pub mod known_hosts;
pub mod options;
pub mod port_forward;
pub mod session;
#[path = "session_auth.rs"]
mod session_auth;
pub mod sftp;
pub mod termwiz_screen;
pub mod tmux;
pub mod tunnel;

use std::collections::HashMap;

use crate::model::Host;

use self::session::EmbeddedSession;
pub use self::session::{Credentials, SessionOptions};

/// 管理多个并发的内嵌 SSH 会话及其 Tokio 运行时。
pub struct SessionManager {
    pub sessions: Vec<EmbeddedSession>,
    pub active: Option<usize>,
    runtimes: HashMap<String, tokio::runtime::Runtime>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: Vec::new(),
            active: None,
            runtimes: HashMap::new(),
        }
    }

    pub fn open(&mut self, host: &Host, options: SessionOptions) {
        let (session, runtime) = session::spawn(host.clone(), options);
        let id = session.id.clone();
        self.runtimes.insert(id, runtime);
        self.sessions.push(session);
        self.active = Some(self.sessions.len() - 1);
    }

    #[cfg(test)]
    pub(crate) fn insert_test_session(&mut self, session: EmbeddedSession) {
        self.sessions.push(session);
        self.active = Some(self.sessions.len() - 1);
    }

    pub fn close(&mut self, id: &str) {
        if let Some(index) = self.sessions.iter().position(|s| s.id == id) {
            self.sessions[index].disconnect();
            self.sessions.remove(index);
            self.runtimes.remove(id);
            self.active = match self.active {
                Some(current) if current == index => {
                    if self.sessions.is_empty() {
                        None
                    } else {
                        Some(index.min(self.sessions.len() - 1))
                    }
                }
                Some(current) if current > index => Some(current - 1),
                other => other,
            };
        }
    }

    pub fn active(&self) -> Option<&EmbeddedSession> {
        self.active.and_then(|i| self.sessions.get(i))
    }

    pub fn active_mut(&mut self) -> Option<&mut EmbeddedSession> {
        self.active.and_then(|i| self.sessions.get_mut(i))
    }

    /// 将终端视口尺寸同步到所有会话的本地屏幕与远端 PTY。
    pub fn resize_all(&mut self, rows: u16, cols: u16) -> bool {
        let mut changed = false;
        for session in &mut self.sessions {
            if session.screen.size() != (rows, cols) {
                session.screen.resize(rows, cols);
                session.send_resize(rows, cols);
                changed = true;
            }
        }
        changed
    }

    /// 拉取所有会话的后台事件，返回是否有会话发生变化。
    pub fn drain_all(&mut self) -> bool {
        let mut changed = false;
        for session in &mut self.sessions {
            changed |= session.drain_events();
        }
        changed
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }
}

/// 序列化修改进程 HOME 环境变量的测试，避免并行测试互相干扰。
#[cfg(test)]
pub(crate) static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod options_e2e;
#[cfg(all(test, target_os = "macos"))]
#[path = "sftp_e2e.rs"]
mod sftp_e2e;
