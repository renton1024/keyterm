<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/assets/keyterm.png" width="112" alt="Keyterm logo" />
</p>

<h1 align="center">Keyterm</h1>

<p align="center"><strong>A native SSH host manager and terminal client — written entirely in Rust.</strong></p>

<p align="center">
  English · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/renton1024/keyterm/actions/workflows/ci.yml"><img src="https://github.com/renton1024/keyterm/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <img src="https://img.shields.io/badge/version-0.11.1-blue" alt="version 0.6.1" />
  <img src="https://img.shields.io/badge/rust-1.92%2B-orange" alt="Rust 1.92+" />
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey" alt="macOS, Windows, Linux" />
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license" />
</p>

---

Keep every SSH host in one place, double-click to connect, and get a real terminal with an embedded pure-Rust SSH client. No `ssh` binary, no Electron, no background daemon — just one fast native window on macOS, Windows, and Linux.

## Why Keyterm

| | |
|---|---|
| **Pure-Rust SSH, no external dependency** | Built on `russh` + `termwiz` with the `ring` crypto backend. `known_hosts` verification, password / private key / OpenSSH certificate / ssh-agent / keyboard-interactive auth, multi-hop jump hosts (`-J`), local / remote / dynamic SOCKS5 port forwarding (`-L` / `-R` / `-D`) and common `-o` options — all in-process. Prefer your usual `ssh`? Switch to system terminal mode anytime. |
| **A host tree that actually helps** | Resizable sidebar with groups, favorites, recent connections, instant search, live TCP latency badges, and one-click `~/.ssh/config` import. Pick a host with the keyboard or the mouse. |
| **A terminal, not a text box** | ANSI true color, 2000-line scrollback, xterm mouse reporting for `vim` / `tmux`, OSC 52 clipboard write-back, clickable OSC 8 hyperlinks, drag-to-select copy, smooth `Ctrl` / `⌘` + scroll zoom, multi-tab sessions, ghost-text command history suggestions, tmux session switching, keepalive and automatic reconnect after unexpected drops. |
| **Full SFTP side panel** | Browse remote directories alongside your shell with POSIX permissions, upload / download files and folders (with recursive traversal, resume and cancel), delete, rename, create directories, and monitor live transfer speed and ETA. Stays in sync with the terminal's working directory. |
| **Made to feel like yours** | System / light / dark appearance, configurable UI and monospace fonts, five UI languages (简体中文 / 繁體中文 / English / 日本語 / 한국어), multiple named JSON configs, and a single-instance launcher that accepts a host on the command line. |
| **Two independent native frontends** | [GPUI](https://gpui.rs) via [GPUI Kit](https://github.com/longbridge/gpui-kit) is the default frontend, built entirely with 75+ mature native widgets — dock, tabs, searchable selects, dialogs, tooltips, semantic themes — with no cpui code involved. The original [cpui](https://github.com/DEEIX-AI/cpui) immediate-mode frontend remains available as a completely separate implementation. Both share the same headless core (SSH, SFTP, terminal emulation, config, i18n, IPC). Switch between `GPUI` and `CPUI` in Settings → Appearance & Fonts → Rendering backend; the change restarts the window immediately. |

## Screenshots

<p align="center">
  <img src="https://raw.githubusercontent.com/renton1024/keyterm/main/docs/screenshots/01-hosts.png" width="960" alt="Keyterm host tree and overview" />
</p>
<p align="center"><sub>Resizable host tree with groups, favorites, recent connections and live latency</sub></p>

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

## Version status

See [CHANGELOG.md](CHANGELOG.md) for the full history and the badge above for the current version. Releases are published automatically from Conventional Commits pushed to `main`, and every release ships checksums (`SHA256SUMS.txt`) for all platform archives.

| Version | Highlights |
|---|---|
| **0.5.0** | Multi-hop jump hosts (`-J`), local / remote / SOCKS5 port forwarding and extra `-o` options in embedded SSH mode |
| **0.4.0** | SFTP redesigned as a right-side file manager with drag-and-drop upload, transfer speed and ETA |
| **0.3.3** | Removed hardcoded Chinese strings from the English UI |
| **0.3.2** | Private config file permissions (`0600` / `0700`), modularized session & i18n code with end-to-end SSH tests, CI supply-chain checks |

**Current scope to be aware of:**

- Both connection modes support multi-hop jump hosts (`-J`), local (`-L`), remote (`-R`) and dynamic SOCKS5 (`-D`) port forwarding, and common `-o` options (`ServerAliveInterval`, `ServerAliveCountMax`, `ConnectTimeout`, `IdentityFile`, `ProxyJump`, `LocalForward`, `RemoteForward`, `DynamicForward`, `User`, `HostName`, `Port`). Embedded mode rejects OpenSSH-only options such as `ProxyCommand`, X11 / agent forwarding, custom `UserKnownHostsFile` and `StrictHostKeyChecking=no`, and warns on cosmetic flags like `-C` / `-v` — never silently ignoring them. Switch to system terminal mode for full `ssh` compatibility.

## Install

Download a prebuilt package from [GitHub Releases](https://github.com/renton1024/keyterm/releases):

| Platform | Artifact |
|---|---|
| macOS (Apple Silicon) | `.dmg` / `.zip` containing `keyterm.app` |
| Windows (x86_64) | `.zip` with `keyterm.exe` |
| Linux (x86_64) | `.tar.gz` with `keyterm` |

Or build from source with Rust 1.92+ (edition 2024):

```bash
git clone https://github.com/renton1024/keyterm.git
cd keyterm
cargo build --release
```

On macOS, GPUI compiles its Metal shaders at build time; if `xcrun metal --version` reports a missing Metal Toolchain, install it once with `xcodebuild -downloadComponent MetalToolchain`. On Debian / Ubuntu, install the X11 and Wayland development libraries first: `sudo apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev libfontconfig1-dev`.

The binary is written to `target/release/keyterm` (`target/release/keyterm.exe` on Windows).

### macOS `.app` bundle

```bash
./scripts/package_macos.sh
```

Builds the release binary and creates `dist/keyterm.app` with the app icon and version metadata, then reveals it in Finder without launching it. Drag it into `/Applications` to install.

### Publishing a release

Push a `v*` tag or open **Actions → Release → Run workflow** on GitHub (leave `tag` empty to use `v<Cargo.toml version>`; optional draft / pre-release / overwrite). Push to `main` runs `scripts/auto_bump.py` to derive the next version, update `CHANGELOG.md` and README badges, and tag the release automatically. `scripts/bump_version.py <X.Y.Z>` is available for manual version bumps.

## Usage

```bash
keyterm                  # launch (or focus the existing window)
keyterm <alias|host>     # connect to a host in the existing window
keyterm --list           # list saved hosts
keyterm --help           # show help
keyterm --version        # show version
```

### Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `⌘N` / `⌘E` / `⌘⌫` | Add / edit / delete host |
| `⌘F` / `⌘R` | Search hosts / refresh latency |
| `⌘C` / `⌘,` | Copy SSH command / open settings |
| `↑↓ / ←→ / Enter` | Navigate the host tree and connect |
| `⌘T` / `⌘⇧T` | Switch / create tmux session (terminal open) |
| `⌘⇧S` | Toggle the SFTP side panel (terminal open) |
| `⌘W` | Close the active terminal session |
| `⌘0` | Reset terminal font size |
| `↑↓ / Tab / → / Esc` | Choose / accept / dismiss history suggestions |

Hold `Ctrl` and scroll in the terminal for continuous font zoom (on macOS `⌘` + scroll and pinch work too); drag to select text and copy it.

## Features in detail

<details>
<summary>Host management</summary>

- Full create / read / update / delete with validation, notes, groups, favorites and usage stats (`last_used`, `connect_count`).
- Resizable left tree with **All / Favorites / Groups / Recent** views and keyboard navigation.
- Instant search, live TCP latency probing (`⌘R` or automatic), and private-key status hints (missing / insecure permissions / invalid).
- Import `~/.ssh/config` (or any file) with Host / Match / Include handling, plus JSON import/export with automatic deduplication.
- Atomic writes with a `.bak` backup on every save, and multiple named config files selectable from Settings.

</details>

<details>
<summary>Embedded SSH & terminal</summary>

- `known_hosts` verification with hashed entries, wildcards and SHA256 fingerprint confirmation before trusting a new host.
- Authentication: password, private key (including encrypted keys), OpenSSH certificate, ssh-agent, and keyboard-interactive (e.g. 2FA).
- Multi-tab sessions with ANSI true color, 2000-line scrollback, xterm mouse reporting (`1000` / `1002` / `1003`, SGR / X10 / UTF-8), OSC 52 clipboard write-back & query, clickable OSC 8 hyperlinks, focus events, OSC 7 working-directory tracking, drag-to-select copy (`Shift` overrides mouse reporting), continuous font zoom, and `Ctrl+R` / `Ctrl+A..Z` passthrough.
- Configurable SSH keepalive (`ServerAliveInterval` / `ServerAliveCountMax`) plus exponential-backoff automatic reconnect after unexpected disconnects, with SFTP, tmux and port-forward channels rebuilt on the new session.
- Command history suggestions as ghost text: local `bash` / `zsh` / `fish` history and remote shell history fetched over a separate SSH channel.
- Multi-hop `ProxyJump` chains establish `direct-tcpip` tunnels through each bastion; `-L` / `-R` / `-D` forwarders stay active for the lifetime of the session and report their listening addresses in the terminal.
- One-click tmux session switcher, named session creation, in-list rename and a key-binding cheat sheet.
- System terminal fallback: macOS Terminal.app / iTerm2, Windows Terminal / PowerShell / cmd, Linux `gnome-terminal` / Konsole / xterm — use it for full `ssh` option compatibility (e.g. `ProxyCommand`, X11 / agent forwarding, compression).

</details>

<details>
<summary>SFTP side panel</summary>

- Persistent SFTP subsystem per SSH connection; opens next to the terminal and follows `cd` via OSC 7, with manual sync.
- Remote path input, breadcrumb navigation, parent / home shortcuts, sorted directory listing with type, size, POSIX permissions (`-rw-r--r--`, `drwxr-xr-x`) and modification time.
- Upload and download files or folders recursively: drag & drop local items from Finder / Explorer onto the panel, or use the toolbar / context menu. Both directions support resume from partial transfers, cancel at any time, and show overall progress, live transfer speed and ETA.
- Delete (recursive for directories, with confirmation), rename, create directory, and copy remote path from the file context menu.

</details>

<details>
<summary>Personalization & integration</summary>

- System / light / dark themes, UI and monospace font selection, text scale and UI zoom.
- Five UI languages, following the system locale by default and switchable at runtime.
- Single-instance IPC: relaunching focuses the existing window; `keyterm <alias|host>` opens a connection directly. Default port `47311`, overridable with `KEYTERM_IPC_PORT`.
- About dialog with version and bundled-component credits.

</details>

## Configuration & security

Hosts and settings are plain-text JSON stored in the platform config directory:

| Platform | Path |
|---|---|
| macOS | `~/Library/Application Support/keyterm/` |
| Windows | `%APPDATA%\keyterm\` |
| Linux | `$XDG_CONFIG_HOME/keyterm/` (default `~/.config/keyterm/`) |

- `hosts.json` — host list, including optional `password` / `passphrase` fields only when you choose to remember credentials.
- `settings.json` — appearance, fonts, connection mode, history suggestions, language and active config file.
- `ipc.token` — single-instance IPC token.

> **Security note**: Keyterm deliberately uses plain-text JSON. On Unix, config files and the config directory are restricted to `0600` and `0700`, and every save keeps a `.bak` copy. Passwords are never passed on the `ssh` command line or exposed in the process list, but please protect your config directory and never commit a `hosts.json` containing real credentials to a public repository.

## Tech stack

| Component | Purpose |
|---|---|
| [gpui-kit](https://github.com/longbridge/gpui-kit) | Default frontend: GPU window, 75+ mature native widgets, semantic light/dark themes |
| [cpui](https://github.com/DEEIX-AI/cpui) | Alternative frontend: immediate-mode CPU UI drawing (independent of GPUI) |
| [russh](https://github.com/Eugeny/russh) | Pure Rust SSH client (`ring` crypto backend) |
| [termwiz](https://github.com/wezterm/wezterm/tree/main/termwiz) | ANSI escape parsing and terminal screen state |
| [russh-sftp](https://github.com/Eugeny/russh-sftp) | SFTP subsystem and remote file management |
| [ssh2-config](https://github.com/messense/ssh2-config-rs) | OpenSSH config parsing |
| tokio | Async networking and session tasks |

## Development

```bash
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 -m unittest discover -s scripts
```

Issues and pull requests are welcome — please read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## License

[MIT](LICENSE) © 2026 renton
