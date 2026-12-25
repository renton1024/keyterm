<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/assets/keyterm.png" width="112" alt="Keyterm logo" />
</p>

<h1 align="center">Keyterm</h1>

<p align="center"><strong>纯 Rust 打造的原生 SSH 主机管理器与终端客户端。</strong></p>

<p align="center">
  <a href="README.md">English</a> · 简体中文
</p>

<p align="center">
  <a href="https://github.com/renton1024/keyterm/actions/workflows/ci.yml"><img src="https://github.com/renton1024/keyterm/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <img src="https://img.shields.io/badge/版本-0.3.1-blue" alt="版本 0.3.1" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange" alt="Rust 1.85+" />
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="macOS, Windows, Linux" />
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license" />
</p>

---

Keyterm 把 SSH 登录信息集中管理，双击主机即可连接。默认使用内置 SSH 客户端（`russh` + `termwiz`），无需系统安装 `ssh`；也可以随时切换回系统自带终端。支持 macOS / Windows / Linux。

## 界面预览

<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/01-hosts.png" width="960" alt="Keyterm 主机树与总览" />
</p>
<p align="center"><sub>左侧可伸缩主机树：分组、收藏、最近连接与实时延迟</sub></p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/02-host-detail.png" width="100%" alt="主机详情" />
      <br /><sub>主机详情、登录命令与快捷操作</sub>
    </td>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/03-terminal.png" width="100%" alt="内嵌终端" />
      <br /><sub>内嵌终端：ANSI 彩色输出与多标签会话</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/04-add-host.png" width="100%" alt="新增主机对话框" />
      <br /><sub>新增 / 编辑主机：私钥、跳板机、额外参数与凭据</sub>
    </td>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/05-settings.png" width="100%" alt="设置界面" />
      <br /><sub>连接设置：连接模式、历史提示与快捷键速查</sub>
    </td>
  </tr>
</table>

<sub>以上截图来自连接本地演示 SSH 服务器时的真实界面，主机名、地址与输出内容仅作演示。</sub>

## 核心特性

| | |
|---|---|
| **主机管理** | 完整增删改查、分组、收藏、最近连接、即时搜索、TCP 延迟实时探测、OpenSSH `~/.ssh/config` 导入 |
| **内置 SSH 客户端** | 纯 Rust（`russh` + `termwiz`）：`known_hosts` 校验（哈希、通配符、SHA256 指纹确认）、密码 / 私钥 / 证书 / ssh-agent / keyboard-interactive 认证、多标签会话 |
| **系统终端模式** | 可切换 macOS Terminal.app / iTerm2、Windows cmd / PowerShell 或 Linux 终端模拟器 |
| **现代终端体验** | ANSI 真彩色、2000 行滚动历史、拖选复制、Ctrl/⌘ + 滚轮无极平滑缩放、Ctrl+R 与 Ctrl+A..Z 等快捷键透传、登录成功后自动聚焦并滚到底部 |
| **效率工具** | 本机与远端命令历史提示（幽灵候选）、SFTP 上传文件/文件夹、一键切换 / 新建 tmux 会话与快捷键速查 |
| **个性化** | 系统 / 浅色 / 深色外观，UI 与等宽字体可配，五种界面语言（简体中文 / 繁體中文 / English / 日本語 / 한국어），多份 JSON 配置切换 |
| **单实例** | 重复启动自动唤起已有窗口，支持命令行直接连接指定主机 |

## 安装

可从 [GitHub Releases](https://github.com/renton1024/keyterm/releases) 下载预构建包（macOS `.dmg` / `.zip`、Windows `.zip`、Linux `.tar.gz`，附 `SHA256SUMS.txt`），或使用 Rust 1.85+（edition 2024）从源码构建：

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

在 GitHub 网页打开 **Actions → Release → Run workflow**，按需填写版本标签（留空则使用 `v<Cargo.toml 版本号>`）与草稿/预发布选项并运行。工作流会构建三平台二进制包，并基于 `CHANGELOG.md` 自动生成更新说明发布 Release。推送 `v*` 标签也会自动触发同一流程。`scripts/bump_version.py <X.Y.Z>` 可同步更新各处版本号。

开发调试：

```bash
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 -m unittest discover -s scripts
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

终端内按住 `Ctrl` + 滚轮可无极平滑缩放字号（macOS 也支持 `⌘` + 滚轮与捏合）；拖选文字即可复制。

## 配置文件

主机与设置以明文 JSON 存放，默认目录：

| 平台 | 路径 |
|---|---|
| macOS | `~/Library/Application Support/keyterm/` |
| Windows | `%APPDATA%\keyterm\` |
| Linux | `$XDG_CONFIG_HOME/keyterm/`（默认 `~/.config/keyterm/`） |

- `hosts.json`：主机列表（含可选 `password` / `passphrase` 字段）
- `settings.json`：外观、字体、连接模式、历史提示、界面语言与当前配置文件
- `ipc.token`：单实例通信令牌

> **安全提示**：Keyterm 按明文设计保存配置，包括你选择记住的密码与私钥口令。Unix 下配置文件权限自动收紧为 `0600`、配置目录为 `0700`。密码不会出现在 `ssh` 命令行参数或进程列表中，但请妥善保护配置目录，勿将含真实凭据的 `hosts.json` 提交到公开仓库。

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
