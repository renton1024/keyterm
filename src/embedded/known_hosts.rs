//! OpenSSH `known_hosts` 主机密钥校验与写回。
//!
//! 支持：普通主机名、通配符、`[host]:port`、哈希主机名 `|1|salt|hash`、
//! 取反模式 `!pattern`、`@revoked`、`@cert-authority` 以及 SHA256 指纹展示。

use std::path::PathBuf;

use hmac::{Hmac, Mac};
use russh::keys::PublicKeyOrCertificate;
use russh::keys::ssh_key::{
    HashAlg,
    known_hosts::{Entry, HostPatterns, KnownHosts, Marker},
};
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

#[derive(Debug, Clone)]
pub struct HostKeyInfo {
    /// `SHA256:...` 指纹
    pub fingerprint: String,
    /// 密钥算法，如 `ssh-ed25519`
    pub key_type: String,
    /// 可直接追加到 known_hosts 的整行
    pub entry_line: String,
}

#[derive(Debug, Clone)]
pub enum HostKeyStatus {
    Trusted,
    Unknown(HostKeyInfo),
    Changed {
        info: HostKeyInfo,
        previous_fingerprint: String,
    },
    Revoked(HostKeyInfo),
}

/// 校验服务器主机密钥；返回是否需要用户确认。
pub fn check(host: &str, port: u16, user: &str, key: &PublicKeyOrCertificate) -> HostKeyStatus {
    let public = key.public_key();
    let fingerprint = public.fingerprint(HashAlg::Sha256).to_string();
    let key_type = public.algorithm().as_str().to_string();
    let info = HostKeyInfo {
        fingerprint: fingerprint.clone(),
        key_type: key_type.clone(),
        entry_line: format!(
            "{} {}",
            host_pattern(host, port),
            public.to_openssh().unwrap_or_default()
        ),
    };

    let Ok(text) = std::fs::read_to_string(path()) else {
        return HostKeyStatus::Unknown(info);
    };

    let mut trusted = false;
    let mut previous = None;
    let mut ca_fingerprints = Vec::new();

    for entry in KnownHosts::new(&text).flatten() {
        if !entry_matches(&entry, host, port) {
            continue;
        }
        match entry.marker() {
            Some(Marker::Revoked) => {
                if entry.public_key().key_data() == public.key_data() {
                    return HostKeyStatus::Revoked(info);
                }
            }
            Some(Marker::CertAuthority) => {
                ca_fingerprints.push(entry.public_key().fingerprint(HashAlg::Sha256));
            }
            None => {
                if entry.public_key().key_data() == public.key_data() {
                    trusted = true;
                } else if previous.is_none() {
                    previous = Some(entry.public_key().fingerprint(HashAlg::Sha256).to_string());
                }
            }
        }
    }

    if let Some(cert) = key.certificate() {
        if !ca_fingerprints.is_empty()
            && cert.validate(ca_fingerprints.iter()).is_ok()
            && (cert.valid_principals().is_empty()
                || cert.valid_principals().iter().any(|p| p == user))
        {
            return HostKeyStatus::Trusted;
        }
        return HostKeyStatus::Unknown(info);
    }

    if trusted {
        HostKeyStatus::Trusted
    } else if let Some(previous_fingerprint) = previous {
        HostKeyStatus::Changed {
            info,
            previous_fingerprint,
        }
    } else {
        HostKeyStatus::Unknown(info)
    }
}

/// 将用户确认过的主机密钥写入 `~/.ssh/known_hosts`。
/// `replace_existing` 为 true 时先删除该主机旧的普通条目（用于密钥变更后的重新信任）。
pub fn trust(
    host: &str,
    port: u16,
    info: &HostKeyInfo,
    replace_existing: bool,
) -> Result<(), String> {
    let path = path();
    let dir = path
        .parent()
        .ok_or_else(|| tr!("无法确定 known_hosts 所在目录").to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| tfn!("创建 {} 失败: {e}", e => e ; dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }

    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .map(|line| {
            if replace_existing && is_plain_host_entry(line, host, port) {
                String::new()
            } else {
                line.to_string()
            }
        })
        .filter(|line| !line.is_empty())
        .collect();

    if !lines.iter().any(|line| line == &info.entry_line) {
        lines.push(info.entry_line.clone());
    }
    let mut content = lines.join("\n");
    content.push('\n');

    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content).map_err(|e| tfn!("写入 {} 失败: {e}", e => e ; tmp.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, &path).map_err(|e| tfn!("更新 {} 失败: {e}", e => e ; path.display()))?;
    Ok(())
}

fn is_plain_host_entry(line: &str, host: &str, port: u16) -> bool {
    let Ok(entry) = line.parse::<Entry>() else {
        return false;
    };
    entry.marker().is_none()
        && matches!(
            entry.host_patterns(),
            HostPatterns::Patterns(_) | HostPatterns::HashedName { .. }
        )
        && entry_matches(&entry, host, port)
}

fn entry_matches(entry: &Entry, host: &str, port: u16) -> bool {
    match entry.host_patterns() {
        HostPatterns::Patterns(patterns) => {
            let mut negated = false;
            let mut positive = false;
            for raw in patterns {
                if let Some(pattern) = raw.strip_prefix('!') {
                    if pattern_matches(pattern, host, port) {
                        negated = true;
                    }
                } else if pattern_matches(raw, host, port) {
                    positive = true;
                }
            }
            positive && !negated
        }
        HostPatterns::HashedName { salt, hash } => {
            HmacSha1::new_from_slice(salt).is_ok_and(|mut mac| {
                mac.update(host_pattern(host, port).as_bytes());
                mac.verify_slice(hash).is_ok()
            })
        }
    }
}

fn host_pattern(host: &str, port: u16) -> String {
    if port == 22 {
        host.to_string()
    } else {
        format!("[{host}]:{port}")
    }
}

fn pattern_matches(pattern: &str, host: &str, port: u16) -> bool {
    if let Some(inner) = pattern.strip_prefix('[') {
        if let Some((host_pat, port_str)) = inner.split_once("]:")
            && let Ok(expected) = port_str.parse::<u16>()
        {
            return expected == port && glob(host_pat, host);
        }
        return false;
    }
    port == 22 && glob(pattern, host)
}

/// 支持 `*` 与 `?` 的线性时间通配符匹配。
fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut prev = vec![false; t.len() + 1];
    prev[0] = true;
    for &pc in &p {
        let mut curr = vec![false; t.len() + 1];
        if pc == '*' {
            curr[0] = prev[0];
            for i in 1..=t.len() {
                curr[i] = prev[i] || curr[i - 1];
            }
        } else {
            for i in 1..=t.len() {
                curr[i] = prev[i - 1] && (pc == '?' || pc == t[i - 1]);
            }
        }
        prev = curr;
    }
    prev[t.len()]
}

fn path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".ssh").join("known_hosts")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_handles_wildcards() {
        assert!(glob("*.example.com", "a.example.com"));
        assert!(glob("*.example.com", "a.b.example.com"));
        assert!(!glob("*.example.com", "example.com"));
        assert!(glob("host-?", "host-1"));
        assert!(glob("exact", "exact"));
        assert!(!glob("exact", "exact2"));
    }

    #[test]
    fn pattern_handles_bracketed_port() {
        assert!(pattern_matches(
            "[*.example.com]:2222",
            "a.example.com",
            2222
        ));
        assert!(!pattern_matches(
            "[*.example.com]:2222",
            "a.example.com",
            22
        ));
        assert!(pattern_matches("example.com", "example.com", 22));
        assert!(!pattern_matches("example.com", "example.com", 2222));
    }

    #[test]
    fn hashed_host_matches() {
        // HMAC-SHA1(salt, "cvs.example.net") 生成的哈希条目
        let line = "|1|MTIzNDU2Nzg5MGFiY2RlZmdoaWo=|LqY9a6tP3g0qCkUKxNbXKSsk9ms= ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIB9dG4kjRhQTtWTVzd2t27+t0DEHBPW7iOD23TUiYLio";
        let entry: Entry = line.parse().unwrap();
        assert!(entry_matches(&entry, "cvs.example.net", 22));
        assert!(!entry_matches(&entry, "other.example.net", 22));
    }
}
