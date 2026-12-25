use std::path::PathBuf;
use std::process::Command;

use crate::config::{Settings, TerminalChoice};
use crate::model::Host;
#[cfg(unix)]
use crate::model::quote_posix;

/// 固定会话脚本路径：每次连接覆盖同一个文件，不再累积随机命名的临时脚本。
fn session_script(ext: &str) -> PathBuf {
    std::env::temp_dir().join(format!("keyterm-session.{ext}"))
}

/// 清理历史遗留的 `keyterm-*.command/.bat/.sh`（及旧名 `ssh-launcher-*`）脚本。
/// 仅在应用启动时调用，此时没有正在运行的连接，不会误删使用中的脚本。
pub fn cleanup_stale_scripts() {
    let dir = std::env::temp_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if is_launcher_script(&name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn is_launcher_script(name: &str) -> bool {
    let prefixed = name.starts_with("keyterm-") || name.starts_with("ssh-launcher-");
    prefixed && (name.ends_with(".command") || name.ends_with(".bat") || name.ends_with(".sh"))
}

/// 在系统自带终端中启动 ssh 连接。
/// 通过临时脚本传递命令，避免跨平台终端与 shell 的引号嵌套问题。
pub fn launch(host: &Host, settings: &Settings) -> Result<(), String> {
    let args = host.ssh_args(settings.connect_timeout)?;
    let title = clean_title(&host.name);

    #[cfg(target_os = "macos")]
    {
        if settings.terminal == TerminalChoice::Iterm2 {
            return launch_iterm2(&title, &args);
        }
        let script = posix_script(&title, &args);
        let path = session_script("command");
        std::fs::write(&path, script).map_err(|e| tfn!("写入启动脚本失败: {e}", e => e))?;
        set_executable(&path)?;

        // `open -a Terminal <脚本>` 通过 AppleEvent 传递文档，会被 macOS 自动化权限（TCC）
        // 静默拦截：open 返回 0 但终端窗口不会出现。直接启动 Terminal 主程序并传入脚本
        // 路径不依赖该权限，也不需要用户授权。
        let terminal_bin = "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal";
        if Command::new(terminal_bin).arg(&path).spawn().is_ok() {
            return Ok(());
        }
        Command::new("open")
            .args(["-a", "Terminal"])
            .arg(&path)
            .spawn()
            .map(|_| ())
            .map_err(|e| tfn!("无法打开 Terminal.app: {e}", e => e))
    }

    #[cfg(target_os = "windows")]
    {
        let script = windows_script(&title, &args);
        let path = session_script("bat");
        std::fs::write(&path, script).map_err(|e| tfn!("写入启动脚本失败: {e}", e => e))?;

        match settings.terminal {
            TerminalChoice::Powershell => Command::new("powershell")
                .args(["-NoExit", "-Command", "&"])
                .arg(&path)
                .spawn()
                .map(|_| ())
                .map_err(|e| tfn!("无法打开 PowerShell: {e}", e => e)),
            TerminalChoice::WindowsTerminal => Command::new("wt.exe")
                .args(["new-tab", "cmd", "/C"])
                .arg(&path)
                .spawn()
                .map(|_| ())
                .map_err(|e| tfn!("无法打开 Windows Terminal: {e}", e => e)),
            _ => Command::new("cmd")
                .args(["/C", "start", ""])
                .arg(&path)
                .spawn()
                .map(|_| ())
                .map_err(|e| tfn!("无法打开命令提示符: {e}", e => e)),
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let script = posix_script(&title, &args);
        let path = session_script("sh");
        std::fs::write(&path, script).map_err(|e| tfn!("写入启动脚本失败: {e}", e => e))?;
        set_executable(&path)?;

        let (terminal, uses_double_dash) = match settings.terminal {
            TerminalChoice::GnomeTerminal => ("gnome-terminal".into(), true),
            TerminalChoice::Konsole => ("konsole".into(), false),
            TerminalChoice::Xterm => ("xterm".into(), false),
            _ => find_terminal().ok_or_else(|| {
                tr!("未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）")
                    .to_string()
            })?,
        };
        let mut cmd = Command::new(&terminal);
        if uses_double_dash {
            cmd.arg("--").arg(&path);
        } else {
            cmd.arg("-e").arg(&path);
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| tfn!("无法启动终端 {terminal}: {e}", terminal => terminal, e => e))
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
    {
        let _ = (args, title, settings);
        Err(tr!("当前平台暂不支持自动打开系统终端").into())
    }
}

#[cfg(target_os = "macos")]
fn launch_iterm2(title: &str, args: &[String]) -> Result<(), String> {
    let script = posix_script(title, args);
    let path = session_script("command");
    std::fs::write(&path, script).map_err(|e| tfn!("写入启动脚本失败: {e}", e => e))?;
    set_executable(&path)?;

    // iTerm2 的 AppleScript 自动化需要 macOS「自动化」授权；作为用户主动选择的终端可接受。
    let apple_script = format!(
        "tell application \"iTerm2\" to create window with default profile command {}",
        quote_posix(&format!("{}; exit", path.display()))
    );
    let status = Command::new("osascript")
        .args(["-e", &apple_script])
        .status()
        .map_err(|e| tfn!("无法调用 iTerm2: {e}", e => e))?;
    if status.success() {
        Ok(())
    } else {
        Err(
            tr!("调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app")
                .into(),
        )
    }
}

#[cfg(unix)]
fn posix_arg(arg: &str) -> String {
    crate::model::posix_arg(arg)
}

#[cfg(unix)]
fn posix_script(title: &str, args: &[String]) -> String {
    let mut command = String::from("ssh");
    for arg in args {
        command.push(' ');
        command.push_str(&posix_arg(arg));
    }
    let mut script = String::from("#!/bin/sh\n");
    script.push_str(&format!(
        "printf '\\033]0;%s\\007' {}\n",
        quote_posix(title)
    ));
    // 先回显即将执行的命令，避免 ssh 在连接阶段静默等待时看起来像「没有反应」。
    script.push_str(&format!(
        "printf 'Connecting: %s\\n' {}\n",
        quote_posix(&command)
    ));
    script.push_str(&command);
    script.push_str(
        "\nstatus=$?\nprintf '\\n[ssh exited with code %s] Press Enter to close...' \"$status\"\nread _ 2>/dev/null || true\n",
    );
    script
}

#[cfg(target_os = "windows")]
fn windows_script(title: &str, args: &[String]) -> String {
    // chcp 65001 需在 title 之前，使后续 UTF-8 字节（含中文标题与路径）被正确解码。
    let mut command = String::from("ssh");
    for arg in args {
        command.push(' ');
        if arg.contains(' ') || arg.contains('"') {
            command.push('"');
            command.push_str(&arg.replace('%', "%%").replace('"', ""));
            command.push('"');
        } else {
            command.push_str(&arg.replace('%', "%%"));
        }
    }
    let mut script = String::from("@echo off\r\nchcp 65001 >nul\r\n");
    script.push_str(&format!("title {title}\r\n"));
    script.push_str(&format!("echo Connecting: {command}\r\n"));
    script.push_str(&command);
    script.push_str("\r\necho.\r\necho [ssh exited with code %errorlevel%] Press any key to close...\r\npause >nul\r\n");
    script
}

#[cfg(unix)]
fn set_executable(path: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| tfn!("设置脚本权限失败: {e}", e => e))
}

fn clean_title(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| !matches!(c, '\n' | '\r' | '\0' | '&' | '|' | '<' | '>' | '^' | '%'))
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "SSH".to_string()
    } else {
        format!("SSH · {trimmed}")
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn find_terminal() -> Option<(String, bool)> {
    let candidates: &[(&str, bool)] = &[
        ("gnome-terminal", true),
        ("tilix", true),
        ("xfce4-terminal", false),
        ("mate-terminal", false),
        ("konsole", false),
        ("lxterminal", false),
        ("terminator", false),
        ("alacritty", false),
        ("kitty", false),
        ("xterm", false),
        ("x-terminal-emulator", false),
    ];

    if let Ok(env_term) = std::env::var("TERMINAL") {
        let name = env_term.trim();
        if !name.is_empty() {
            let double_dash = name.contains("gnome-terminal") || name.contains("tilix");
            return Some((name.to_string(), double_dash));
        }
    }
    for &(name, double_dash) in candidates {
        if which(name) {
            return Some((name.to_string(), double_dash));
        }
    }
    None
}

#[cfg(all(unix, not(target_os = "macos")))]
fn which(name: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| dir.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;

    #[test]
    fn builds_ssh_args() {
        let host = Host {
            name: "web".into(),
            host: "192.168.1.10".into(),
            port: 2200,
            user: "deploy".into(),
            identity: "/home/me/.ssh/id_ed25519".into(),
            ..Default::default()
        };
        assert_eq!(
            host.ssh_args(10).unwrap(),
            vec![
                "-o",
                "ConnectTimeout=10",
                "-p",
                "2200",
                "-i",
                "/home/me/.ssh/id_ed25519",
                "deploy@192.168.1.10"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn posix_script_quotes_identity_path() {
        let host = Host {
            name: "prod".into(),
            host: "example.com".into(),
            user: "root".into(),
            identity: "/Users/me/My Keys/id_rsa".into(),
            ..Default::default()
        };
        let script = posix_script(&clean_title(&host.name), &host.ssh_args(10).unwrap());
        assert!(
            script.contains(
                "ssh -o ConnectTimeout=10 -i '/Users/me/My Keys/id_rsa' root@example.com"
            )
        );
        assert!(script.contains("printf 'Connecting: %s\\n' 'ssh -o ConnectTimeout=10 -i '\\''/Users/me/My Keys/id_rsa'\\'' root@example.com'"));
        assert!(script.contains("printf '\\033]0;%s\\007' 'SSH · prod'"));
        assert!(script.contains("read _ 2>/dev/null || true"));
    }

    #[test]
    fn session_script_is_fixed_and_filter_is_narrow() {
        let a = session_script("command");
        let b = session_script("command");
        assert_eq!(a, b);
        assert_eq!(a.file_name().unwrap(), "keyterm-session.command");

        assert!(is_launcher_script("keyterm-abc123.command"));
        assert!(is_launcher_script("keyterm-session.sh"));
        assert!(is_launcher_script("keyterm-session.bat"));
        assert!(is_launcher_script("ssh-launcher-session.command"));
        assert!(!is_launcher_script("keyterm-notes.txt"));
        assert!(!is_launcher_script("my-ssh-script.command"));
    }

    #[test]
    fn invalid_extra_args_rejected() {
        let host = Host {
            name: "prod".into(),
            host: "example.com".into(),
            extra_args: "-o ProxyCommand=id;whoami".into(),
            ..Default::default()
        };
        assert!(host.ssh_args(Settings::default().connect_timeout).is_err());
    }
}
