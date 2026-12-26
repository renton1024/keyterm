use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// 一台 SSH 主机的配置信息。
/// 密码与私钥口令默认不落盘；仅在用户主动勾选「记住凭证」时明文保存到当前配置文件。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Host {
    /// 稳定标识，用于列表 key 与编辑/删除定位。
    pub id: String,
    /// 显示名称（别名）。
    pub name: String,
    /// 主机地址（域名或 IP）。
    pub host: String,
    /// SSH 端口，默认 22。
    pub port: u16,
    /// 登录用户名，留空则使用系统当前用户。
    pub user: String,
    /// 私钥 / 证书文件路径，留空则使用 ssh 默认密钥或 ssh-agent。
    pub identity: String,
    /// 已记住的登录密码（仅用户主动选择保存时写入）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// 已记住的私钥口令（仅用户主动选择保存时写入）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passphrase: Option<String>,
    /// 备注。
    pub note: String,
    /// 分组标签，留空表示「未分组」。
    pub group: String,
    /// 是否收藏置顶。
    pub favorite: bool,
    /// 跳板机（对应 `-J`），可填本启动器中的别名或 `user@host:port`。
    pub jump: String,
    /// 额外 ssh 参数（如 `-o ServerAliveInterval=60 -L 8080:localhost:80`）。
    pub extra_args: String,
    /// 最近一次连接的 Unix 秒时间戳，0 表示从未连接。
    pub last_used: u64,
    /// 累计连接次数。
    pub connect_count: u64,
}

impl Default for Host {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            host: String::new(),
            port: 22,
            user: String::new(),
            identity: String::new(),
            password: None,
            passphrase: None,
            note: String::new(),
            group: String::new(),
            favorite: false,
            jump: String::new(),
            extra_args: String::new(),
            last_used: 0,
            connect_count: 0,
        }
    }
}

/// 私钥文件状态，用于在列表中提前提示路径错误或权限过宽。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityStatus {
    Default,
    Ok,
    Missing,
    #[cfg_attr(not(unix), allow(dead_code))]
    Insecure,
    Invalid,
}

impl Host {
    /// 是否已保存用于自动登录的密码或私钥口令。
    pub fn has_saved_credentials(&self) -> bool {
        self.password.as_deref().is_some_and(|s| !s.is_empty())
            || self.passphrase.as_deref().is_some_and(|s| !s.is_empty())
    }

    /// 校验字段合法性，同时防止地址、用户名或额外参数被拼成额外的 shell 命令。
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err(tr!("请填写主机名称").into());
        }
        let address = self.host.trim();
        if address.is_empty() {
            return Err(tr!("请填写主机地址").into());
        }
        if !address
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']' | '_'))
        {
            return Err(tr!("主机地址包含非法字符").into());
        }
        if self.port == 0 {
            return Err(tr!("端口需在 1–65535 之间").into());
        }
        let user = self.user.trim();
        if !user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '$'))
        {
            return Err(tr!("用户名包含非法字符").into());
        }
        if self.identity.contains('\n') || self.identity.contains('\r') {
            return Err(tr!("证书路径不能包含换行符").into());
        }
        let jump = self.jump.trim();
        if !jump.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']' | '_' | '@')
        }) {
            return Err(tr!("跳板机包含非法字符").into());
        }
        parse_extra_args(&self.extra_args)?;
        Ok(())
    }

    /// 构造 ssh 命令参数（不含密码）。
    /// 用户的额外参数放在最前面，便于覆盖默认 `-o ConnectTimeout`。
    pub fn ssh_args(&self, timeout_secs: u64) -> Result<Vec<String>, String> {
        self.validate()?;
        let mut args = parse_extra_args(&self.extra_args)?;
        args.push("-o".into());
        args.push(format!("ConnectTimeout={timeout_secs}"));
        if self.port != 22 {
            args.push("-p".into());
            args.push(self.port.to_string());
        }
        let identity = self.identity.trim();
        if !identity.is_empty() {
            args.push("-i".into());
            args.push(identity.to_string());
        }
        let jump = self.jump.trim();
        if !jump.is_empty() {
            args.push("-J".into());
            args.push(jump.to_string());
        }
        let target = match self.user.trim() {
            u if !u.is_empty() => format!("{u}@{}", self.host.trim()),
            _ => self.host.trim().to_string(),
        };
        args.push(target);
        Ok(args)
    }

    /// 供界面展示和复制的等效 ssh 命令（不含密码）。
    pub fn display_command(&self, timeout_secs: u64) -> String {
        let args = self
            .ssh_args(timeout_secs)
            .unwrap_or_else(|_| vec![self.host.trim().to_string()]);
        let mut parts = vec!["ssh".to_string()];
        parts.extend(args.into_iter().map(|a| posix_arg(&a)));
        parts.join(" ")
    }

    /// 检查私钥路径是否存在、权限是否过宽。
    pub fn identity_status(&self) -> IdentityStatus {
        let raw = self.identity.trim();
        if raw.is_empty() {
            return IdentityStatus::Default;
        }
        let path = expand_home(raw);
        let path = Path::new(&path);
        if !path.exists() {
            return IdentityStatus::Missing;
        }
        if !path.is_file() {
            return IdentityStatus::Invalid;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(mode) = path.metadata().map(|m| m.permissions().mode())
                && mode & 0o077 != 0
            {
                return IdentityStatus::Insecure;
            }
        }
        IdentityStatus::Ok
    }

    /// 主机连接信息的简短说明。
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("{}:{}", self.host.trim(), self.port)];
        let user = self.user.trim();
        if !user.is_empty() {
            parts.push(tfn!("用户 {user}", user => user));
        }
        if !self.group.trim().is_empty() {
            parts.push(tf!("分组 {}", self.group.trim()));
        }
        parts.join(" · ")
    }
}

/// 将 `~` / `~/` 展开为用户主目录。
pub fn expand_home(path: &str) -> String {
    if path == "~" {
        if let Some(home) = home_dir() {
            return home;
        }
    } else if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = home_dir()
    {
        return format!("{home}/{rest}");
    }
    path.to_string()
}

fn home_dir() -> Option<String> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|h| h.to_string_lossy().into_owned())
}

/// POSIX shell 单引号转义。
pub fn quote_posix(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// 仅对含特殊字符的参数加引号，让常见命令保持可读。
pub fn posix_arg(arg: &str) -> String {
    let safe = arg.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(c, '@' | '.' | '_' | '-' | ':' | '/' | ',' | '=' | '+')
    });
    if safe {
        arg.to_string()
    } else {
        quote_posix(arg)
    }
}

/// 解析用户在「额外 SSH 参数」中填写的类 shell 参数串。
/// 支持单/双引号与反斜杠转义，但拒绝 shell 元字符，避免命令注入。
pub fn parse_extra_args(input: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut has_token = false;

    for c in input.chars() {
        if matches!(
            c,
            ';' | '&' | '|' | '`' | '$' | '<' | '>' | '\n' | '\r' | '(' | ')'
        ) {
            return Err(tr!("额外 SSH 参数包含不允许的 shell 字符").into());
        }
        if escaped {
            current.push(c);
            escaped = false;
            has_token = true;
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            escaped = true;
            has_token = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                current.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                has_token = true;
            }
            c if c.is_whitespace() => {
                if has_token {
                    args.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            _ => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if escaped || quote.is_some() {
        return Err(tr!("额外 SSH 参数中的引号未闭合").into());
    }
    if has_token {
        args.push(current);
    }
    Ok(args)
}

/// 将 Unix 秒时间戳格式化为相对时间。
pub fn format_last_used(ts: u64) -> String {
    if ts == 0 {
        return tr!("从未").into();
    }
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return tr!("从未").into();
    };
    let secs = now.as_secs().saturating_sub(ts);
    if secs < 60 {
        tr!("刚刚").into()
    } else if secs < 3600 {
        tf!("{} 分钟前", secs / 60)
    } else if secs < 86400 {
        tf!("{} 小时前", secs / 3600)
    } else {
        tf!("{} 天前", secs / 86400)
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 生成稳定的本机唯一 ID。
pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{nanos:x}-{seq:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_command_respects_defaults() {
        let mut h = Host {
            name: "prod".into(),
            host: "10.0.0.1".into(),
            user: "root".into(),
            ..Default::default()
        };
        assert_eq!(
            h.display_command(10),
            "ssh -o ConnectTimeout=10 root@10.0.0.1"
        );
        h.port = 2222;
        h.identity = "/Users/me/.ssh/id_ed25519".into();
        assert_eq!(
            h.display_command(10),
            "ssh -o ConnectTimeout=10 -p 2222 -i /Users/me/.ssh/id_ed25519 root@10.0.0.1"
        );
    }

    #[test]
    fn saved_credentials_are_optional_and_never_in_ssh_command() {
        let mut h: Host = serde_json::from_str(
            r#"{"name":"prod","host":"10.0.0.1","user":"root","password":"s3cret"}"#,
        )
        .unwrap();
        assert!(h.has_saved_credentials());
        assert_eq!(h.passphrase, None);
        assert!(!h.display_command(10).contains("s3cret"));
        let json = serde_json::to_string(&h).unwrap();
        assert!(json.contains("s3cret"));
        assert!(!json.contains("passphrase"));
        assert!(!json.contains("\"password\":null"));
        h.password = None;
        assert!(!h.has_saved_credentials());
    }

    #[test]
    fn validates_unsafe_fields() {
        let mut h = Host {
            name: "test".into(),
            host: "example.com; rm -rf /".into(),
            ..Default::default()
        };
        assert!(h.validate().is_err());
        h.host = "example.com".into();
        assert!(h.validate().is_ok());
        h.extra_args = "-o ServerAliveInterval=60 '; rm -rf /'".into();
        assert!(h.validate().is_err());
        h.extra_args = "-o ServerAliveInterval=60 -L 8080:localhost:80".into();
        assert!(h.validate().is_ok());
    }

    #[test]
    fn parses_extra_args_with_quotes() {
        let args = parse_extra_args(r#"-o "ProxyCommand=ssh -W %h:%p bastion" -p '2200'"#).unwrap();
        assert_eq!(
            args,
            vec!["-o", "ProxyCommand=ssh -W %h:%p bastion", "-p", "2200"]
        );
        assert!(parse_extra_args("-o 'unclosed").is_err());
    }

    #[test]
    fn ssh_args_includes_jump_and_extra_args() {
        let h = Host {
            name: "prod".into(),
            host: "10.0.0.1".into(),
            user: "root".into(),
            jump: "bastion".into(),
            extra_args: "-o ServerAliveInterval=30".into(),
            ..Default::default()
        };
        assert_eq!(
            h.ssh_args(15).unwrap(),
            vec![
                "-o",
                "ServerAliveInterval=30",
                "-o",
                "ConnectTimeout=15",
                "-J",
                "bastion",
                "root@10.0.0.1"
            ]
        );
    }
}

/// 左侧树形主机面板的节点标识。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TreeKey {
    All,
    Favorites,
    Groups,
    Recent,
    Group(String),
    Ungrouped,
    Host(String),
}
