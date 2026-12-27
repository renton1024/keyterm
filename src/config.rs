use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::embedded::history::HistorySource;
use crate::model::{Host, new_id};
use crate::private_fs::{private_dir, private_file};

/// 明文保存的主机列表配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub hosts: Vec<Host>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            hosts: Vec::new(),
        }
    }
}

/// 默认外观。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppearanceMode {
    #[default]
    System,
    Light,
    Dark,
}

/// 终端选择：`Auto` 使用系统默认终端，其余为各平台可选项。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerminalChoice {
    #[default]
    Auto,
    Iterm2,
    TerminalApp,
    WindowsTerminal,
    Powershell,
    Cmd,
    GnomeTerminal,
    Konsole,
    Xterm,
}

/// 两套完全独立的渲染前端。`Gpui` 默认，全部使用 GPUI 原生控件；`Cpui` 保留原有即时模式 CPU 前端。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderBackend {
    /// GPUI 原生控件前端（默认），不引用或绘制任何 cpui 界面。
    #[default]
    Gpui,
    /// cpui 原生窗口与 CPU 绘制。
    Cpui,
}

/// SSH 连接执行方式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionMode {
    /// 内置 russh 客户端 + 内嵌终端画布（默认）
    #[default]
    Embedded,
    /// 调用系统自带终端与外部 ssh 命令
    SystemTerminal,
}

/// 界面正文字体。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiFont {
    #[default]
    System,
    PingFang,
    SFPro,
    HelveticaNeue,
    Arial,
}

impl UiFont {
    pub fn family(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::PingFang => Some("PingFang SC"),
            Self::SFPro => Some("SF Pro Text"),
            Self::HelveticaNeue => Some("Helvetica Neue"),
            Self::Arial => Some("Arial"),
        }
    }
}

/// 终端等宽字体。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonoFont {
    #[default]
    System,
    Menlo,
    SFMono,
    Monaco,
    JetBrainsMono,
    FiraCode,
    Consolas,
    DejaVuSansMono,
}

impl MonoFont {
    pub fn family(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::Menlo => Some("Menlo"),
            Self::SFMono => Some("SF Mono"),
            Self::Monaco => Some("Monaco"),
            Self::JetBrainsMono => Some("JetBrains Mono"),
            Self::FiraCode => Some("Fira Code"),
            Self::Consolas => Some("Consolas"),
            Self::DejaVuSansMono => Some("DejaVu Sans Mono"),
        }
    }
}

/// 界面文字缩放。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextScaleMode {
    #[default]
    System,
    Compact,
    Normal,
    Large,
    ExtraLarge,
}

impl TextScaleMode {
    pub fn factor(self) -> Option<f32> {
        match self {
            Self::System => None,
            Self::Compact => Some(0.9),
            Self::Normal => Some(1.0),
            Self::Large => Some(1.15),
            Self::ExtraLarge => Some(1.3),
        }
    }
}

/// 应用设置，独立保存在 `settings.json`。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub connect_timeout: u64,
    pub appearance: AppearanceMode,
    pub terminal: TerminalChoice,
    pub auto_probe: bool,
    pub connection_mode: ConnectionMode,
    pub terminal_font_size: f32,
    pub ui_font: UiFont,
    pub mono_font: MonoFont,
    pub text_scale: TextScaleMode,
    pub ui_zoom: f32,
    /// 自定义主机配置文件路径；`None` 表示使用默认 `hosts.json`。
    pub config_file: Option<String>,
    /// 输入命令时自动提示历史命令。
    pub history_suggest: bool,
    /// 历史命令来源。
    pub history_source: HistorySource,
    /// 界面语言偏好；默认跟随系统语言。
    pub language: crate::i18n::Language,
    /// 内嵌 SSH 意外断线时自动重连。
    #[serde(default = "default_true")]
    pub auto_reconnect: bool,
    /// 窗口与绘制后端；缺省使用 GPUI。
    #[serde(default)]
    pub render_backend: RenderBackend,
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            connect_timeout: 10,
            appearance: AppearanceMode::System,
            terminal: TerminalChoice::Auto,
            auto_probe: true,
            connection_mode: ConnectionMode::Embedded,
            terminal_font_size: 12.0,
            ui_font: UiFont::System,
            mono_font: MonoFont::System,
            text_scale: TextScaleMode::System,
            ui_zoom: 1.0,
            config_file: None,
            history_suggest: true,
            history_source: HistorySource::Both,
            language: crate::i18n::Language::System,
            auto_reconnect: true,
            render_backend: RenderBackend::Gpui,
        }
    }
}

/// 跨平台配置目录：
/// - macOS: `~/Library/Application Support/keyterm/`
/// - Windows: `%APPDATA%\keyterm\`
/// - Linux: `$XDG_CONFIG_HOME/keyterm/`（默认 `~/.config/keyterm/`）
pub fn config_dir() -> Result<PathBuf, String> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| tr!("未找到 APPDATA 环境变量").to_string())?
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| tr!("未找到 HOME 环境变量").to_string())?
            .join("Library")
            .join("Application Support")
    } else {
        match std::env::var_os("XDG_CONFIG_HOME") {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir),
            _ => std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or_else(|| tr!("未找到 HOME 环境变量").to_string())?
                .join(".config"),
        }
    };
    Ok(base.join("keyterm"))
}

pub fn config_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("hosts.json"))
}

/// 当前生效的主机配置路径：若设置中指定了自定义路径则使用它。
pub fn hosts_path(settings: &Settings) -> Result<PathBuf, String> {
    if let Some(custom) = settings.config_file.as_deref().map(str::trim)
        && !custom.is_empty()
    {
        return Ok(PathBuf::from(custom));
    }
    config_path()
}

pub fn settings_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("settings.json"))
}

/// 在系统文件管理器中打开配置文件所在目录。
pub fn reveal_in_file_manager(path: &str) {
    let file = std::path::Path::new(path);
    let target = file.parent().unwrap_or(file);
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(target).status();
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer").arg(target).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(target).status();
    if let Err(err) = result {
        eprintln!("打开配置目录失败: {err}");
    }
}

pub fn load() -> Result<Config, String> {
    load_from(&config_path()?)
}

pub fn load_from(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        return Ok(Config::default());
    }
    private_file(path);
    let text = std::fs::read_to_string(path)
        .map_err(|e| tfn!("读取配置失败 ({}): {e}", e => e ; path.display()))?;
    serde_json::from_str(&text).map_err(|e| tfn!("解析配置失败 ({}): {e}", e => e ; path.display()))
}

pub fn save_to(config: &Config, path: &Path) -> Result<(), String> {
    let text =
        serde_json::to_string_pretty(config).map_err(|e| tfn!("序列化配置失败: {e}", e => e))?;
    write_atomic(path, &text)
}

/// 原子写入：先写 `.tmp`，保留旧文件为 `.bak`，再替换目标文件。
fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| tfn!("创建配置目录失败 ({}): {e}", e => e ; parent.display()))?;
        private_dir(parent);
    }
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    std::fs::write(&tmp, text)
        .map_err(|e| tfn!("写入配置失败 ({}): {e}", e => e ; tmp.display()))?;
    private_file(&tmp);
    if path.exists() {
        let mut bak_name = path.as_os_str().to_os_string();
        bak_name.push(".bak");
        let bak = PathBuf::from(bak_name);
        let _ = std::fs::copy(path, &bak);
        private_file(&bak);
        // Windows 上 rename 无法覆盖已存在文件，先移除旧文件。
        std::fs::remove_file(path)
            .map_err(|e| tfn!("替换配置失败 ({}): {e}", e => e ; path.display()))?;
    }
    std::fs::rename(&tmp, path)
        .map_err(|e| tfn!("保存配置失败 ({}): {e}", e => e ; path.display()))?;
    private_file(path);
    Ok(())
}

pub fn load_settings() -> Settings {
    let Ok(path) = settings_path() else {
        return Settings::default();
    };
    if !path.exists() {
        return Settings::default();
    }
    private_file(&path);
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let path = settings_path()?;
    let text =
        serde_json::to_string_pretty(settings).map_err(|e| tfn!("序列化设置失败: {e}", e => e))?;
    write_atomic(&path, &text)
}

/// 导出主机配置到指定路径。
pub fn export_to(config: &Config, path: &Path) -> Result<(), String> {
    let text =
        serde_json::to_string_pretty(config).map_err(|e| tfn!("序列化配置失败: {e}", e => e))?;
    std::fs::write(path, text).map_err(|e| tfn!("导出失败 ({}): {e}", e => e ; path.display()))?;
    private_file(path);
    Ok(())
}

/// 从 JSON 文件读取主机列表，返回 (有效主机, 跳过数量)。
pub fn import_from(path: &Path) -> Result<(Vec<Host>, usize), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| tfn!("读取失败 ({}): {e}", e => e ; path.display()))?;
    let config: Config =
        serde_json::from_str(&text).map_err(|e| tfn!("不是有效的主机配置文件: {e}", e => e))?;
    let mut valid = Vec::new();
    let mut skipped = 0;
    for mut host in config.hosts {
        if host.validate().is_err() {
            skipped += 1;
            continue;
        }
        if host.id.trim().is_empty() {
            host.id = new_id();
        }
        valid.push(host);
    }
    Ok((valid, skipped))
}

/// 为指定主机写入或清除已记住的凭证；返回是否找到该主机。
pub fn store_credentials(
    hosts: &mut [Host],
    host_id: &str,
    password: Option<String>,
    passphrase: Option<String>,
) -> bool {
    let Some(host) = hosts.iter_mut().find(|h| h.id == host_id) else {
        return false;
    };
    host.password = password.filter(|s| !s.is_empty());
    host.passphrase = passphrase.filter(|s| !s.is_empty());
    true
}

/// 合并导入的主机：按 (地址, 端口, 用户名) 去重，已存在则保留原记录。
pub fn merge_hosts(existing: &mut Vec<Host>, incoming: Vec<Host>) -> usize {
    let mut added = 0;
    let mut ids: std::collections::HashSet<String> =
        existing.iter().map(|h| h.id.clone()).collect();
    for mut host in incoming {
        let duplicate = existing.iter().any(|h| {
            h.host.trim().eq_ignore_ascii_case(host.host.trim())
                && h.port == host.port
                && h.user.trim() == host.user.trim()
        });
        if duplicate {
            continue;
        }
        if host.id.trim().is_empty() || ids.contains(&host.id) {
            host.id = new_id();
        }
        ids.insert(host.id.clone());
        existing.push(host);
        added += 1;
    }
    added
}

/// 设置中切换绘制后端后，退出进程并重新拉起。
pub static RESTART_FOR_BACKEND: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_defaults() {
        let s = Settings::default();
        assert_eq!(s.connect_timeout, 10);
        assert_eq!(s.appearance, AppearanceMode::System);
        assert_eq!(s.terminal, TerminalChoice::Auto);
        assert!(s.auto_probe);
        assert_eq!(s.terminal_font_size, 12.0);
        assert_eq!(s.ui_zoom, 1.0);
        assert!(s.config_file.is_none());
    }

    #[test]
    fn hosts_path_respects_custom_config() {
        let mut s = Settings::default();
        assert_eq!(hosts_path(&s).unwrap(), config_path().unwrap());
        s.config_file = Some("/tmp/custom-hosts.json".into());
        assert_eq!(
            hosts_path(&s).unwrap(),
            PathBuf::from("/tmp/custom-hosts.json")
        );
    }

    #[test]
    fn save_and_load_custom_config() {
        let dir = std::env::temp_dir().join(format!("keyterm-test-{}", new_id()));
        let path = dir.join("my-hosts.json");
        let cfg = Config {
            version: 1,
            hosts: vec![Host {
                id: "h1".into(),
                name: "demo".into(),
                host: "10.0.0.9".into(),
                user: "ops".into(),
                ..Default::default()
            }],
        };
        save_to(&cfg, &path).unwrap();
        save_to(&cfg, &path).unwrap();
        let loaded = load_from(&path).unwrap();
        assert_eq!(loaded.hosts.len(), 1);
        assert_eq!(loaded.hosts[0].name, "demo");
        assert!(dir.join("my-hosts.json.bak").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode =
                |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir), 0o700);
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(&dir.join("my-hosts.json.bak")), 0o600);
            let exported = dir.join("export.json");
            export_to(&cfg, &exported).unwrap();
            assert_eq!(mode(&exported), 0o600);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn merge_deduplicates_by_address_port_user() {
        let mut existing = vec![Host {
            id: "a".into(),
            name: "prod".into(),
            host: "10.0.0.1".into(),
            user: "root".into(),
            ..Default::default()
        }];
        let incoming = vec![
            Host {
                id: "b".into(),
                name: "duplicate".into(),
                host: "10.0.0.1".into(),
                user: "root".into(),
                ..Default::default()
            },
            Host {
                id: "a".into(),
                name: "dev".into(),
                host: "10.0.0.2".into(),
                user: "deploy".into(),
                ..Default::default()
            },
        ];
        assert_eq!(merge_hosts(&mut existing, incoming), 1);
        assert_eq!(existing.len(), 2);
        assert_ne!(existing[1].id, "a");
    }

    #[test]
    fn stores_and_clears_saved_credentials() {
        let mut hosts = vec![Host {
            id: "a".into(),
            name: "prod".into(),
            host: "10.0.0.1".into(),
            ..Default::default()
        }];
        assert!(store_credentials(
            &mut hosts,
            "a",
            Some("secret".into()),
            Some("pass".into())
        ));
        assert_eq!(hosts[0].password.as_deref(), Some("secret"));
        assert_eq!(hosts[0].passphrase.as_deref(), Some("pass"));
        assert!(hosts[0].has_saved_credentials());
        assert!(store_credentials(&mut hosts, "a", None, None));
        assert_eq!(hosts[0].password, None);
        assert_eq!(hosts[0].passphrase, None);
        assert!(!store_credentials(&mut hosts, "missing", None, None));
    }
}
