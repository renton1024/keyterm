//! tmux 辅助：远端会话列表查询、切换/新建命令构造与快捷键速查表。

use crate::model::posix_arg;

/// 远端 tmux 会话信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmuxSession {
    pub name: String,
    pub windows: usize,
    pub attached: bool,
    pub created: u64,
}

/// 用独立 exec 通道读取会话列表；不依赖交互 shell 的 `$TMUX`。
///
/// tmux 的 `-F` 不会解释字面量 `\t`，所以这里必须输出真实制表符字节；
/// tmux 会转义会话名中出现的制表符，因此该分隔符不会与名称冲突。
pub fn list_command() -> String {
    "tmux list-sessions -F '#{session_name}\t#{session_windows}\t#{session_attached}\t#{session_created}' 2>/dev/null"
        .to_string()
}

/// 解析 `list-sessions -F` 的制表符输出。
pub fn parse_sessions(output: &str) -> Vec<TmuxSession> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.matches('\t').count() < 3 {
                return None;
            }
            let mut fields = line.split('\t');
            let name = fields.next()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let windows = fields
                .next()
                .and_then(|s| s.trim().parse::<usize>().ok())
                .unwrap_or(1);
            let attached = fields
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0)
                > 0;
            let created = fields
                .next()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);
            Some(TmuxSession {
                name,
                windows,
                attached,
                created,
            })
        })
        .collect()
}

/// 切换到指定会话：已在 tmux 内则用 `switch-client`，否则 `attach-session`。
/// 目标名加 `=` 前缀强制精确匹配会话，避免名称中的 `:` 被当成窗口分隔符。
pub fn switch_command(name: &str) -> String {
    let quoted = format!("={}", posix_arg(name));
    format!(
        "if [ -n \"$TMUX\" ]; then tmux switch-client -t {quoted}; else tmux attach-session -t {quoted} || tmux new-session -A -s {quoted}; fi"
    )
}

/// 一键新建并进入会话：名称由 tmux 自动分配，避免与已有会话冲突。
pub fn create_command() -> &'static str {
    "if command -v tmux >/dev/null 2>&1; then ( __s=$(tmux new-session -d -P -F '#{session_name}') && { if [ -n \"$TMUX\" ]; then tmux switch-client -t \"=$__s\"; else tmux attach-session -t \"=$__s\"; fi; } ); else echo 'tmux 未安装' >&2; fi"
}

/// 快捷键速查表：分组标题 + (按键, 说明)。
pub const CHEAT_SHEET: &[(&str, &[(&str, &str)])] = &[
    (
        "会话",
        &[
            ("Prefix + d", "脱离当前会话（保持后台运行）"),
            ("Prefix + s", "列出并选择会话"),
            ("Prefix + $", "重命名当前会话"),
            ("Prefix + ( / )", "切换上一个 / 下一个会话"),
            ("tmux new -s <名>", "新建指定名称的会话"),
            ("tmux attach -t <名>", "接入已有会话"),
            ("tmux ls", "列出全部会话"),
            ("tmux kill-session -t <名>", "关闭指定会话"),
        ],
    ),
    (
        "窗口",
        &[
            ("Prefix + c", "新建窗口"),
            ("Prefix + ,", "重命名当前窗口"),
            ("Prefix + w", "以列表选择窗口"),
            ("Prefix + n / p", "下一个 / 上一个窗口"),
            ("Prefix + 0..9", "跳转到指定编号窗口"),
            ("Prefix + &", "关闭当前窗口"),
        ],
    ),
    (
        "窗格",
        &[
            ("Prefix + %", "左右分屏（垂直切分）"),
            ("Prefix + \"", "上下分屏（水平切分）"),
            ("Prefix + 方向键", "按方向切换窗格"),
            ("Prefix + o", "循环切换到下一个窗格"),
            ("Prefix + q", "显示窗格编号"),
            ("Prefix + x", "关闭当前窗格"),
            ("Prefix + z", "最大化 / 还原当前窗格"),
            ("Prefix + { / }", "与左 / 右窗格交换位置"),
            ("Prefix + Ctrl+方向键", "调整窗格大小"),
            ("Prefix + !", "将当前窗格移出为独立窗口"),
        ],
    ),
    (
        "滚动与复制",
        &[
            ("Prefix + [", "进入复制 / 滚动模式"),
            ("PageUp / PageDown", "向上 / 向下翻页"),
            ("Space / Enter", "开始选区 / 复制选区"),
            ("q / Esc", "退出复制模式"),
            ("Prefix + ]", "粘贴最近一次复制的内容"),
        ],
    ),
    (
        "其他",
        &[
            ("Prefix + ?", "显示 tmux 内置快捷键帮助"),
            ("Prefix + :", "进入 tmux 命令提示符"),
            ("Prefix + t", "显示时钟"),
            ("Prefix + r", "重新加载 tmux.conf"),
        ],
    ),
];

/// 默认前缀键提示。
pub const PREFIX_HINT: &str = "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tmux_list_sessions() {
        let out = "dev\t3\t1\t1700000000\nlogs\t1\t0\t1700000100\nmy'sess\t2\t0\t1700000200\n";
        let sessions = parse_sessions(out);
        assert_eq!(sessions.len(), 3);
        assert_eq!(sessions[0].name, "dev");
        assert_eq!(sessions[0].windows, 3);
        assert!(sessions[0].attached);
        assert_eq!(sessions[0].created, 1700000000);
        assert!(!sessions[1].attached);
        assert_eq!(sessions[2].name, "my'sess");
        assert_eq!(sessions[2].windows, 2);
        assert!(parse_sessions("no server running\n").is_empty());
    }

    #[test]
    fn builds_safe_switch_and_create_commands() {
        let cmd = switch_command("my'sess");
        assert!(cmd.contains("tmux switch-client -t ='my'\\''sess'"));
        assert!(cmd.contains("tmux attach-session -t ='my'\\''sess'"));
        assert!(create_command().contains("tmux new-session -d -P -F"));
        assert!(create_command().contains("command -v tmux"));
        let list = list_command();
        assert!(list.contains("#{session_name}"));
        assert!(list.contains('\t'));
        assert!(!list.contains("\\t"));
    }

    #[test]
    fn cheat_sheet_covers_core_groups() {
        assert_eq!(CHEAT_SHEET.len(), 5);
        assert!(CHEAT_SHEET.iter().all(|(_, items)| !items.is_empty()));
    }
}
