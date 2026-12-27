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
  <img src="https://img.shields.io/badge/version-0.12.2-blue" alt="版本 0.6.1" />
  <img src="https://img.shields.io/badge/rust-1.92%2B-orange" alt="Rust 1.92+" />
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="macOS, Windows, Linux" />
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license" />
</p>

---

把所有 SSH 主机集中管理，双击即连，用内置纯 Rust SSH 客户端打开一个真正的终端。不依赖系统 `ssh`、不用 Electron、不跑后台守护进程——macOS / Windows / Linux 上一个轻快的原生窗口。

## 为什么选 Keyterm

| | |
|---|---|
| **纯 Rust 内置 SSH，零外部依赖** | 基于 `russh` + `termwiz` 与 `ring` 加密后端：`known_hosts` 校验、密码 / 私钥 / OpenSSH 证书 / ssh-agent / keyboard-interactive 认证、多跳跳板机（`-J`）、本地 / 远程 / 动态 SOCKS5 端口转发（`-L` / `-R` / `-D`）与常用 `-o` 选项全部在进程内完成。习惯系统 `ssh` 的话，随时可切回系统终端模式。 |
| **真正好用的主机树** | 左侧可拖拽调整宽度，支持分组、收藏、最近连接、即时搜索、实时 TCP 延迟标记，以及一键导入 `~/.ssh/config`；鼠标与键盘都能选主机、直接连接。 |
| **是终端，不是文本框** | ANSI 真彩色、2000 行滚动历史、xterm 鼠标上报（`vim` / `tmux` 鼠标模式）、OSC 52 剪贴板写回、OSC 8 超链接点击、拖选复制、`Ctrl` / `⌘` + 滚轮无极平滑缩放、多标签会话、命令历史幽灵提示、tmux 会话切换，以及会话保活与意外断线自动重连。 |
| **完整 SFTP 侧边文件管理器** | 在终端旁浏览远端目录并查看 POSIX 权限，支持文件与文件夹的上传 / 下载（含目录递归、断点续传、随时取消）、删除、重命名、新建目录，实时显示传输速度与预计剩余时间；随终端当前目录自动同步。 |
| **细节完全可按喜好定制** | 跟随系统 / 浅色 / 深色外观，UI 与等宽字体可配，五种界面语言（简体中文 / 繁體中文 / English / 日本語 / 한국어），多份命名 JSON 配置，单实例启动还支持命令行直连主机。 |
| **两套完全独立的原生前端** | 默认使用 [GPUI](https://gpui.rs) + [GPUI Kit](https://github.com/longbridge/gpui-kit) 的 75+ 成熟原生控件（标签栏、可搜索下拉、对话框、提示气泡、语义主题等）构建界面，完全不经过 cpui；原有 [cpui](https://github.com/DEEIX-AI/cpui) 即时模式前端作为另一套独立实现保留。两套前端共用无头业务核心（SSH、SFTP、终端仿真、配置、多语言、IPC）。在「设置 → 外观与字体 → 绘制后端」中可切换 GPUI / CPUI，立即重启窗口生效。 |

## 界面预览

<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/01-hosts.png" width="960" alt="Keyterm 主机树与总览" />
</p>
<p align="center"><sub>可伸缩主机树：分组、收藏、最近连接与实时延迟</sub></p>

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
      <br /><sub>设置：连接模式、历史提示与快捷键速查</sub>
    </td>
  </tr>
</table>

<sub>以上截图来自连接本地演示 SSH 服务器时的真实界面，主机名、地址与输出内容仅作演示。</sub>

## 版本状况

完整变更记录见 [CHANGELOG.md](CHANGELOG.md)，当前版本以上方徽章为准。发布流程由推入 `main` 的 Conventional Commits 自动驱动版本号与更新日志，每个版本的各平台安装包均附带校验文件 `SHA256SUMS.txt`。

| 版本 | 亮点 |
|---|---|
| **0.5.0** | 内置 SSH 模式支持多跳跳板机（`-J`）、本地 / 远程 / SOCKS5 端口转发与额外 `-o` 参数 |
| **0.4.0** | SFTP 重构为右侧文件管理器：拖放上传、实时传输速度与预计剩余时间 |
| **0.3.3** | 清除英文界面中残留的硬编码中文 |
| **0.3.2** | 敏感配置权限收紧（`0600` / `0700`）、会话与翻译表模块化并补齐端到端 SSH 测试、CI 供应链检查 |

**当前能力边界（使用前需了解）：**

- 两种连接模式均支持多跳跳板机（`-J`）、本地（`-L`）、远程（`-R`）与动态 SOCKS5（`-D`）端口转发，以及常用 `-o` 选项（`ServerAliveInterval`、`ServerAliveCountMax`、`ConnectTimeout`、`IdentityFile`、`ProxyJump`、`LocalForward`、`RemoteForward`、`DynamicForward`、`User`、`HostName`、`Port`）。内置模式对 `ProxyCommand`、X11 / Agent 转发、自定义 `UserKnownHostsFile`、`StrictHostKeyChecking=no` 等 OpenSSH 专有选项会明确报错，对 `-C` / `-v` 等无实质影响的选项给出提示，绝不静默忽略；需要完整 `ssh` 兼容性时请切换到系统终端模式。

## 安装

从 [GitHub Releases](https://github.com/renton1024/keyterm/releases) 下载预构建包：

| 平台 | 安装包 |
|---|---|
| macOS（Apple Silicon） | `.dmg` / `.zip`，内含 `keyterm.app` |
| Windows（x86_64） | `.zip`，内含 `keyterm.exe` |
| Linux（x86_64） | `.tar.gz`，内含 `keyterm` |

或使用 Rust 1.92+（edition 2024）从源码构建：

```bash
git clone https://github.com/renton1024/keyterm.git
cd keyterm
cargo build --release
```

macOS 上 GPUI 会在构建期编译 Metal shader；若 `xcrun metal --version` 提示缺少 Metal Toolchain，执行一次 `xcodebuild -downloadComponent MetalToolchain` 即可。Debian / Ubuntu 构建前需安装 X11 与 Wayland 开发库：`sudo apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev libfontconfig1-dev`。

构建产物位于 `target/release/keyterm`（Windows 为 `target/release/keyterm.exe`）。

### macOS `.app` 打包

```bash
./scripts/package_macos.sh
```

该脚本编译 release 版本并生成 `dist/keyterm.app`（含应用图标与版本信息），随后在访达中定位到该包但不会自动启动程序；将 `.app` 拖入「应用程序」即可安装。

### 发布新版本

推送 `v*` 标签，或在 GitHub 打开 **Actions → Release → Run workflow**（`tag` 留空则使用 `v<Cargo.toml 版本号>`，可选草稿 / 预发布 / 覆盖已有 Release）。推送到 `main` 时，`scripts/auto_bump.py` 会根据提交信息自动确定下一版本、更新 `CHANGELOG.md` 与 README 徽章并打标签；手动同步版本号可用 `scripts/bump_version.py <X.Y.Z>`。

## 用法

```bash
keyterm                  # 启动（或唤起已有窗口）
keyterm <别名|地址>       # 连接指定主机（复用已有窗口）
keyterm --list           # 列出已保存的主机
keyterm --help           # 显示帮助
keyterm --version        # 显示版本
```

### 快捷键

| 快捷键 | 功能 |
|---|---|
| `⌘N` / `⌘E` / `⌘⌫` | 新增 / 编辑 / 删除主机 |
| `⌘F` / `⌘R` | 搜索主机 / 刷新连接延迟 |
| `⌘C` / `⌘,` | 复制 SSH 命令 / 打开设置 |
| `↑↓ / ←→ / 回车` | 浏览左侧主机树并连接 |
| `⌘T` / `⌘⇧T` | 切换 / 新建 tmux 会话（终端打开时） |
| `⌘⇧S` | 开关 SFTP 侧边面板（终端打开时） |
| `⌘W` | 关闭当前终端会话 |
| `⌘0` | 恢复终端默认字号 |
| `↑↓ / Tab / → / Esc` | 选择 / 接受 / 收起历史命令提示 |

终端内按住 `Ctrl` + 滚轮可无极平滑缩放字号（macOS 也支持 `⌘` + 滚轮与捏合）；拖选文字即可复制。

## 功能详情

<details>
<summary>主机管理</summary>

- 完整增删改查与字段校验，支持备注、分组、收藏及使用统计（最近连接时间、连接次数）。
- 左侧可伸缩树形面板：全部 / 收藏 / 分组 / 最近连接，支持键盘导航。
- 即时搜索、TCP 延迟探测（`⌘R` 或自动刷新）、私钥状态提示（缺失 / 权限过宽 / 无效）。
- 导入 `~/.ssh/config` 或任意文件（支持 Host / Match / Include），以及 JSON 导入导出与自动去重。
- 原子写入并在每次保存时保留 `.bak` 备份；设置页可切换多份命名配置文件。

</details>

<details>
<summary>内置 SSH 与终端</summary>

- `known_hosts` 校验：支持哈希条目与通配符，首次连接展示 SHA256 指纹供确认。
- 认证方式：密码、私钥（含加密私钥）、OpenSSH 证书、ssh-agent 与 keyboard-interactive（如二次验证）。
- 多标签会话：ANSI 真彩色、2000 行滚动历史、xterm 鼠标上报（`1000` / `1002` / `1003`，SGR / X10 / UTF-8 编码）、OSC 52 剪贴板写回与查询、OSC 8 超链接点击、焦点事件、OSC 7 工作目录跟踪、拖选复制（按住 `Shift` 可临时恢复选区）、无极字号缩放，`Ctrl+R` 与 `Ctrl+A..Z` 快捷键透传。
- 可配置 SSH 保活（`ServerAliveInterval` / `ServerAliveCountMax`）与意外断线后的指数退避自动重连，重连后自动重建 SFTP、tmux 与端口转发通道。
- 命令历史幽灵提示：读取本机 `bash` / `zsh` / `fish` 历史，并通过独立 SSH 通道静默获取远端历史。
- 多跳 `ProxyJump` 通过每一跳的 `direct-tcpip` 隧道串接；`-L` / `-R` / `-D` 转发器随会话存活，并在终端输出实际监听地址。
- 一键切换 / 按名称新建 tmux 会话、列表内重命名及快捷键速查。
- 系统终端回退模式：macOS Terminal.app / iTerm2、Windows Terminal / PowerShell / cmd、Linux `gnome-terminal` / Konsole / xterm；需要完整 `ssh` 选项兼容性（如 `ProxyCommand`、X11 / Agent 转发、压缩）时使用。

</details>

<details>
<summary>SFTP 侧边面板</summary>

- 每条 SSH 连接复用一个持久 SFTP 子系统会话；面板在终端右侧打开，随 `cd`（OSC 7）自动同步目录，也支持手动同步。
- 远端路径输入、面包屑导航、上级 / 家目录快捷按钮，目录按类型与名称排序并显示大小、POSIX 权限（`-rw-r--r--`、`drwxr-xr-x`）与修改时间。
- 文件与文件夹双向传输：从访达 / 资源管理器拖放本地项目到面板上传，或从工具栏 / 右键菜单下载远端文件与目录（递归收集）；两个方向均支持断点续传与随时取消，并显示整体进度、实时速率与预计剩余时间。
- 删除（目录递归删除，带二次确认）、重命名、新建目录，以及文件右键菜单复制远端路径。

</details>

<details>
<summary>个性化与集成</summary>

- 跟随系统 / 浅色 / 深色主题，UI 与等宽字体、文字缩放与界面缩放均可调。
- 五种界面语言，默认跟随系统语言，可在设置中即时切换。
- 单实例 IPC：重复启动会唤起已有窗口，`keyterm <别名|地址>` 可直接连接指定主机；默认端口 `47311`，可通过 `KEYTERM_IPC_PORT` 覆盖。
- 左下角「关于」对话框展示版本号与内置组件信息。

</details>

## 配置与安全

主机与设置以明文 JSON 存放，默认目录：

| 平台 | 路径 |
|---|---|
| macOS | `~/Library/Application Support/keyterm/` |
| Windows | `%APPDATA%\keyterm\` |
| Linux | `$XDG_CONFIG_HOME/keyterm/`（默认 `~/.config/keyterm/`） |

- `hosts.json`：主机列表（仅在你主动勾选记住凭证时包含 `password` / `passphrase` 字段）
- `settings.json`：外观、字体、连接模式、历史提示、界面语言与当前配置文件
- `ipc.token`：单实例通信令牌

> **安全提示**：Keyterm 按明文 JSON 设计保存配置。Unix 下配置文件权限自动收紧为 `0600`、配置目录为 `0700`，每次保存还会保留 `.bak` 备份。密码不会出现在 `ssh` 命令行参数或进程列表中，但请妥善保护配置目录，勿将含真实凭据的 `hosts.json` 提交到公开仓库。

## 技术栈

| 组件 | 用途 |
|---|---|
| [gpui-kit](https://github.com/longbridge/gpui-kit) | 默认前端：GPU 窗口、75+ 成熟原生控件、语义化明暗主题 |
| [cpui](https://github.com/DEEIX-AI/cpui) | 备选前端：即时模式 CPU UI 绘制（与 GPUI 完全独立） |
| [russh](https://github.com/Eugeny/russh) | 纯 Rust SSH 客户端（`ring` 加密后端） |
| [termwiz](https://github.com/wezterm/wezterm/tree/main/termwiz) | ANSI 转义解析与终端屏幕状态 |
| [russh-sftp](https://github.com/Eugeny/russh-sftp) | SFTP 子系统与远端文件管理 |
| [ssh2-config](https://github.com/messense/ssh2-config-rs) | OpenSSH config 解析 |
| tokio | 异步网络与会话任务 |

## 开发与贡献

```bash
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 -m unittest discover -s scripts
```

欢迎提交 Issue 与 Pull Request，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可

[MIT](LICENSE) © 2026 renton
