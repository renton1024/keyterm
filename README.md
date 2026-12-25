<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/assets/keyterm.png" width="128" alt="Keyterm" />
</p>

<h1 align="center">Keyterm</h1>

<p align="center">
  English · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.3.1-blue" alt="version 0.3.1" />
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange" alt="Rust 1.85+" />
</p>

A native SSH host launcher and terminal client built in pure Rust on top of [cpui](https://github.com/DEEIX-AI/cpui).

Store your SSH login details (host, port, username, password, private key, certificate, jump host, extra arguments) and double-click a host to connect. It uses a built-in SSH client (`russh` + `termwiz`) by default, with an option to switch to your system terminal. Available on macOS / Windows / Linux.

## Features

- **Host management**: full CRUD, groups, favorites, recent connections, search, live latency probing
- **Two connection modes**
  - Embedded client: pure Rust (`russh` + `termwiz`), no external `ssh` binary required; `known_hosts` verification (hashed, wildcard, SHA256 fingerprint confirmation), password / private key / certificate / ssh-agent / keyboard-interactive authentication, multiple session tabs
  - System terminal: macOS Terminal.app / iTerm2, Windows cmd/PowerShell, Linux terminal emulators
- **Built-in terminal experience**: ANSI true color, 2000-line scrollback, drag-to-select copy, smooth continuous Ctrl/⌘ + scroll font zoom, Ctrl+R and Ctrl+A..Z passthrough, automatic focus and scroll-to-bottom after login
- **Command history suggestions**: lightweight popup populated from local `bash_history` / `zsh_history` / fish history and remote shell history (↑↓ to select, Tab/→ to accept, Esc to dismiss)
- **SFTP upload**: upload individual files, multiple files, or entire folders to a remote directory from a connected session, creating directories recursively while preserving relative paths, with progress feedback
- **tmux integration**: one-click switching between remote tmux sessions, one-click session creation, and a tmux keybinding cheat sheet from the bottom-left status bar (`⌘T` / `⌘⇧T`)
- **OpenSSH config import**: parse `~/.ssh/config` or any OpenSSH config file via `ssh2-config`, with `Host` / `Match` / `Include`, first-match-wins semantics, port forwarding, and `ProxyJump`
- **Themes & settings**: system / light / dark appearance, configurable UI and monospace fonts, terminal font size, history suggestions; switch between and import/export JSON host configuration files
- **Localization**: follows your system language by default; supports 简体中文 / 繁體中文 / English / 日本語 / 한국어, switchable at runtime in settings
- **Single instance**: launching again focuses the existing window; connect directly to a host from the command line

## Installation

Requires Rust 1.85+ (edition 2024).

```bash
git clone https://github.com/renton1024/keyterm.git
cd keyterm
cargo build --release
```

The binary is written to `target/release/keyterm` (`target/release/keyterm.exe` on Windows).

### macOS `.app` bundle

```bash
./scripts/package_macos.sh
```

This builds the release binary and creates `dist/keyterm.app` (with the application icon and version metadata), then reveals it in Finder without launching the app. Drag it into `/Applications` to install.

### Publishing a release (GitHub)

Open **Actions → Release → Run workflow** on GitHub, optionally enter a tag (defaults to `v<version in Cargo.toml>`), choose draft / pre-release if needed, and run it. The workflow builds macOS (`.app` in `.zip` and `.dmg`), Windows (`.zip`), and Linux (`.tar.gz`) packages and publishes them as a GitHub Release with generated release notes. Pushing a `v*` tag triggers the same workflow automatically.

For development:

```bash
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Usage

```bash
keyterm                  # launch (or focus the existing window)
keyterm <alias|host>     # connect to a host (reusing the existing window)
keyterm --list           # list saved hosts
keyterm --help           # show help
keyterm --version        # show version
```

### Window shortcuts

| Shortcut | Action |
|---|---|
| `⌘N` | Add host |
| `⌘F` | Search hosts |
| `⌘E` | Edit host |
| `⌘C` | Copy SSH command / selected terminal text |
| `⌘R` | Refresh connection latency |
| `⌘⌫` | Delete host |
| `⌘,` | Open settings |
| `⌘0` | Reset terminal font size |
| `⌘T` | Switch tmux session |
| `⌘⇧T` | Create tmux session |
| `↑↓ / ←→ / Enter` | Navigate the left host tree and connect |

Hold `Ctrl` and scroll in the terminal for continuous font zoom; drag to select text and copy it.

## Configuration

Hosts and settings are stored as plain-text JSON in:

| Platform | Path |
|---|---|
| macOS | `~/Library/Application Support/keyterm/` |
| Windows | `%APPDATA%\keyterm\` |
| Linux | `$XDG_CONFIG_HOME/keyterm/` (default `~/.config/keyterm/`) |

- `hosts.json`: host list (with optional `password` / `passphrase` fields)
- `settings.json`: appearance, fonts, connection mode, history suggestions, and other settings
- `ipc.token`: single-instance IPC token

> **Security note**: Keyterm intentionally stores configuration in plain text, including passwords and key passphrases if you choose to remember them. Passwords are never passed on the `ssh` command line or exposed in the process list, but please protect the permissions of your config files and never commit a `hosts.json` containing real credentials to a public repository.

The single-instance IPC port defaults to `47311` and can be overridden with `KEYTERM_IPC_PORT`.

## Tech stack

| Component | Purpose |
|---|---|
| [cpui](https://github.com/DEEIX-AI/cpui) | CPU-rendered immediate-mode UI |
| [russh](https://github.com/Eugeny/russh) | Pure Rust SSH client (ring crypto backend) |
| [termwiz](https://github.com/wezterm/wezterm/tree/main/termwiz) | ANSI escape parsing and terminal screen state |
| [russh-sftp](https://github.com/Eugeny/russh-sftp) | SFTP subsystem and file uploads |
| [ssh2-config](https://github.com/messense/ssh2-config-rs) | OpenSSH config parsing |
| tokio | Async networking and session tasks |

## Contributing

Issues and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) (中文) first.

## License

[MIT](LICENSE) © 2026 renton
