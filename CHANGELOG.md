# Changelog

本文件记录 Keyterm 的显著变更，格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

## [0.12.3] - 2026-12-27

### Fixed

- **gpui**: keep terminal viewport constrained by footer layout

## [0.12.2] - 2026-12-27

### Fixed

- **gpui**: remove redundant terminal status row, consolidate into footer

## [0.12.1] - 2026-12-27

### Fixed

- **ssh**: display server welcome banner and login MOTD

## [0.12.0] - 2026-12-27

### Added

- **gpui**: add host key confirmation and auth prompt dialogs

## [0.11.1] - 2026-12-27

### Fixed

- **gpui**: restore vivid ANSI/256-color terminal output

## [0.11.0] - 2026-12-27

### Added

- **gpui**: add pronounced spring and staggered UI animations

## [0.10.0] - 2026-12-27

### Added

- close GPUI feature gaps and add visual port forwarding editor

## [0.9.5] - 2026-12-27

### Fixed

- **gpui**: install native app main menu to unblock macOS menu bar

## [0.9.4] - 2026-12-27

### Fixed

- **gpui**: size embedded terminal to viewport and resize with window

## [0.9.3] - 2026-12-27

### Fixed

- **gpui**: eliminate idle redraws and unify theme for a polished UI

## [0.9.2] - 2026-12-27

### Fixed

- **gpui**: defer view updates from event callbacks to restore all clicks

## [0.9.1] - 2026-12-27

### Fixed

- **gpui**: make double-click on host reliably start connection

## [0.9.0] - 2026-12-26

### Added

- **gpui**: migrate GPUI frontend to gpui-kit mature components

## [0.8.3] - 2026-12-26

### Fixed

- **ci**: drop deprecated libc::uint32_t import in vendored xattr

## [0.8.2] - 2026-12-26

### Fixed

- **ci**: patch xattr for libc without ENOATTR on Linux

## [0.8.1] - 2026-12-26

### Fixed

- **ci**: move TreeKey before test module and pin libc for xattr

## [0.8.0] - 2026-12-26

### Added

- **render**: build fully independent GPUI and cpui frontends

## [0.7.0] - 2026-12-26

### Added

- **render**: add GPUI as default rendering backend with cpui fallback

## [0.6.1] - 2026-12-26

### Fixed

- **terminal**: consume Tab in terminal so completion does not move focus

## [0.6.0] - 2026-12-26

### Added

- **sftp,terminal**: full remote file manager, mouse/OSC 52/8 and auto reconnect

## [0.5.0] - 2026-12-26

### Added

- **ssh**: support jump hosts, port forwarding and extra args in embedded mode

## [0.4.0] - 2026-12-25

### Added

- **sftp**: redesign as right-side file manager with drag-and-drop and transfer speed

## [0.3.3] - 2026-12-25

### Fixed

- **i18n**: remove hardcoded Chinese from English UI

## [0.3.2] - 2026-12-25

### Fixed

- **ci**: auto bump version from conventional commits
- **ci**: migrate to cargo-audit-install and fix Windows test import
- **ci**: gate platform-specific imports and make E2E test cross-platform
- **security**: restrict private config permissions and strengthen CI checks

### Changed

- **core**: modularize session and i18n tables with E2E SSH coverage

## [0.3.1] - 2026-12-25

### Added

- 多国语言支持：默认跟随系统语言，提供简体中文 / 繁體中文 / English / 日本語 / 한국어，设置页可即时切换
- 左下角状态栏「关于」按钮与关于对话框（应用图标、版本号、内置组件与 MIT 许可）
- 应用图标：深色圆角底上的蓝紫渐变 `K` 字标与光标条，提供 `assets/keyterm.png` / `.svg` / `.icns` / `.ico`，接入窗口图标与关于对话框
- 项目更名为 `keyterm`，补齐 README（英文默认 + 中文版）、LICENSE、贡献指南、GitHub Actions CI 与一键发布工作流（macOS `.app`/`.dmg`、Windows `.zip`、Linux `.tar.gz`）
- macOS `.app` 打包脚本 `scripts/package_macos.sh`：生成带图标与版本信息的 `dist/keyterm.app` 并在访达中定位

### 功能总览

- 内置 SSH 客户端（`russh` + `termwiz`），支持多标签会话、known_hosts 校验、密码 / 私钥 / 证书 / ssh-agent 认证
- 内置终端：ANSI 真彩色、滚动历史、拖选复制、Ctrl/⌘ + 滚轮无极平滑缩放、快捷键透传
- 命令历史提示（本机 bash / zsh / fish 历史与远端历史）
- SFTP 上传文件 / 文件夹到指定远端目录（`russh-sftp`）
- OpenSSH `~/.ssh/config` 导入（`ssh2-config`），支持 Host / Match / Include、转发与 ProxyJump
- tmux 会话切换、按名称新建、列表内重命名与快捷键速查
- 左侧可伸缩树形主机面板（全部 / 收藏 / 分组 / 最近连接）、连接延迟探测
- 系统终端模式与明文 JSON 配置管理、主题与字体设置、单实例 IPC
