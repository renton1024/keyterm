<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/assets/keyterm.png" width="128" alt="Keyterm" />
</p>

<h1 align="center">Keyterm</h1>

<p align="center">
  简体中文 · <a href="README.md">English</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.3.1-blue" alt="version 0.3.1" />
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange" alt="Rust 1.85+" />
</p>

基于 [cpui](https://github.com/DEEIX-AI/cpui) 与纯 Rust 构建的原生 SSH 主机启动器与终端客户端。

管理 SSH 登录信息（地址、端口、用户名、密码、私钥、证书、跳板机、额外参数），双击主机即可连接。默认使用内置 SSH 客户端（`russh` + `termwiz`），也可切换为系统自带终端。支持 macOS / Windows / Linux。

## 特性

- **主机管理**：完整 CRUD、分组、收藏、最近连接、搜索、连接延迟实时探测
- **双连接模式**
  - 内置客户端：纯 Rust 实现（`russh` + `termwiz`），不依赖外部 `ssh` 程序；支持 `known_hosts` 校验（含哈希、通配符、SHA256 指纹确认）、密码 / 私钥 / 证书 / ssh-agent / keyboard-interactive 认证，多标签会话
  - 系统终端：macOS Terminal.app / iTerm2、Windows cmd/PowerShell、Linux 终端模拟器
- **内置终端体验**：ANSI 真彩色、2000 行滚动历史、拖选复制、Ctrl/⌘ + 滚轮无极平滑缩放字号、Ctrl+R 与 Ctrl+A..Z 等快捷键透传、登录成功后自动聚焦并滚到底部
- **命令历史提示**：输入时根据本机 `bash_history` / `zsh_history` / fish 历史与远端 shell 历史实时弹出轻量候选框（↑↓ 选择、Tab/→ 接受、Esc 收起）
- **SFTP 上传**：在已连接的会话中上传单个/多个文件或整个文件夹到指定远端目录，自动创建目录并保留相对层级，显示上传进度
- **tmux 集成**：左下角状态栏一键切换远端 tmux 会话、一键新建会话、查看 tmux 快捷键速查表（支持 `⌘T` / `⌘⇧T`）
- **OpenSSH 配置导入**：基于 `ssh2-config` 解析 `~/.ssh/config` 或任意 OpenSSH 配置文件，支持 `Host` / `Match` / `Include`、首次匹配优先规则、端口转发与 `ProxyJump`
- **主题与设置**：系统 / 浅色 / 深色外观，UI 字体、等宽字体、终端字号、历史提示等可配置；支持切换与导入导出 JSON 主机配置
- **多国语言**：默认跟随系统语言，支持简体中文 / 繁體中文 / English / 日本語 / 한국어，可在设置中即时切换
- **单实例**：重复启动会唤起已有窗口，支持命令行直接连接指定主机

## 安装

需要 Rust 1.85+（edition 2024）。

```bash
git clone https://github.com/renton1024/keyterm.git
cd keyterm
cargo build --release
```

构建产物位于 `target/release/keyterm`（Windows 为 `target/release/keyterm.exe`）。

### macOS `.app` 打包

```bash
./scripts/package_macos.sh
```

该脚本编译 release 版本并生成 `dist/keyterm.app`（含应用图标与版本信息），随后在访达中定位到该包但不会自动启动程序；将 `.app` 拖入「应用程序」即可安装。

### 在 GitHub 上发布新版本

在 GitHub 网页打开 **Actions → Release → Run workflow**，按需填写版本标签（留空则使用 `v<Cargo.toml 版本号>`）与草稿/预发布选项并运行。工作流会构建 macOS（`.zip` 与 `.dmg`，内含 `.app`）、Windows（`.zip`）和 Linux（`.tar.gz`）二进制包，并自动创建带更新说明的 GitHub Release。推送 `v*` 标签也会自动触发同一流程。

开发调试：

```bash
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## 用法

```bash
keyterm                  # 启动（或唤起已有窗口）
keyterm <别名|地址>       # 连接指定主机（复用已有窗口）
keyterm --list           # 列出已保存的主机
keyterm --help           # 显示帮助
keyterm --version        # 显示版本
```

### 窗口快捷键

| 快捷键 | 功能 |
|---|---|
| `⌘N` | 新增主机 |
| `⌘F` | 搜索主机 |
| `⌘E` | 编辑主机 |
| `⌘C` | 复制 SSH 命令 / 终端选中文本 |
| `⌘R` | 刷新连接延迟 |
| `⌘⌫` | 删除主机 |
| `⌘,` | 打开设置 |
| `⌘0` | 恢复终端默认字号 |
| `⌘T` | 切换 tmux 会话 |
| `⌘⇧T` | 新建 tmux 会话 |
| `↑↓ / ←→ / 回车` | 浏览左侧树并连接 |

终端内按住 `Ctrl` + 滚轮可无极平滑缩放字号；拖选文字即可复制。

## 配置文件

主机与设置以明文 JSON 存放，默认目录：

| 平台 | 路径 |
|---|---|
| macOS | `~/Library/Application Support/keyterm/` |
| Windows | `%APPDATA%\keyterm\` |
| Linux | `$XDG_CONFIG_HOME/keyterm/`（默认 `~/.config/keyterm/`） |

- `hosts.json`：主机列表（含可选 `password` / `passphrase` 字段）
- `settings.json`：外观、字体、连接模式、历史提示等设置
- `ipc.token`：单实例通信令牌

> **安全提示**：Keyterm 按明文设计保存配置，包括你选择记住的密码与私钥口令。密码不会出现在 `ssh` 命令行参数或进程列表中，但请妥善保护配置文件权限，勿将含真实凭据的 `hosts.json` 提交到公开仓库。

单实例 IPC 端口默认为 `47311`，可通过环境变量 `KEYTERM_IPC_PORT` 覆盖。

## 技术栈

| 组件 | 用途 |
|---|---|
| [cpui](https://github.com/DEEIX-AI/cpui) | CPU 渲染即时模式 UI |
| [russh](https://github.com/Eugeny/russh) | 纯 Rust SSH 客户端（ring 加密后端） |
| [termwiz](https://github.com/wezterm/wezterm/tree/main/termwiz) | ANSI 转义解析与终端屏幕状态 |
| [russh-sftp](https://github.com/Eugeny/russh-sftp) | SFTP 子系统与文件上传 |
| [ssh2-config](https://github.com/messense/ssh2-config-rs) | OpenSSH config 解析 |
| tokio | 异步网络与会话任务 |

## 贡献

欢迎提交 Issue 与 Pull Request，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可

[MIT](LICENSE) © 2026 renton
