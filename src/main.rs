#[macro_use]
mod i18n;
mod app;
mod config;
mod embedded;
mod gpui_host;
mod icon;
mod ipc;
mod latency;
mod model;
mod private_fs;
mod ssh;
mod ssh_config;
mod theme;
mod ui;

use std::sync::atomic::Ordering;
use std::time::Duration;

use cpui::{Appearance, FontSpec, Options};

use crate::app::{Launcher, RESTART_FOR_BACKEND};
use crate::config::{AppearanceMode, RenderBackend};
use crate::ipc::{IpcCommand, IpcServer};
use crate::theme::themes;

fn usage() -> &'static str {
    tr!("Keyterm — 基于 Rust + cpui 的原生 SSH 终端启动器\n\
\n\
用法:\n  \
keyterm              启动（或唤起已有窗口）\n  \
keyterm <别名|地址>  连接指定主机（复用已有窗口）\n  \
keyterm --list       列出已保存的主机\n  \
keyterm --help       显示帮助\n\
\n\
快捷方式（窗口内）:\n  \
⌘N 新增  ⌘F 搜索  ⌘E 编辑  ⌘C 复制 ssh 命令 / 选中文本\n  \
⌘R 刷新延迟  ⌘⌫ 删除  ⌘, 设置  ⌘0 恢复终端字号  ←→/↑↓/回车 浏览树并连接\n  \
终端内拖选文字即可复制（双击选词、三击选行）；按住 Ctrl + 滚轮无极平滑缩放字号\n  \
输入命令时自动弹出历史候选框（↑↓ 选择、Tab/→ 接受、Esc 收起）；Ctrl+R 反向搜索历史\n  \
双击主机弹凭证框并可勾选记住密码/口令（明文保存到配置文件，下次自动登录）；默认内置 SSH 客户端")
}

fn main() -> Result<(), cpui::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [a] if a == "--help" || a == "-h" => {
            i18n::init(config::load_settings().language);
            println!("{}", usage());
            Ok(())
        }
        [a] if a == "--version" || a == "-V" => {
            println!("keyterm {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [a] if a == "--list" => {
            i18n::init(config::load_settings().language);
            match config::load() {
                Ok(cfg) if cfg.hosts.is_empty() => println!("{}", tr!("尚未保存任何主机")),
                Ok(cfg) => {
                    let mut hosts = cfg.hosts;
                    hosts.sort_by_key(|a| std::cmp::Reverse(a.favorite));
                    for host in hosts {
                        let star = if host.favorite { "★ " } else { "  " };
                        println!(
                            "{star}{:<24} {:<32}:{:<5} {:<12} {}",
                            host.name, host.host, host.port, host.user, host.group
                        );
                    }
                }
                Err(err) => {
                    eprintln!("{}", tf!("读取配置失败: {}", err));
                    std::process::exit(1);
                }
            }
            Ok(())
        }
        [query] => single_instance_or_forward(Some(query)),
        [] => single_instance_or_forward(None),
        _ => {
            i18n::init(config::load_settings().language);
            eprintln!("{}", tf!("参数过多\n{}", usage()));
            std::process::exit(2);
        }
    }
}

/// 已有实例时转发命令并立即返回；否则以主实例运行界面。
fn single_instance_or_forward(query: Option<&str>) -> Result<(), cpui::Error> {
    let restarting = std::env::var_os("KEYTERM_RESTART").is_some();
    let mut bound = None;
    for _ in 0..if restarting { 20 } else { 1 } {
        if let Some(server) = IpcServer::bind() {
            bound = Some(server);
            break;
        }
        if restarting {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let Some(server) = bound else {
        let cmd = match query {
            Some(q) => IpcCommand::Connect(q.to_string()),
            None => IpcCommand::Activate,
        };
        if ipc::send(&cmd) {
            println!("{}", tr!("已唤起运行中的 Keyterm"));
        } else {
            eprintln!(
                "{}",
                tr!("已有实例在运行，但无法与之通信；请关闭旧窗口后重试")
            );
        }
        return Ok(());
    };

    ssh::cleanup_stale_scripts();
    let settings = config::load_settings();
    let appearance = match settings.appearance {
        AppearanceMode::System => Appearance::System,
        AppearanceMode::Light => Appearance::Light,
        AppearanceMode::Dark => Appearance::Dark,
    };
    let (light, dark) = themes();
    let locale = i18n::init(settings.language);
    let mut options = Options::new("Keyterm")
        .locale(locale)
        .icon(icon::app_icon())
        .size(1040, 640)
        .min_size(820, 520)
        .centered()
        .appearance(appearance)
        .themes(light, dark)
        .zoom(settings.ui_zoom);
    if let Some(family) = settings.ui_font.family() {
        options = options.font(FontSpec::Name(family.into()));
    }
    if let Some(family) = settings.mono_font.family() {
        options = options.mono_font(FontSpec::Name(family.into()));
    }
    let launcher = Launcher::new(Some(server), query.map(str::to_owned));
    let result = match settings.render_backend {
        RenderBackend::Gpui => gpui_host::run(options, launcher),
        RenderBackend::Cpui => cpui::run(options, launcher),
    };
    if RESTART_FOR_BACKEND.swap(false, Ordering::AcqRel)
        && let Ok(exe) = std::env::current_exe()
    {
        let mut cmd = std::process::Command::new(exe);
        cmd.env("KEYTERM_RESTART", "1");
        let _ = cmd.spawn();
    }
    result
}
