<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/assets/keyterm.png" width="112" alt="Keyterm logo" />
</p>

<h1 align="center">Keyterm</h1>

<p align="center"><strong>A native SSH host manager and terminal client, written in pure Rust.</strong></p>

<p align="center">
  English · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/renton1024/keyterm/actions/workflows/ci.yml"><img src="https://github.com/renton1024/keyterm/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <img src="https://img.shields.io/badge/version-0.4.0-blue" alt="version 0.3.1" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange" alt="Rust 1.85+" />
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="macOS, Windows, Linux" />
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license" />
</p>

---

Keyterm keeps your SSH login details in one place and connects with a double-click. It ships with an embedded SSH client (`russh` + `termwiz`) so no external `ssh` binary is required, while still letting you fall back to your system terminal whenever you want.

## Screenshots

<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/01-hosts.png" width="960" alt="Keyterm host tree and overview" />
</p>
<p align="center"><sub>Host tree with groups, favorites, recent connections, and live latency</sub></p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/02-host-detail.png" width="100%" alt="Host details" />
      <br /><sub>Host details, login command and quick actions</sub>
    </td>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/03-terminal.png" width="100%" alt="Embedded terminal" />
      <br /><sub>Embedded terminal with ANSI colors and multiple session tabs</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/04-add-host.png" width="100%" alt="Add host dialog" />
      <br /><sub>Add / edit host: keys, jump host, port forwarding and credentials</sub>
    </td>
    <td width="50%" align="center">
      <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/05-settings.png" width="100%" alt="Settings" />
      <br /><sub>Settings: connection mode, history suggestions and shortcuts</sub>
    </td>
  </tr>
</table>

<sub>Screenshots were captured against a local demo SSH server; host names, addresses and output are illustrative.</sub>

## Highlights

| | |
|---|---|
| **Host management** | Full CRUD, groups, favorites, recent connections, instant search, live TCP latency probing, OpenSSH `~/.ssh/config` import |
| **Embedded SSH client** | Pure Rust (`russh` + `termwiz`): `known_hosts` verification (hashed, wildcard, SHA256 fingerprint prompt), password / private key / certificate / ssh-agent / keyboard-interactive authentication, multi-tab sessions |
| **System terminal mode** | Switch to macOS Terminal.app / iTerm2, Windows cmd / PowerShell, or your Linux terminal emulator |
| **Modern terminal** | ANSI true color, 2000-line scrollback, drag-to-select copy, smooth continuous Ctrl/⌘ + scroll font zoom, Ctrl+R and Ctrl+A..Z passthrough, auto-focus and scroll-to-bottom after login |
| **Productivity** | Local + remote command history suggestions (ghost preview), SFTP file and folder upload, one-click tmux session switching / creation / cheat sheet |
| **Personalization** | System / light / dark themes, configurable UI and monospace fonts, five UI languages (简体中文 / 繁體中文 / English / 日本語 / 한국어), multiple named JSON configuration files |
| **Single instance** | Relaunching focuses the existing window; open a connection directly from the command line |

## Installation

Download a ready-made package from [GitHub Releases](https://github.com/renton1024/keyterm/releases) (macOS `.dmg` / `.zip`, Windows `.zip`, Linux `.tar.gz`, with `SHA256SUMS.txt`), or build from source with Rust 1.85+ (edition 2024):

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

This builds the release binary and creates `dist/keyterm.app` with the application icon and version metadata, then reveals it in Finder without launching it. Drag it into `/Applications` to install.

### Publishing a release (GitHub)

Open **Actions → Release → Run workflow** on GitHub, optionally enter a tag (defaults to `v<version in Cargo.toml>`), choose draft / pre-release if needed, and run it. The workflow builds all three platforms and publishes a GitHub Release with notes generated from `CHANGELOG.md`. Pushing a `v*` tag triggers the same workflow automatically. `scripts/bump_version.py <X.Y.Z>` keeps version numbers in sync.

For development:

```bash
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 -m unittest discover -s scripts
```

## Usage

```bash
keyterm                  # launch (or focus the existing window)
keyterm <alias|host>     # connect to a host (reusing the existing window)
keyterm --list           # list saved hosts
keyterm --help           # show help
keyterm --version        # show version
```

### Keyboard shortcuts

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

Hold `Ctrl` and scroll in the terminal for continuous font zoom (on macOS `⌘` + scroll and pinch work too); drag to select text and copy it.

## Configuration

Hosts and settings are stored as plain-text JSON in:

| Platform | Path |
|---|---|
| macOS | `~/Library/Application Support/keyterm/` |
| Windows | `%APPDATA%\keyterm\` |
| Linux | `$XDG_CONFIG_HOME/keyterm/` (default `~/.config/keyterm/`) |

- `hosts.json`: host list (with optional `password` / `passphrase` fields)
- `settings.json`: appearance, fonts, connection mode, history suggestions, language, active config file
- `ipc.token`: single-instance IPC token

> **Security note**: Keyterm intentionally stores configuration in plain text, including passwords and key passphrases if you choose to remember them. On Unix, config files are restricted to `0600` and the config directory to `0700`. Passwords are never passed on the `ssh` command line or exposed in the process list, but please protect your config directory and never commit a `hosts.json` containing real credentials to a public repository.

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

Issues and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## License

[MIT](LICENSE) © 2026 renton
