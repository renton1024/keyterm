//! 通过标准 OSC 7 序列按需查询远端 shell 的当前工作目录。
//!
//! 打开 SFTP 面板或点击同步时，向 PTY 发送一条简短的 POSIX `printf` 命令输出
//! `OSC 7;file://<path>`；在回显期间暂不向终端屏幕写入输出，收到 OSC 后恢复，
//! 既不污染终端画面，也不修改用户的 shell 环境。

use std::time::Instant;

const OSC_PREFIX: &[u8] = b"\x1b]7;file://";

/// 向 shell 查询一次当前目录；兼容 bash / zsh / fish / sh 等 POSIX shell。
pub const CWD_PROBE: &str = r#"printf '\033]7;file://%s\007' "$PWD""#;

/// 查询超时：不支持 `printf` 或输出被吞掉时，避免一直挂起终端输出。
pub const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// 跨数据包剥离 OSC 7 序列与回显的流式过滤器。
#[derive(Default)]
pub struct CwdFilter {
    pending: Vec<u8>,
}

impl CwdFilter {
    pub fn feed(&mut self, bytes: &[u8]) -> (Vec<u8>, Option<String>) {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::with_capacity(self.pending.len());
        let mut cwd = None;
        let mut i = 0;
        while i < self.pending.len() {
            let rest = &self.pending[i..];
            if rest.starts_with(OSC_PREFIX) {
                match parse_osc7(rest) {
                    Some((len, path)) => {
                        if let Some(path) = path {
                            cwd = Some(path);
                        }
                        i += len;
                        continue;
                    }
                    None => {
                        // 可能是被分包截断的 OSC，留待下一包判断；不是 OSC 则照常输出。
                        if could_be_osc_prefix(rest) {
                            break;
                        }
                    }
                }
            }
            // PTY 会在终端宽度处为回显插入 \r\n，匹配时忽略这些换行。
            if let Some(len) = wrapped_match(rest, CWD_PROBE.as_bytes()) {
                i += len;
                continue;
            }
            if is_wrapped_prefix(rest, CWD_PROBE.as_bytes()) || OSC_PREFIX.starts_with(rest) {
                break;
            }
            out.push(rest[0]);
            i += 1;
        }
        self.pending.drain(..i);
        (out, cwd)
    }
}

/// 从 `haystack` 开头匹配 `pattern`，忽略 PTY 折行插入的 `\r\n`；返回消费的字节数。
fn wrapped_match(haystack: &[u8], pattern: &[u8]) -> Option<usize> {
    let (mut h, mut p) = (0, 0);
    while h < haystack.len() && p < pattern.len() {
        if haystack[h] == pattern[p] {
            h += 1;
            p += 1;
            continue;
        }
        if haystack[h..].starts_with(b"\r\n") {
            h += 2;
            continue;
        }
        return None;
    }
    (p == pattern.len()).then_some(h)
}

/// `bytes` 是否还可能是 `pattern` 的前缀（忽略折行），即需留待下一包继续匹配。
fn is_wrapped_prefix(bytes: &[u8], pattern: &[u8]) -> bool {
    if pattern.starts_with(bytes) {
        return true;
    }
    let (mut h, mut p) = (0, 0);
    while h < bytes.len() {
        if p >= pattern.len() {
            return false;
        }
        if bytes[h] == pattern[p] {
            h += 1;
            p += 1;
            continue;
        }
        if p > 0 && bytes[h..].starts_with(b"\r\n") {
            h += 2;
            continue;
        }
        return false;
    }
    p > 0 && p < pattern.len()
}

/// 返回 `(消费字节数, 解析出的目录)`；`None` 表示并非完整 OSC 7 序列。
fn parse_osc7(slice: &[u8]) -> Option<(usize, Option<String>)> {
    let body = slice.get(OSC_PREFIX.len()..)?;
    let mut end = None;
    let mut k = 0;
    while k < body.len() {
        if body[k] == 0x07 {
            end = Some((k, k + 1));
            break;
        }
        if body[k] == 0x1b && body.get(k + 1) == Some(&b'\\') {
            end = Some((k, k + 2));
            break;
        }
        k += 1;
    }
    let (body_len, total_len) = end?;
    let uri = &body[..body_len];
    // file://host/path → /path；部分服务器省略 host。
    let path = uri
        .iter()
        .position(|&b| b == b'/')
        .map(|pos| percent_decode(&uri[pos..]))
        .filter(|s| !s.is_empty());
    Some((OSC_PREFIX.len() + total_len, path))
}

fn could_be_osc_prefix(slice: &[u8]) -> bool {
    slice.len() <= 4096 && !slice[1..].contains(&0x1b)
}

fn percent_decode(bytes: &[u8]) -> String {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some((hi, lo)) = bytes.get(i + 1).zip(bytes.get(i + 2))
            && let Some(byte) = hex_pair(*hi, *lo)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_pair(hi: u8, lo: u8) -> Option<u8> {
    let hex = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    Some((hex(hi)? << 4) | hex(lo)?)
}

/// 判断一次目录查询是否仍在等待 OSC 7 响应；超时后自动结束等待。
pub fn probe_active(deadline: &mut Option<Instant>) -> bool {
    let Some(started) = *deadline else {
        return false;
    };
    if started.elapsed() < PROBE_TIMEOUT {
        return true;
    }
    *deadline = None;
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_cwd_and_strips_echo() {
        let mut filter = CwdFilter::default();
        let mut bytes = Vec::new();
        bytes.extend_from_slice(CWD_PROBE.as_bytes());
        bytes.extend_from_slice(b"\r\n");
        bytes.extend_from_slice(b"\x1b]7;file://my-host/home/user/my%20project\x07");
        bytes.extend_from_slice(b"user@host:~$ ");
        let (out, cwd) = filter.feed(&bytes);
        assert_eq!(cwd.as_deref(), Some("/home/user/my project"));
        assert_eq!(out, b"\r\nuser@host:~$ ");
    }

    #[test]
    fn strips_pty_wrapped_echo() {
        let mut filter = CwdFilter::default();
        let mut bytes = Vec::new();
        for (i, b) in CWD_PROBE.as_bytes().iter().enumerate() {
            bytes.push(*b);
            if (i + 1) % 20 == 0 {
                bytes.extend_from_slice(b"\r\n");
            }
        }
        bytes.extend_from_slice(b"\r\n\x1b]7;file://host/home/user\x07prompt$ ");
        let (out, cwd) = filter.feed(&bytes);
        assert_eq!(cwd.as_deref(), Some("/home/user"));
        assert_eq!(out, b"\r\nprompt$ ");
    }

    #[test]
    fn handles_chunks_split_mid_sequence() {
        let mut filter = CwdFilter::default();
        let full = format!("{CWD_PROBE}\r\n\x1b]7;file://host/tmp/a%2Fb\x1b\\prompt$ ");
        let mut out = Vec::new();
        let mut cwd = None;
        for chunk in full.as_bytes().chunks(7) {
            let (part, found) = filter.feed(chunk);
            out.extend_from_slice(&part);
            if found.is_some() {
                cwd = found;
            }
        }
        assert_eq!(cwd.as_deref(), Some("/tmp/a/b"));
        assert_eq!(out, b"\r\nprompt$ ");
    }

    #[test]
    fn passes_ordinary_terminal_output_unchanged() {
        let mut filter = CwdFilter::default();
        let (out, cwd) = filter.feed(b"hello \x1b[32mworld\x1b[0m\r\n");
        assert_eq!(cwd, None);
        assert_eq!(out, b"hello \x1b[32mworld\x1b[0m\r\n");
    }
}
