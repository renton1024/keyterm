//! 基于 `ssh2-config` 解析 OpenSSH `~/.ssh/config`，支持 Include / Match / 首次匹配规则。

use std::io::BufReader;
use std::path::{Path, PathBuf};

use ssh2_config::{ForwardDestination, ForwardListen, HostParams, ParseRule, SshConfig};

use crate::model::{ForwardKind, Host, PortForward, expand_home, new_id};

/// 用户主目录下的 `~/.ssh/config`。
pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| PathBuf::from(home).join(".ssh").join("config"))
}

/// 读取并解析 `~/.ssh/config`，返回 (可导入主机, 跳过数量)。
pub fn load_from_home() -> Result<(Vec<Host>, usize), String> {
    let path = default_path().ok_or_else(|| tr!("未找到用户主目录").to_string())?;
    if !path.exists() {
        return Err(tf!("未找到 {}，无需导入", path.display()));
    }
    load_from(&path)
}

/// 从指定 OpenSSH 配置文件读取并解析主机，正确处理 `Include`、`Match` 与默认段。
pub fn load_from(path: &Path) -> Result<(Vec<Host>, usize), String> {
    let file = std::fs::File::open(path)
        .map_err(|e| tfn!("读取 {} 失败: {e}", e => e ; path.display()))?;
    let mut reader = BufReader::new(file);
    let ssh_config = SshConfig::default()
        .parse(&mut reader, ParseRule::ALLOW_UNKNOWN_FIELDS)
        .map_err(|e| tfn!("解析 {} 失败: {e}", e => e ; path.display()))?;
    Ok(from_ssh_config(&ssh_config))
}

/// 解析内存中的 OpenSSH 配置文本（供测试使用）。
#[cfg(test)]
fn parse(text: &str) -> (Vec<Host>, usize) {
    let mut reader = BufReader::new(text.as_bytes());
    match SshConfig::default().parse(&mut reader, ParseRule::ALLOW_UNKNOWN_FIELDS) {
        Ok(cfg) => from_ssh_config(&cfg),
        Err(_) => (Vec::new(), 1),
    }
}

/// 将 `ssh2-config` 的解析结果转换为启动器主机列表。
///
/// `SshConfig::query` 会按 OpenSSH 的规则合并全局默认、`Host` 块、`Match` 块与
/// `Include` 引入的文件（同一字段首次获得的值生效），因此这里只需枚举 `Host`
/// 块中的具体别名，再逐个别名查询最终生效参数。
fn from_ssh_config(ssh_config: &SshConfig) -> (Vec<Host>, usize) {
    let mut aliases = Vec::new();
    let mut skipped = 0usize;
    for host_block in ssh_config.get_hosts() {
        if host_block.criteria.is_some() {
            continue;
        }
        for clause in &host_block.pattern {
            if clause.pattern == "*" {
                // ssh2-config 会把全局默认段表示为一个 `Host *` 块，不应计入跳过项。
                continue;
            }
            if clause.negated
                || clause.pattern.contains('*')
                || clause.pattern.contains('?')
                || clause.pattern.contains('!')
            {
                skipped += 1;
                continue;
            }
            let alias = clause.pattern.trim();
            if !alias.is_empty() && !aliases.iter().any(|a: &String| a == alias) {
                aliases.push(alias.to_string());
            }
        }
    }

    let mut hosts = Vec::new();
    for alias in aliases {
        let params = ssh_config.query(&alias);
        match into_host(&alias, &params) {
            Some(host) => hosts.push(host),
            None => skipped += 1,
        }
    }
    (hosts, skipped)
}

fn into_host(alias: &str, params: &HostParams) -> Option<Host> {
    let mut forwards = Vec::new();
    if let Some(forward) = params.local_forward.first()
        && let Some(rule) = from_ssh2_forward(
            ForwardKind::Local,
            &forward.listen,
            Some(&forward.destination),
        )
    {
        forwards.push(rule);
    }
    if let Some(forward) = params.remote_forward.first()
        && let Some(rule) = from_ssh2_forward(
            ForwardKind::Remote,
            &forward.listen,
            forward.destination.as_ref(),
        )
    {
        forwards.push(rule);
    }
    if let Some(listen) = params.dynamic_forward.first()
        && let Some(rule) = from_ssh2_forward(ForwardKind::Dynamic, listen, None)
    {
        forwards.push(rule);
    }
    let jump = params
        .proxy_jump
        .as_ref()
        .and_then(|jumps| jumps.first())
        .cloned()
        .unwrap_or_default();
    let identity = params
        .identity_file
        .as_ref()
        .and_then(|files| files.first())
        .map(|p| expand_home(&p.display().to_string()))
        .unwrap_or_default();
    let certificate = params
        .certificate_file
        .as_ref()
        .and_then(|files| files.first())
        .map(|p| expand_home(&p.display().to_string()));
    let mut extra = Vec::new();
    let mut note = tr!("从 OpenSSH config 导入").to_string();
    if let Some(cert) = certificate {
        note.push_str(&tf!(" · 证书 {}", cert));
    }
    if let Some(timeout) = params.connect_timeout {
        let secs = timeout.as_secs();
        if secs > 0 {
            extra.push(format!("-o ConnectTimeout={secs}"));
        }
    }
    if matches!(
        params.forward_agent,
        Some(ssh2_config::ForwardAgent::Yes | ssh2_config::ForwardAgent::Socket(_))
    ) {
        extra.push("-A".into());
    }
    if params.forward_x11.unwrap_or(false) {
        extra.push("-X".into());
    }

    let extra_args = extra.join(" ");
    let host = Host {
        id: new_id(),
        name: alias.to_string(),
        host: params
            .host_name
            .clone()
            .unwrap_or_else(|| alias.to_string()),
        port: params.port.unwrap_or(22),
        user: params.user.clone().unwrap_or_default(),
        identity,
        jump,
        extra_args,
        forwards,
        group: "SSH Config".into(),
        note,
        ..Default::default()
    };
    host.validate().ok()?;
    Some(host)
}

/// 将 `ssh2-config` 的强类型转发指令转换为可视化端口转发规则。
fn from_ssh2_forward(
    kind: ForwardKind,
    listen: &ForwardListen,
    dest: Option<&ForwardDestination>,
) -> Option<PortForward> {
    let (bind, listen_port) = match listen {
        ForwardListen::Port(port) => ("127.0.0.1".to_string(), *port),
        ForwardListen::Host { host, port } => (
            if host.is_empty() {
                "127.0.0.1".to_string()
            } else {
                host.clone()
            },
            *port,
        ),
        ForwardListen::UnixSocket(_) => return None,
    };
    let (target_host, target_port) = match kind {
        ForwardKind::Dynamic => (String::new(), 0),
        _ => match dest {
            Some(ForwardDestination::Host { host, port }) => (host.clone(), *port),
            _ => return None,
        },
    };
    Some(PortForward {
        kind,
        bind,
        listen_port,
        target_host,
        target_port,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_ssh_config() {
        let text = r#"
# 全局默认
Port 2200
User ops

Host prod bastion
  HostName prod.example.com
  IdentityFile ~/.ssh/id_prod
  ProxyJump jump.example.com

Host *.internal
  HostName ignored.example.com

Host dev
  HostName 10.0.0.9
  Port 22
"#;
        let (hosts, skipped) = parse(text);
        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0].name, "prod");
        assert_eq!(hosts[0].host, "prod.example.com");
        assert_eq!(hosts[0].port, 2200);
        assert_eq!(hosts[0].user, "ops");
        assert_eq!(hosts[0].jump, "jump.example.com");
        assert_eq!(hosts[0].group, "SSH Config");
        // OpenSSH 规则：全局段（首现）的 Port 2200 优先于后续 Host dev 中的 Port 22。
        assert_eq!(hosts[2].host, "10.0.0.9");
        assert_eq!(hosts[2].port, 2200);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn respects_first_match_with_trailing_defaults() {
        let text = r#"
Host dev
  HostName 10.0.0.9
  Port 22

Host *
  Port 2200
  User ops
"#;
        let (hosts, _) = parse(text);
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].port, 22);
        assert_eq!(hosts[0].user, "ops");
    }

    #[test]
    fn parses_match_and_forwards() {
        let text = r#"
Host gateway
  HostName gw.example.com
  User admin
  LocalForward 8080 127.0.0.1:80

Match host app.example.com
  Port 2222
  IdentityFile ~/.ssh/id_app
"#;
        let (hosts, _) = parse(text);
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "gateway");
        assert_eq!(hosts[0].forwards.len(), 1);
        assert_eq!(hosts[0].forwards[0].listen_port, 8080);
        assert_eq!(hosts[0].forwards[0].target_host, "127.0.0.1");
        assert_eq!(hosts[0].forwards[0].target_port, 80);
    }
}
