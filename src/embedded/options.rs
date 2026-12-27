//! 内置 SSH 客户端的连接选项解析。
//!
//! 将主机配置（`jump`、`extra_args` 与基础字段）解析为结构化选项，
//! 使内置模式与系统终端模式对跳板机、端口转发和常用 `-o` 参数保持一致。

use std::time::Duration;

use crate::model::{Host, expand_home, parse_extra_args};

/// 一跳跳板机。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpSpec {
    pub user: String,
    pub host: String,
    pub port: u16,
}

/// 本地（`-L`）或远程（`-R`）端口转发。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardSpec {
    pub bind: String,
    pub listen_port: u16,
    pub target_host: String,
    pub target_port: u16,
}

/// 动态端口转发（`-D`，SOCKS5）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicForwardSpec {
    pub bind: String,
    pub listen_port: u16,
}

/// 内置客户端本次连接实际使用的全部选项。
#[derive(Debug, Clone)]
pub struct SshOptions {
    pub user: String,
    pub host: String,
    pub port: u16,
    pub identity: String,
    pub connect_timeout: u64,
    pub keepalive_interval: Option<Duration>,
    pub keepalive_max: usize,
    pub jumps: Vec<JumpSpec>,
    pub local_forwards: Vec<ForwardSpec>,
    pub remote_forwards: Vec<ForwardSpec>,
    pub dynamic_forwards: Vec<DynamicForwardSpec>,
    /// 已解析但内置模式未生效的非致命选项提示。
    pub warnings: Vec<String>,
}

impl SshOptions {
    pub fn resolve(host: &Host, default_timeout: u64) -> Result<Self, String> {
        host.validate()?;
        let mut opts = Self {
            user: host.user.trim().to_string(),
            host: host.host.trim().to_string(),
            port: host.port,
            identity: expand_home(host.identity.trim()),
            connect_timeout: default_timeout.max(1),
            keepalive_interval: Some(Duration::from_secs(30)),
            keepalive_max: 3,
            jumps: Vec::new(),
            local_forwards: Vec::new(),
            remote_forwards: Vec::new(),
            dynamic_forwards: Vec::new(),
            warnings: Vec::new(),
        };
        opts.add_jumps(host.jump.trim())?;

        let mut args = parse_extra_args(&host.extra_args)?;
        args.extend(host.forward_args());
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            let (flag, inline) = match arg {
                "-L" | "-R" | "-D" | "-J" | "-o" | "-p" | "-i" | "-l" | "-b" | "-c" | "-E"
                | "-F" | "-m" | "-S" | "-W" | "-B" => {
                    i += 1;
                    let value = args
                        .get(i)
                        .ok_or_else(|| tfn!("额外 SSH 参数缺少 {arg} 的值", arg => arg))?;
                    (arg, value.as_str())
                }
                _ if arg.starts_with("-L")
                    || arg.starts_with("-R")
                    || arg.starts_with("-D")
                    || arg.starts_with("-J")
                    || arg.starts_with("-o")
                    || arg.starts_with("-p")
                    || arg.starts_with("-i")
                    || arg.starts_with("-l") =>
                {
                    (arg.split_at(2).0, arg.split_at(2).1)
                }
                _ => (arg, ""),
            };

            match flag {
                "-L" => opts
                    .local_forwards
                    .push(parse_forward(inline, false).map_err(
                        |e| tfn!("本地端口转发 -L {spec} 无效：{e}", spec => inline, e => e),
                    )?),
                "-R" => opts
                    .remote_forwards
                    .push(parse_forward(inline, true).map_err(
                        |e| tfn!("远程端口转发 -R {spec} 无效：{e}", spec => inline, e => e),
                    )?),
                "-D" => opts.dynamic_forwards.push(parse_dynamic(inline).map_err(
                    |e| tfn!("动态端口转发 -D {spec} 无效：{e}", spec => inline, e => e),
                )?),
                "-J" => opts.add_jumps(inline)?,
                "-o" => opts.apply_option(inline)?,
                "-p" => {
                    opts.port = parse_port(inline).map_err(
                        |e| tfn!("额外参数 -p {value} 无效：{e}", value => inline, e => e),
                    )?;
                }
                "-i" => {
                    if inline.is_empty() {
                        return Err(tr!("额外参数 -i 缺少私钥路径").into());
                    }
                    opts.identity = expand_home(inline);
                }
                "-l" => {
                    validate_user(inline)?;
                    opts.user = inline.to_string();
                }
                "-v" | "-vv" | "-vvv" | "-q" | "-N" | "-T" | "-f" | "-4" | "-6" | "-C" => {
                    opts.warnings.push(tfn!(
                        "内置 SSH 忽略选项 {arg}（仅影响系统终端模式）",
                        arg => arg
                    ));
                }
                "-A" | "-a" | "-X" | "-x" | "-Y" | "-y" | "-b" | "-c" | "-E" | "-F" | "-m"
                | "-S" | "-W" | "-B" | "-M" | "-s" | "-t" | "-tt" | "-O" => {
                    return Err(tfn!(
                        "内置 SSH 不支持选项 {arg}，请切换到系统终端模式",
                        arg => arg
                    ));
                }
                _ => {
                    return Err(tfn!(
                        "额外 SSH 参数无法识别：{arg}（目标地址请填写在主机地址字段）",
                        arg => arg
                    ));
                }
            }
            i += 1;
        }
        Ok(opts)
    }

    fn add_jumps(&mut self, spec: &str) -> Result<(), String> {
        for part in spec.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            self.jumps.push(parse_jump(part)?);
        }
        Ok(())
    }

    fn apply_option(&mut self, option: &str) -> Result<(), String> {
        let Some((key, value)) = option.split_once('=') else {
            return Err(tfn!("-o 选项应为 Key=Value 形式：{option}", option => option));
        };
        let key = key.trim();
        let value = value.trim();
        match key.to_ascii_lowercase().as_str() {
            "serveraliveinterval" => {
                let secs: u64 = value.parse().map_err(
                    |_| tfn!("ServerAliveInterval 需为非负整数：{value}", value => value),
                )?;
                self.keepalive_interval = (secs > 0).then_some(Duration::from_secs(secs));
            }
            "serveralivecountmax" => {
                let count: usize = value.parse().map_err(
                    |_| tfn!("ServerAliveCountMax 需为非负整数：{value}", value => value),
                )?;
                self.keepalive_max = count;
            }
            "connecttimeout" => {
                let secs: u64 = value
                    .parse()
                    .map_err(|_| tfn!("ConnectTimeout 需为非负整数：{value}", value => value))?;
                self.connect_timeout = secs.max(1);
            }
            "identityfile" => {
                if !value.is_empty() {
                    self.identity = expand_home(value);
                }
            }
            "user" => {
                validate_user(value)?;
                self.user = value.to_string();
            }
            "hostname" => {
                validate_hostname(value)?;
                self.host = value.to_string();
            }
            "port" => {
                self.port = parse_port(value)
                    .map_err(|e| tfn!("-o Port={value} 无效：{e}", value => value, e => e))?;
            }
            "proxyjump" => self.add_jumps(value)?,
            "localforward" => self.local_forwards.push(
                parse_forward(value, false)
                    .map_err(|e| tfn!("LocalForward {value} 无效：{e}", value => value, e => e))?,
            ),
            "remoteforward" => self
                .remote_forwards
                .push(parse_forward(value, true).map_err(
                    |e| tfn!("RemoteForward {value} 无效：{e}", value => value, e => e),
                )?),
            "dynamicforward" => {
                self.dynamic_forwards.push(parse_dynamic(value).map_err(
                    |e| tfn!("DynamicForward {value} 无效：{e}", value => value, e => e),
                )?)
            }
            "stricthostkeychecking" => {
                if !matches!(value, "ask" | "yes" | "accept-new") {
                    return Err(tfn!(
                        "内置 SSH 不支持 -o StrictHostKeyChecking={value}，仍会校验 known_hosts",
                        value => value
                    ));
                }
            }
            "proxycommand" | "proxyusefdpass" | "userknownhostsfile" | "forwardagent"
            | "forwardx11" | "controlmaster" | "controlpath" | "controlpersist" => {
                return Err(tfn!(
                    "内置 SSH 不支持 -o {key}={value}，请切换到系统终端模式",
                    key => key, value => value
                ));
            }
            _ => {
                self.warnings.push(tfn!(
                    "内置 SSH 忽略 -o {key}={value}",
                    key => key, value => value
                ));
            }
        }
        Ok(())
    }
}

fn validate_user(user: &str) -> Result<(), String> {
    if user.is_empty()
        || !user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '$'))
    {
        return Err(tfn!("用户名包含非法字符：{user}", user => user));
    }
    Ok(())
}

fn validate_hostname(host: &str) -> Result<(), String> {
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']' | '_'))
    {
        return Err(tfn!("主机地址包含非法字符：{host}", host => host));
    }
    Ok(())
}

fn parse_port(value: &str) -> Result<u16, String> {
    let port: u16 = value
        .parse()
        .map_err(|_| tfn!("端口需在 1–65535 之间：{value}", value => value))?;
    if port == 0 {
        return Err(tr!("端口需在 1–65535 之间").into());
    }
    Ok(port)
}

/// 解析 `[user@]host[:port]`，支持 IPv6 方括号。
pub fn parse_jump(spec: &str) -> Result<JumpSpec, String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Err(tr!("跳板机地址不能为空").into());
    }
    let (user, rest) = match spec.rsplit_once('@') {
        Some((u, h)) => {
            validate_user(u)?;
            (u.to_string(), h)
        }
        None => (String::new(), spec),
    };
    let (host, port) = if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
    {
        validate_hostname(inner)?;
        (inner.to_string(), 22)
    } else if let Some(inner) = rest.strip_prefix('[')
        && let Some((addr, port_str)) = inner.rsplit_once("]:")
    {
        validate_hostname(addr)?;
        (addr.to_string(), parse_port(port_str)?)
    } else if rest.starts_with('[') {
        return Err(tfn!("跳板机地址格式无效：{spec}", spec => spec));
    } else if let Some((h, port_str)) = rest.rsplit_once(':') {
        validate_hostname(h)?;
        (h.to_string(), parse_port(port_str)?)
    } else {
        validate_hostname(rest)?;
        (rest.to_string(), 22)
    };
    Ok(JumpSpec { user, host, port })
}

/// 解析 `[bind_address:]listen_port:target_host:target_port`。
fn parse_forward(spec: &str, remote: bool) -> Result<ForwardSpec, String> {
    let spec = spec.trim();
    let (left, target_port) = spec
        .rsplit_once(':')
        .ok_or_else(|| tr!("端口转发格式应为 [绑定地址:]监听端口:目标主机:目标端口"))?;
    let target_port: u16 = target_port
        .parse()
        .map_err(|_| tr!("端口转发中的目标端口无效"))?;
    if target_port == 0 {
        return Err(tr!("端口转发中的目标端口无效").into());
    }

    let (bind, listen_port, target_host) = if let Some(rest) = left.strip_prefix('[') {
        let (bind, rest) = rest
            .split_once(']')
            .ok_or_else(|| tr!("端口转发中的 IPv6 绑定地址缺少右方括号"))?;
        let rest = rest
            .strip_prefix(':')
            .ok_or_else(|| tr!("端口转发格式无效"))?;
        let (port, target_host) = rest
            .split_once(':')
            .ok_or_else(|| tr!("端口转发格式应为 [绑定地址:]监听端口:目标主机:目标端口"))?;
        (bind.to_string(), port, target_host.to_string())
    } else {
        let parts: Vec<&str> = left.split(':').collect();
        match parts.as_slice() {
            [port, target_host] => (
                if remote { "localhost" } else { "127.0.0.1" }.to_string(),
                *port,
                (*target_host).to_string(),
            ),
            [bind, port, target_host] => ((*bind).to_string(), *port, (*target_host).to_string()),
            _ => return Err(tr!("端口转发格式应为 [绑定地址:]监听端口:目标主机:目标端口").into()),
        }
    };

    let listen_port: u16 = if remote && listen_port == "0" {
        0
    } else {
        listen_port
            .parse()
            .map_err(|_| tr!("端口转发中的监听端口无效"))?
    };
    let target_host = target_host.trim_matches(|c| c == '[' || c == ']');
    if bind.is_empty() || target_host.is_empty() {
        return Err(tr!("端口转发格式应为 [绑定地址:]监听端口:目标主机:目标端口").into());
    }
    Ok(ForwardSpec {
        bind: normalize_bind(&bind),
        listen_port,
        target_host: target_host.to_string(),
        target_port,
    })
}

/// 解析 `[bind_address:]listen_port`。
fn parse_dynamic(spec: &str) -> Result<DynamicForwardSpec, String> {
    let spec = spec.trim();
    let (bind, port) = if let Some(rest) = spec.strip_prefix('[') {
        let (bind, rest) = rest
            .split_once(']')
            .ok_or_else(|| tr!("动态端口转发中的 IPv6 绑定地址缺少右方括号"))?;
        let port = rest
            .strip_prefix(':')
            .ok_or_else(|| tr!("动态端口转发格式无效"))?;
        (bind.to_string(), port)
    } else if let Some((bind, port)) = spec.rsplit_once(':') {
        (bind.to_string(), port)
    } else {
        ("127.0.0.1".to_string(), spec)
    };
    let listen_port: u16 = port
        .parse()
        .map_err(|_| tr!("动态端口转发中的监听端口无效"))?;
    if bind.is_empty() || listen_port == 0 {
        return Err(tr!("动态端口转发格式应为 [绑定地址:]监听端口").into());
    }
    Ok(DynamicForwardSpec {
        bind: normalize_bind(&bind),
        listen_port,
    })
}

fn normalize_bind(bind: &str) -> String {
    match bind {
        "*" => "0.0.0.0".into(),
        "localhost" => "127.0.0.1".into(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(extra_args: &str) -> Host {
        Host {
            name: "demo".into(),
            host: "10.0.0.2".into(),
            port: 22,
            user: "ops".into(),
            extra_args: extra_args.into(),
            ..Default::default()
        }
    }

    #[test]
    fn parses_defaults_and_forwards() {
        let mut h = host(
            "-o ServerAliveInterval=15 -L 8080:127.0.0.1:80 -R 0.0.0.0:9000:localhost:3000 -D 1080",
        );
        h.jump = "bastion.example.com:2222".into();
        let opts = SshOptions::resolve(&h, 10).unwrap();
        assert_eq!(opts.user, "ops");
        assert_eq!(opts.host, "10.0.0.2");
        assert_eq!(opts.port, 22);
        assert_eq!(opts.connect_timeout, 10);
        assert_eq!(opts.keepalive_interval, Some(Duration::from_secs(15)));
        assert_eq!(
            opts.jumps,
            vec![JumpSpec {
                user: String::new(),
                host: "bastion.example.com".into(),
                port: 2222
            }]
        );
        assert_eq!(
            opts.local_forwards,
            vec![ForwardSpec {
                bind: "127.0.0.1".into(),
                listen_port: 8080,
                target_host: "127.0.0.1".into(),
                target_port: 80
            }]
        );
        assert_eq!(
            opts.remote_forwards,
            vec![ForwardSpec {
                bind: "0.0.0.0".into(),
                listen_port: 9000,
                target_host: "localhost".into(),
                target_port: 3000
            }]
        );
        assert_eq!(
            opts.dynamic_forwards,
            vec![DynamicForwardSpec {
                bind: "127.0.0.1".into(),
                listen_port: 1080
            }]
        );
    }

    #[test]
    fn resolves_structured_forwards() {
        use crate::model::{ForwardKind, PortForward};

        let mut h = host("-o ServerAliveInterval=20");
        h.forwards = vec![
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
        ];
        let opts = SshOptions::resolve(&h, 10).unwrap();
        assert_eq!(opts.local_forwards.len(), 1);
        assert_eq!(opts.local_forwards[0].listen_port, 8080);
        assert_eq!(opts.remote_forwards.len(), 1);
        assert_eq!(opts.remote_forwards[0].target_port, 3000);
        assert_eq!(opts.dynamic_forwards.len(), 1);
        assert_eq!(opts.dynamic_forwards[0].listen_port, 1080);
        assert_eq!(opts.keepalive_interval, Some(Duration::from_secs(20)));
    }

    #[test]
    fn parses_inline_and_ipv6_specs() {
        let h = host(
            "-L[::1]:8080:[::1]:80 -D[::1]:1080 -Jalice@[::1]:2222,bob@jump2 -p2200 -i~/keys/id_ed25519 -p 2201",
        );
        let opts = SshOptions::resolve(&h, 8).unwrap();
        assert_eq!(opts.port, 2201);
        assert_eq!(opts.identity, expand_home("~/keys/id_ed25519"));
        assert_eq!(opts.jumps.len(), 2);
        assert_eq!(opts.jumps[0].user, "alice");
        assert_eq!(opts.jumps[0].host, "::1");
        assert_eq!(opts.jumps[0].port, 2222);
        assert_eq!(opts.jumps[1].host, "jump2");
        assert_eq!(opts.local_forwards[0].bind, "::1");
        assert_eq!(opts.local_forwards[0].target_host, "::1");
        assert_eq!(opts.dynamic_forwards[0].bind, "::1");
    }

    #[test]
    fn rejects_unsupported_options_instead_of_silently_ignoring() {
        for extra in [
            "-o ProxyCommand=nc %h %p",
            "-X",
            "-A",
            "-o ForwardAgent=yes",
            "-o StrictHostKeyChecking=no",
            "-o UserKnownHostsFile=/dev/null",
            "-W 127.0.0.1:22",
            "-L invalid",
            "-D 0",
            "-J bad!host",
            "-p 0",
            "user@other-host",
        ] {
            assert!(
                SshOptions::resolve(&host(extra), 10).is_err(),
                "must reject {extra}"
            );
        }
    }

    #[test]
    fn warns_on_harmless_flags() {
        let opts = SshOptions::resolve(&host("-v -N -C -o Compression=yes"), 10).unwrap();
        assert_eq!(opts.warnings.len(), 4);
    }
}
