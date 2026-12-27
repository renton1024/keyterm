use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// 端口转发类型：本地（`-L`）、远程（`-R`）与动态 SOCKS5（`-D`）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ForwardKind {
    #[default]
    Local,
    Remote,
    Dynamic,
}

impl ForwardKind {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Local => "-L",
            Self::Remote => "-R",
            Self::Dynamic => "-D",
        }
    }
}

/// 一条可视化端口转发规则，与 `extra_args` 中的 `-L` / `-R` / `-D` 等价。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct PortForward {
    pub kind: ForwardKind,
    pub bind: String,
    pub listen_port: u16,
    pub target_host: String,
    pub target_port: u16,
}

impl PortForward {
    /// 新建一条带默认本地绑定地址的规则。
    pub fn new(kind: ForwardKind) -> Self {
        Self {
            kind,
            bind: "127.0.0.1".into(),
            ..Self::default()
        }
    }

    /// 生成 OpenSSH 转发参数（不含 `-L` / `-R` / `-D` 标志）。
    pub fn spec(&self) -> String {
        let bind = if self.bind.trim().is_empty() {
            "127.0.0.1"
        } else {
            self.bind.trim()
        };
        match self.kind {
            ForwardKind::Dynamic => format!("{bind}:{}", self.listen_port),
            ForwardKind::Local | ForwardKind::Remote => format!(
                "{bind}:{}:{}:{}",
                self.listen_port,
                self.target_host.trim(),
                self.target_port
            ),
        }
    }

    /// 校验绑定地址、监听端口与目标地址。
    pub fn validate(&self) -> Result<(), String> {
        validate_forward_address(self.bind.trim())?;
        if self.listen_port == 0 {
            return Err(tr!("端口转发监听端口需在 1–65535 之间").into());
        }
        if self.kind != ForwardKind::Dynamic {
            validate_forward_address(self.target_host.trim())?;
            if self.target_port == 0 {
                return Err(tr!("端口转发目标端口需在 1–65535 之间").into());
            }
        }
        Ok(())
    }

    /// 解析 `-L` / `-R` / `-D` 的参数串，供 `~/.ssh/config` 导入与旧配置迁移使用。
    pub fn parse(flag: &str, raw: &str) -> Result<Self, String> {
        let kind = match flag {
            "-L" => ForwardKind::Local,
            "-R" => ForwardKind::Remote,
            "-D" => ForwardKind::Dynamic,
            _ => return Err(tr!("不支持的端口转发类型").into()),
        };
        let spec = raw.trim();
        let (bind, rest) = if let Some(inner) = spec.strip_prefix('[') {
            let Some((host, rest)) = inner.split_once("]:") else {
                return Err(tr!("端口转发格式无效").into());
            };
            (host.to_string(), rest)
        } else if let Some((first, tail)) = spec.split_once(':')
            && first.parse::<u16>().is_err()
        {
            (first.to_string(), tail)
        } else {
            ("127.0.0.1".to_string(), spec)
        };
        let (listen_port, target_host, target_port) = if kind == ForwardKind::Dynamic {
            let port = rest.parse::<u16>().map_err(|_| tr!("端口转发格式无效"))?;
            (port, String::new(), 0)
        } else {
            let (left, port_str) = rest
                .rsplit_once(':')
                .ok_or_else(|| tr!("端口转发格式无效"))?;
            let port = port_str
                .parse::<u16>()
                .map_err(|_| tr!("端口转发格式无效"))?;
            let (listen_str, host) = left
                .split_once(':')
                .ok_or_else(|| tr!("端口转发格式无效"))?;
            let listen = listen_str
                .parse::<u16>()
                .map_err(|_| tr!("端口转发格式无效"))?;
            (listen, host.to_string(), port)
        };
        let forward = Self {
            kind,
            bind,
            listen_port,
            target_host: if kind == ForwardKind::Dynamic {
                String::new()
            } else {
                target_host
            },
            target_port,
        };
        forward.validate()?;
        Ok(forward)
    }
}

fn validate_forward_address(addr: &str) -> Result<(), String> {
    if addr.is_empty()
        || !addr
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']' | '_'))
    {
        return Err(tr!("端口转发地址包含非法字符").into());
    }
    Ok(())
}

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
    /// 额外 ssh 参数（如 `-o ServerAliveInterval=60`）。
    pub extra_args: String,
    /// 可视化端口转发规则，对应 `-L` / `-R` / `-D`。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forwards: Vec<PortForward>,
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
            forwards: Vec::new(),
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
        for forward in &self.forwards {
            forward.validate()?;
        }
        Ok(())
    }

    /// 端口转发规则的多行可读描述，供详情卡片展示。
    pub fn describe_forwards(&self) -> String {
        self.forwards
            .iter()
            .map(|f| format!("{} {}", f.kind.flag(), f.spec()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 将可视化端口转发规则展开为 OpenSSH 参数对。
    pub fn forward_args(&self) -> Vec<String> {
        let mut args = Vec::with_capacity(self.forwards.len() * 2);
        for forward in &self.forwards {
            args.push(forward.kind.flag().to_string());
            args.push(forward.spec());
        }
        args
    }

    /// 构造 ssh 命令参数（不含密码）。
    /// 用户的额外参数放在最前面，便于覆盖默认 `-o ConnectTimeout`。
    pub fn ssh_args(&self, timeout_secs: u64) -> Result<Vec<String>, String> {
        self.validate()?;
        let mut args = parse_extra_args(&self.extra_args)?;
        args.extend(self.forward_args());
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

/// 从旧版 `extra_args` 中提取 `-L` / `-R` / `-D` 规则，便于在可视化编辑器中修改。
/// 无法解析的转发参数会原样保留在 `extra_args` 中，避免破坏自定义配置。
pub fn extract_forwards(extra_args: &mut String) -> Vec<PortForward> {
    let Ok(args) = parse_extra_args(extra_args) else {
        return Vec::new();
    };
    let mut forwards = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let (flag, inline, paired) = if matches!(arg.as_str(), "-L" | "-R" | "-D") {
            i += 1;
            let Some(value) = args.get(i) else {
                kept.push(arg.clone());
                break;
            };
            (arg.as_str(), value.as_str(), true)
        } else if (arg.starts_with("-L") || arg.starts_with("-R") || arg.starts_with("-D"))
            && arg.len() > 2
        {
            (&arg[..2], &arg[2..], false)
        } else {
            (arg.as_str(), "", false)
        };
        if matches!(flag, "-L" | "-R" | "-D")
            && let Ok(forward) = PortForward::parse(flag, inline)
        {
            forwards.push(forward);
        } else {
            kept.push(arg.clone());
            if paired {
                kept.push(inline.to_string());
            }
        }
        i += 1;
    }
    *extra_args = kept
        .iter()
        .map(|a| posix_arg(a))
        .collect::<Vec<_>>()
        .join(" ");
    forwards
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

/// 在系统默认浏览器中打开 OSC 8 终端超链接（仅允许安全协议）。
pub fn open_uri(uri: &str) -> Result<(), String> {
    let lower = uri.trim().to_ascii_lowercase();
    if !lower.starts_with("https://")
        && !lower.starts_with("http://")
        && !lower.starts_with("mailto:")
    {
        return Err(crate::tr!("不支持的链接协议").into());
    }
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(uri);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", uri]);
        c
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(uri);
        c
    };
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| crate::tfn!("打开链接失败：{err}", err => err))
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
    fn port_forwards_serialize_and_build_ssh_args() {
        let mut h = Host {
            name: "gw".into(),
            host: "10.0.0.1".into(),
            forwards: vec![
                PortForward {
                    kind: ForwardKind::Local,
                    bind: "127.0.0.1".into(),
                    listen_port: 8080,
                    target_host: "localhost".into(),
                    target_port: 80,
                },
                PortForward {
                    kind: ForwardKind::Remote,
                    bind: "0.0.0.0".into(),
                    listen_port: 9000,
                    target_host: "127.0.0.1".into(),
                    target_port: 3000,
                },
                PortForward {
                    kind: ForwardKind::Dynamic,
                    bind: "127.0.0.1".into(),
                    listen_port: 1080,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert!(h.validate().is_ok());
        assert_eq!(
            h.display_command(10),
            "ssh -L 127.0.0.1:8080:localhost:80 -R 0.0.0.0:9000:127.0.0.1:3000 -D 127.0.0.1:1080 -o ConnectTimeout=10 10.0.0.1"
        );
        let json = serde_json::to_string(&h).unwrap();
        let restored: Host = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.forwards, h.forwards);

        h.forwards[0].listen_port = 0;
        assert!(h.validate().is_err());
        h.forwards[0].listen_port = 8080;
        h.forwards[0].target_host = "bad;host".into();
        assert!(h.validate().is_err());
    }

    #[test]
    fn parses_and_extracts_legacy_forward_args() {
        let local = PortForward::parse("-L", "127.0.0.1:8080:localhost:80").unwrap();
        assert_eq!(local.kind, ForwardKind::Local);
        assert_eq!(local.spec(), "127.0.0.1:8080:localhost:80");
        let omitted_bind = PortForward::parse("-L", "8080:localhost:80").unwrap();
        assert_eq!(omitted_bind.bind, "127.0.0.1");
        let dynamic = PortForward::parse("-D", "1080").unwrap();
        assert_eq!(dynamic.kind, ForwardKind::Dynamic);
        assert_eq!(dynamic.spec(), "127.0.0.1:1080");
        assert!(PortForward::parse("-L", "8080:localhost").is_err());

        let mut extra = "-o ServerAliveInterval=60 -L 8080:localhost:80 -D 1080".into();
        let forwards = extract_forwards(&mut extra);
        assert_eq!(forwards.len(), 2);
        assert_eq!(extra, "-o ServerAliveInterval=60");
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
