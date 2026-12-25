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

CI 会在 macOS / Linux / Windows 上执行同样的检查。

## 代码结构

```text
src/
├── main.rs              # 入口、CLI 参数、窗口选项
├── app/                 # 应用状态、Action 分发、主视图
├── config.rs            # 明文 JSON 配置读写与设置
├── embedded/            # 内置 SSH 客户端
│   ├── session.rs       # russh 会话、认证、PTY、事件循环
│   ├── known_hosts.rs   # known_hosts 校验与写回
│   ├── termwiz_screen.rs# termwiz Action → 屏幕网格解释器
│   ├── terminal.rs      # 终端绘制、选区、缩放、历史提示
│   ├── sftp.rs          # SFTP 上传
│   ├── tmux.rs          # tmux 命令构造与会话列表解析
│   └── history.rs       # 本机 / 远端历史读取与候选
├── ui/                  # 各界面视图与弹窗
├── ipc.rs               # 单实例回环通信
├── ssh.rs               # 系统终端模式启动
├── ssh_config.rs        # OpenSSH config 导入
├── model.rs             # Host 模型与 SSH 参数生成
├── latency.rs           # 延迟探测与缓存
└── theme.rs             # 明暗主题
```

## 提交与 PR

1. 从 `main` 创建特性分支，保持改动聚焦于单一目标
2. 为新功能或修复补充单元测试，并确保 `cargo clippy --all-targets -- -D warnings` 零警告
3. 提交信息简洁清晰，例如 `feat: 支持 SFTP 文件夹上传`、`fix: 修正滚动区域光标位置`
4. 在 PR 中说明改动动机、验证方式以及是否影响配置文件格式

## 报告问题

使用 Issue 模板提供复现步骤、期望行为、实际行为以及系统 / Rust 版本。涉及连接问题时，请**隐去主机地址、用户名与凭据**；也请勿附上含真实密码的 `hosts.json`。

## 行为准则

保持尊重、友善与建设性；对事不对人，欢迎不同经验水平的参与者。
