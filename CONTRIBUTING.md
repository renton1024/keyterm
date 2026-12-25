# 贡献指南

感谢你为 Keyterm 贡献代码、文档或问题反馈。

## 开发环境

- Rust 1.85+（edition 2024），通过 [rustup](https://rustup.rs/) 安装
- 无需额外 C/C++ 工具链：SSH 加密后端为 `ring`，不依赖 cmake / OpenSSL

## 提交前检查

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

CI 会在 macOS / Linux / Windows 上执行同样的检查，并运行 `python3 -m unittest discover -s scripts` 验证发版脚本，以及 `cargo deny`、`cargo audit` 与 `cargo llvm-cov` 覆盖率统计。

## 发布新版本

### 自动发布（推荐）

合并到 `main` 后，Release 工作流会读取**最近一个 `vX.Y.Z` tag 以来的提交**，按 [Conventional Commits](https://www.conventionalcommits.org/) 自动决定版本级别，生成 `CHANGELOG.md` 条目、更新 `Cargo.toml` / `Cargo.lock` / README 徽章，提交 `chore(release): vX.Y.Z [skip release]` 并打 tag，随后构建并发布三平台二进制包：

| 提交示例 | 版本级别 | 结果（以 `0.3.1` 为例） |
| --- | --- | --- |
| `feat(ssh): 支持代理转发` | minor | `0.4.0` |
| `fix: 修正光标位置` / `perf: 缓存字形` | patch | `0.3.2` |
| `feat!: 修改配置格式` 或正文含 `BREAKING CHANGE:` | major | `1.0.0` |
| 正文含 `Release-As: 1.2.3` | 指定版本 | `1.2.3`（优先级最高） |
| `docs:` / `chore:` / `ci:` / `test:` / `style:` | 不发布 | 仅运行 CI |

- 提交中带 `[skip release]` 或为 `chore(release):` 的自动发版提交会被忽略；由 `GITHUB_TOKEN` 推送的 commit / tag 不会触发新的工作流，因此不会循环。
- 若需要手动指定版本，仍可运行 `python3 scripts/bump_version.py X.Y.Z` 后自行打 tag 推送。

### 手动发布

在 GitHub 网页打开 **Actions → Release → Run workflow**（标签留空则取 `v<Cargo.toml version>`），工作流会构建三平台二进制包并从 `CHANGELOG.md` 提取 Release 说明。`scripts/changelog_notes.py <tag>` 可本地预览生成的 Release 正文；`python3 scripts/auto_bump.py --dry-run` 可预览下一次自动发版会计算出的版本与变更。

## 代码结构

```text
src/
├── main.rs              # 入口、CLI 参数、窗口选项
├── app/                 # 应用状态、Action 分发、主视图
├── config.rs            # 明文 JSON 配置读写与设置
├── private_fs.rs        # 敏感文件与目录权限收紧（0600 / 0700）
├── embedded/            # 内置 SSH 客户端
│   ├── session.rs       # russh 会话、PTY、事件循环
│   ├── session_auth.rs  # 密码 / 私钥 / 证书 / agent 认证
│   ├── session_commands.rs # 独立 exec 通道（远端历史与 tmux）
│   ├── session_e2e.rs   # 进程内 SSH 服务器端到端测试
│   ├── known_hosts.rs   # known_hosts 校验与写回
│   ├── termwiz_screen.rs# termwiz Action → 屏幕网格解释器
│   ├── terminal.rs      # 终端绘制、选区、缩放、历史提示
│   ├── sftp.rs          # SFTP 上传
│   ├── tmux.rs          # tmux 命令构造与会话列表解析
│   └── history.rs       # 本机 / 远端历史读取与候选
├── i18n/                # 五语言 JSON 文案表（编译期内嵌）
├── i18n.rs              # 语言解析与 tr! / tf! / tfn! 宏
├── ui/                  # 各界面视图与弹窗
├── ipc.rs               # 单实例回环通信
├── ssh.rs               # 系统终端模式启动
├── ssh_config.rs        # OpenSSH config 导入
├── model.rs             # Host 模型与 SSH 参数生成
├── latency.rs           # 延迟探测与缓存
└── theme.rs             # 明暗主题
scripts/                 # .app 打包、版本 bump、Release 说明提取与测试
```

## 提交与 PR

1. 从 `main` 创建特性分支，保持改动聚焦于单一目标
2. 为新功能或修复补充单元测试，并确保 `cargo clippy --all-targets -- -D warnings` 零警告
3. 提交信息遵循 Conventional Commits 格式（自动发版依据），例如 `feat: 支持 SFTP 文件夹上传`、`fix: 修正滚动区域光标位置`；纯文档 / CI / 重构类改动使用 `docs:` / `ci:` / `refactor:` 不会触发发版
4. 在 PR 中说明改动动机、验证方式以及是否影响配置文件格式

## 报告问题

使用 Issue 模板提供复现步骤、期望行为、实际行为以及系统 / Rust 版本。涉及连接问题时，请**隐去主机地址、用户名与凭据**；也请勿附上含真实密码的 `hosts.json`。

## 行为准则

保持尊重、友善与建设性；对事不对人，欢迎不同经验水平的参与者。
