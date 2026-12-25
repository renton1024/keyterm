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

/// 通过独立 exec 通道执行的 tmux 操作请求。
#[derive(Debug, Clone)]
pub enum TmuxRequest {
    List,
    Rename { old: String, new: String },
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

/// 校验 tmux 会话名：tmux 不允许名称包含 `.`、`:` 或控制字符。
pub fn validate_session_name(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr!("会话名称不能为空").into());
    }
    if name.chars().any(|c| c.is_control() || c == '.' || c == ':') {
        return Err(tr!("会话名称不能包含 . 、: 或控制字符").into());
    }
    Ok(())
}

/// 新建并进入指定名称的会话；若同名会话已存在则直接切换/接入。
pub fn create_command(name: &str) -> String {
    let q = posix_arg(name.trim());
    let target = format!("={q}");
    tfn!("if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi", target => target, q => q)
}

/// 重命名已有会话：目标名用 `=` 前缀精确匹配，新名称为普通参数。
pub fn rename_command(old: &str, new: &str) -> String {
    format!(
        "tmux rename-session -t ={} {}",
        posix_arg(old),
        posix_arg(new.trim())
    )
}

/// 快捷键速查表：分组标题 + (按键, 说明)。
pub fn cheat_sheet() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    vec![
        (
            tr!("会话"),
            vec![
                ("Prefix + d", tr!("脱离当前会话（保持后台运行）")),
                ("Prefix + s", tr!("列出并选择会话")),
                ("Prefix + $", tr!("重命名当前会话")),
                ("Prefix + ( / )", tr!("切换上一个 / 下一个会话")),
                (tr!("tmux new -s <名>"), tr!("新建指定名称的会话")),
                (tr!("tmux attach -t <名>"), tr!("接入已有会话")),
                ("tmux ls", tr!("列出全部会话")),
                (tr!("tmux kill-session -t <名>"), tr!("关闭指定会话")),
            ],
        ),
        (
            tr!("窗口"),
            vec![
                ("Prefix + c", tr!("新建窗口")),
                ("Prefix + ,", tr!("重命名当前窗口")),
                ("Prefix + w", tr!("以列表选择窗口")),
                ("Prefix + n / p", tr!("下一个 / 上一个窗口")),
                ("Prefix + 0..9", tr!("跳转到指定编号窗口")),
                ("Prefix + &", tr!("关闭当前窗口")),
            ],
        ),
        (
            tr!("窗格"),
            vec![
                ("Prefix + %", tr!("左右分屏（垂直切分）")),
                ("Prefix + \"", tr!("上下分屏（水平切分）")),
                (tr!("Prefix + 方向键"), tr!("按方向切换窗格")),
                ("Prefix + o", tr!("循环切换到下一个窗格")),
                ("Prefix + q", tr!("显示窗格编号")),
                ("Prefix + x", tr!("关闭当前窗格")),
                ("Prefix + z", tr!("最大化 / 还原当前窗格")),
                ("Prefix + { / }", tr!("与左 / 右窗格交换位置")),
                (tr!("Prefix + Ctrl+方向键"), tr!("调整窗格大小")),
                ("Prefix + !", tr!("将当前窗格移出为独立窗口")),
            ],
        ),
        (
            tr!("滚动与复制"),
            vec![
                ("Prefix + [", tr!("进入复制 / 滚动模式")),
                ("PageUp / PageDown", tr!("向上 / 向下翻页")),
                ("Space / Enter", tr!("开始选区 / 复制选区")),
                ("q / Esc", tr!("退出复制模式")),
                ("Prefix + ]", tr!("粘贴最近一次复制的内容")),
            ],
        ),
        (
            tr!("其他"),
            vec![
                ("Prefix + ?", tr!("显示 tmux 内置快捷键帮助")),
                ("Prefix + :", tr!("进入 tmux 命令提示符")),
                ("Prefix + t", tr!("显示时钟")),
                ("Prefix + r", tr!("重新加载 tmux.conf")),
            ],
        ),
    ]
}

/// 默认前缀键提示。
pub fn prefix_hint() -> &'static str {
    tr!("Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）")
}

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
    fn builds_safe_switch_create_and_rename_commands() {
        let cmd = switch_command("my'sess");
        assert!(cmd.contains("tmux switch-client -t ='my'\\''sess'"));
        assert!(cmd.contains("tmux attach-session -t ='my'\\''sess'"));
        let create = create_command("my'sess");
        assert!(create.contains("tmux new-session -s 'my'\\''sess'"));
        assert!(create.contains("tmux has-session -t ='my'\\''sess'"));
        assert!(create.contains("command -v tmux"));
        assert_eq!(
            rename_command("old", "new'sess"),
            "tmux rename-session -t =old 'new'\\''sess'"
        );
        let list = list_command();
        assert!(list.contains("#{session_name}"));
        assert!(list.contains('\t'));
        assert!(!list.contains("\\t"));
    }

    #[test]
    fn validates_session_names() {
        assert!(validate_session_name("dev").is_ok());
        assert!(validate_session_name(" my-work ").is_ok());
        assert!(validate_session_name("").is_err());
        assert!(validate_session_name("   ").is_err());
        assert!(validate_session_name("a.b").is_err());
        assert!(validate_session_name("a:b").is_err());
        assert!(validate_session_name("a\nb").is_err());
    }

    #[test]
    fn cheat_sheet_covers_core_groups() {
        assert_eq!(cheat_sheet().len(), 5);
        assert!(cheat_sheet().iter().all(|(_, items)| !items.is_empty()));
    }
}
