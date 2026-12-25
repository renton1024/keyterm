//! 历史命令来源与前缀提示：解析本机 / 远端 shell 历史文件，给出最近匹配建议。

use std::collections::HashSet;
use std::path::PathBuf;

/// 单个会话最多保留的历史命令条数。
const MAX_HISTORY: usize = 5000;
/// 单条命令的最大长度，避免异常历史文件拖慢匹配。
const MAX_COMMAND_LEN: usize = 2000;

/// 历史命令来源。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HistorySource {
    /// 本机历史文件 + 远端主机的历史文件
    #[default]
    Both,
    /// 仅本机历史文件
    Local,
    /// 仅远端主机的历史文件
    Remote,
}

/// 按「最近使用在前」保存的命令历史。
#[derive(Debug, Clone, Default)]
pub struct HistoryStore {
    entries: Vec<String>,
    seen: HashSet<String>,
}

impl HistoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 按给定顺序合并历史条目（第一个参数视为最新）。
    pub fn merge<I, S>(&mut self, lines: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for raw in lines {
            let cmd = raw.as_ref().trim();
            if cmd.is_empty() || cmd.len() > MAX_COMMAND_LEN || cmd.starts_with('#') {
                continue;
            }
            let owned = cmd.to_string();
            if self.seen.insert(owned.clone()) {
                self.entries.push(owned);
            }
        }
        self.trim();
    }

    /// 记录本会话中提交的命令，供后续提示优先匹配。
    pub fn record(&mut self, command: impl AsRef<str>) {
        let cmd = command.as_ref().trim();
        if cmd.is_empty() || cmd.len() > MAX_COMMAND_LEN {
            return;
        }
        if let Some(pos) = self.entries.iter().position(|e| e == cmd) {
            self.entries.remove(pos);
        }
        self.entries.insert(0, cmd.to_string());
        self.seen.insert(cmd.to_string());
        self.trim();
    }

    fn trim(&mut self) {
        if self.entries.len() > MAX_HISTORY {
            let removed = self.entries.drain(MAX_HISTORY..).collect::<Vec<_>>();
            for cmd in removed {
                self.seen.remove(&cmd);
            }
        }
    }

    /// 返回前缀匹配的最近若干条历史命令（最近优先、已去重），排除完全相同的输入。
    pub fn suggestions(&self, prefix: &str, limit: usize) -> Vec<&str> {
        if prefix.trim().is_empty() || limit == 0 {
            return Vec::new();
        }
        self.entries
            .iter()
            .filter(|cmd| cmd.starts_with(prefix) && cmd.len() > prefix.len())
            .take(limit)
            .map(String::as_str)
            .collect()
    }
}

/// 解析 bash / zsh extended / fish 的历史文件内容，返回按文件顺序（旧→新）排列的命令。
pub fn parse_history_text(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        // bash 的时间戳注释行、远端历史的分隔标记、fish 的元数据行都不是命令。
        if is_bash_timestamp(line)
            || line.starts_with("# --- ")
            || line.starts_with("  when:")
            || line.starts_with("  paths:")
            || (line.starts_with("- ") && !line.starts_with("- cmd: "))
        {
            continue;
        }
        let line = if let Some(cmd) = line.strip_prefix("- cmd: ") {
            cmd
        } else if let Some(rest) = line.strip_prefix(": ") {
            // zsh EXTENDED_HISTORY：": <时间戳>:<耗时>;<命令>"
            let Some((_, cmd)) = rest.split_once(';') else {
                continue;
            };
            cmd
        } else {
            line
        };
        // 反斜杠续行：合并到同一条命令。
        if line.ends_with('\\') && !line.ends_with("\\\\") {
            current.push_str(line.strip_suffix('\\').unwrap_or(line).trim_end());
            current.push(' ');
            continue;
        }
        current.push_str(line.trim_start());
        let cmd = std::mem::take(&mut current);
        let cmd = cmd.trim();
        if !cmd.is_empty() && !cmd.starts_with('#') {
            out.push(cmd.to_string());
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

fn is_bash_timestamp(line: &str) -> bool {
    line.strip_prefix('#')
        .is_some_and(|rest| !rest.is_empty() && rest.trim().bytes().all(|b| b.is_ascii_digit()))
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// 读取本机常见 shell 历史文件，返回按「最近优先」合并后的命令列表。
pub fn load_local_histories() -> Vec<String> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Some(histfile) = std::env::var_os("HISTFILE") {
        paths.push(PathBuf::from(histfile));
    }
    paths.push(home.join(".bash_history"));
    paths.push(home.join(".zsh_history"));
    let xdg_data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local").join("share"));
    paths.push(xdg_data.join("fish").join("fish_history"));

    let mut store = HistoryStore::new();
    for path in paths {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let mut commands = parse_history_text(&text);
            commands.reverse();
            store.merge(commands);
        }
    }
    store.entries
}

/// 在远端主机上静默读取历史文件的命令；通过独立 exec 通道执行，不写入终端屏幕。
pub fn remote_history_command() -> &'static str {
    r#"for f in "$HISTFILE" "$HOME/.bash_history" "$HOME/.zsh_history" "${XDG_DATA_HOME:-$HOME/.local/share}/fish/fish_history"; do if [ -n "$f" ] && [ -f "$f" ]; then printf '\n# --- %s ---\n' "$f"; cat "$f"; fi; done"#
}

/// 粗略判断一行是否像 shell 提示符，用于自动学习 PS1。
pub fn is_prompt_like(line: &str) -> bool {
    let trimmed = line.trim_end();
    if trimmed.is_empty() || trimmed.len() > 160 {
        return false;
    }
    trimmed
        .chars()
        .next_back()
        .is_some_and(|c| matches!(c, '$' | '#' | '>' | '%' | '❯' | '›' | ':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bash_timestamps_and_continuations() {
        let text =
            "#1700000000\nls -la\n#1700000001\nmake build \\\n  test\n#1700000002\necho done\n";
        assert_eq!(
            parse_history_text(text),
            vec!["ls -la", "make build test", "echo done"]
        );
    }

    #[test]
    fn parses_zsh_extended_and_fish_history() {
        let zsh = ": 1700000000:0;git status\n: 1700000001:3;docker ps -a\n";
        assert_eq!(parse_history_text(zsh), vec!["git status", "docker ps -a"]);
        let fish = "- cmd: cargo test\n  when: 1700000000\n- cmd: ssh prod\n  when: 1700000001\n";
        assert_eq!(parse_history_text(fish), vec!["cargo test", "ssh prod"]);
    }

    #[test]
    fn suggests_most_recent_prefix_match() {
        let mut store = HistoryStore::new();
        store.merge(["git push origin main", "git status", "grep -R foo ."]);
        fn top<'a>(store: &'a HistoryStore, prefix: &str) -> Option<&'a str> {
            store.suggestions(prefix, 1).first().copied()
        }
        assert_eq!(top(&store, "git "), Some("git push origin main"));
        assert_eq!(top(&store, "git push"), Some("git push origin main"));
        assert_eq!(top(&store, "git pu"), Some("git push origin main"));
        assert_eq!(top(&store, "git s"), Some("git status"));
        assert_eq!(top(&store, "git push origin main"), None);
        assert_eq!(top(&store, "zzz"), None);
        assert_eq!(top(&store, ""), None);
        store.record("git status --short");
        assert_eq!(top(&store, "git s"), Some("git status --short"));
        assert_eq!(store.entries.len(), 4);
        assert_eq!(
            store.suggestions("git ", 3),
            vec!["git status --short", "git push origin main", "git status"]
        );
        assert_eq!(store.suggestions("git ", 1).len(), 1);
    }

    #[test]
    fn deduplicates_while_merging() {
        let mut store = HistoryStore::new();
        store.merge(["ls", "pwd", "ls -la"]);
        store.merge(["pwd", "cd /tmp"]);
        assert_eq!(store.entries, vec!["ls", "pwd", "ls -la", "cd /tmp"]);
    }

    #[test]
    fn recognizes_common_prompt_shapes() {
        assert!(is_prompt_like("renton@MacBook-Pro ~ % "));
        assert!(is_prompt_like("user@10.0.0.1:~$ "));
        assert!(is_prompt_like("[root@host /]# "));
        assert!(is_prompt_like("❯ "));
        assert!(!is_prompt_like("total 24"));
        assert!(!is_prompt_like(""));
    }
}
