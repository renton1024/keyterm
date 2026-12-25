//! 独立 exec 通道：远端历史查询与 tmux 会话列表/改名。

use std::time::Duration;

use russh::{ChannelMsg, client::Handle};

use super::ClientHandler;
use crate::embedded::history;
use crate::embedded::tmux::{self, TmuxSession};

/// 通过独立 exec 通道读取远端 shell 历史，带 4 秒超时与 2MB 上限。
pub(super) async fn fetch_remote_history_cmd(session: &mut Handle<ClientHandler>) -> Vec<String> {
    let Ok(mut channel) = session.channel_open_session().await else {
        return Vec::new();
    };
    if channel
        .exec(true, history::remote_history_command())
        .await
        .is_err()
    {
        return Vec::new();
    }
    let mut buf = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while buf.len() < 2 * 1024 * 1024 {
        let Ok(Some(msg)) = tokio::time::timeout_at(deadline, channel.wait()).await else {
            break;
        };
        match msg {
            ChannelMsg::Data { data } => buf.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => buf.extend_from_slice(&data),
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines = history::parse_history_text(&text);
    lines.reverse();
    lines
}

/// 通过独立 exec 通道只读查询远端 tmux 会话列表，带 4 秒超时与 256KB 上限。
pub(super) async fn fetch_tmux_sessions(
    session: &mut Handle<ClientHandler>,
) -> Result<Vec<TmuxSession>, String> {
    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|e| tfn!("打开 tmux 查询通道失败：{e}", e => e))?;
    channel
        .exec(true, tmux::list_command())
        .await
        .map_err(|e| tfn!("执行 tmux list-sessions 失败：{e}", e => e))?;
    let mut buf = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while buf.len() < 256 * 1024 {
        let Ok(Some(msg)) = tokio::time::timeout_at(deadline, channel.wait()).await else {
            break;
        };
        match msg {
            ChannelMsg::Data { data } => buf.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => buf.extend_from_slice(&data),
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    Ok(tmux::parse_sessions(&String::from_utf8_lossy(&buf)))
}

/// 通过独立 exec 通道执行 `tmux rename-session`，带 4 秒超时与 stderr 错误提取。
pub(super) async fn rename_tmux_session(
    session: &mut Handle<ClientHandler>,
    old: &str,
    new: &str,
) -> Result<String, String> {
    tmux::validate_session_name(new)?;
    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|e| tfn!("打开 tmux 改名通道失败：{e}", e => e))?;
    channel
        .exec(true, tmux::rename_command(old, new))
        .await
        .map_err(|e| tfn!("执行 tmux rename-session 失败：{e}", e => e))?;
    let mut stderr = String::new();
    let mut status = 0u32;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    loop {
        let Ok(Some(msg)) = tokio::time::timeout_at(deadline, channel.wait()).await else {
            break;
        };
        match msg {
            ChannelMsg::Data { .. } => {}
            ChannelMsg::ExtendedData { data, .. } => {
                if stderr.len() < 8192 {
                    stderr.push_str(&String::from_utf8_lossy(&data));
                }
            }
            ChannelMsg::ExitStatus { exit_status } => status = exit_status,
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    if status != 0 {
        let msg = stderr.trim();
        return Err(if msg.is_empty() {
            tfn!("tmux 改名失败（退出码 {status}）", status => status)
        } else {
            msg.to_string()
        });
    }
    Ok(new.trim().to_string())
}
