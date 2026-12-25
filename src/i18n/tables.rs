//! 各语言翻译表；键为默认简体中文原文。由翻译清单生成，所有语言键集合必须一致。

use super::Lang;

pub(super) fn lookup(lang: Lang, key: &str) -> &'static str {
    match lang {
        Lang::En => en(key),
        Lang::ZhCn => zh_cn(key),
        Lang::ZhTw => zh_tw(key),
        Lang::Ja => ja(key),
        Lang::Ko => ko(key),
    }
}

#[cfg(test)]
pub(super) fn keys(_lang: Lang) -> &'static [&'static str] {
    &[
        "\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n",
        "\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n",
        "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n",
        "\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n",
        "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n",
        "10 秒",
        "20 秒",
        "30 秒",
        "5 秒",
        "Keyterm 图标",
        "Prefix + Ctrl+方向键",
        "Prefix + 方向键",
        "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）",
        "SFTP 上传",
        "SFTP 上传文件 / 文件夹到远端",
        "SSH 连接",
        "SSH 连接超时",
        "Terminal.app（默认）",
        "UI 框架：cpui (github.com/DEEIX-AI/cpui)",
        "example.com 或 192.168.1.10",
        "iTerm2（需授权）",
        "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi",
        "keyboard-interactive 认证失败",
        "keyboard-interactive 认证轮次过多",
        "tmux attach -t <名>",
        "tmux kill-session -t <名>",
        "tmux new -s <名>",
        "tmux 会话",
        "tmux 快捷键速查",
        "tmux 改名失败（退出码 {status}）",
        "{err}；已以空列表启动",
        "{identity}（文件不存在）",
        "{identity}（权限过宽）",
        "{identity}（路径无效）",
        "{} 分钟前",
        "{} 天前",
        "{} 小时前",
        "{} 窗口",
        "↑↓ / 回车",
        "★ 已收藏",
        "☆ 收藏",
        "⚠ 服务器主机密钥已变更",
        "✓ 上传完成：{files} 个文件，{}",
        "✗ 上传失败：{err}",
        "「{}」({}) 将从配置中移除，此操作不可撤销。",
        "上下分屏（水平切分）",
        "上传文件到远端主机",
        "上次指纹：{old}",
        "下一个 / 上一个窗口",
        "不可达",
        "不是有效的主机配置文件: {e}",
        "与左 / 右窗格交换位置",
        "主机列表",
        "主机地址",
        "主机地址包含非法字符",
        "主机已删除",
        "主机已更新",
        "主机已添加",
        "主题外观",
        "仅当私钥已加密时填写",
        "仅本机历史文件",
        "仅远端主机历史",
        "从 {} 导入 {added} 台主机（跳过 {skipped} 条）",
        "从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）",
        "从未",
        "以列表选择窗口",
        "会话",
        "会话名称",
        "会话名称不能为空",
        "会话名称不能包含 . 、: 或控制字符",
        "会话结束",
        "例如 /tmp/uploads 或 . （远端家目录）",
        "例如：dev、logs、work",
        "例如：生产 / 开发 / 测试，留空为未分组",
        "例如：生产服务器",
        "保存",
        "保存配置失败 ({}): {e}",
        "信任并继续",
        "全部主机",
        "全部主机   {all_count}",
        "共 {} 个文件 · {}（文件夹将保留原有层级）",
        "关于 Keyterm",
        "关于 Keyterm（v{}）",
        "关闭",
        "关闭当前窗口",
        "关闭当前窗格",
        "关闭当前终端会话",
        "关闭指定会话",
        "关闭远端文件「{remote}」失败：{err}",
        "其他",
        "内置客户端",
        "内置客户端（内嵌终端）",
        "写入 {} 失败: {e}",
        "写入「{remote}」失败：{err}",
        "写入启动脚本失败: {e}",
        "写入配置失败 ({}): {e}",
        "分组",
        "分组   {group_children}",
        "分组 {}",
        "切换 tmux 会话（⌘T）",
        "切换 tmux 会话（需先在内嵌终端连接主机）",
        "切换上一个 / 下一个会话",
        "切换到该会话",
        "切换外观（跟随系统 / 浅色 / 深色）",
        "切换远端 tmux 会话",
        "列出全部会话",
        "列出并选择会话",
        "刚刚",
        "创建 Tokio 运行时失败",
        "创建 {} 失败: {e}",
        "创建并进入",
        "创建远端文件「{remote}」失败：{err}",
        "创建远端目录「{parent}」失败：{err}",
        "创建配置目录失败 ({}): {e}",
        "初始化 SFTP 会话失败：{err}",
        "删除",
        "删除这台主机？",
        "刷新",
        "刷新延迟",
        "加载主机配置文件",
        "加载其他配置…",
        "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。",
        "勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。",
        "历史命令提示",
        "历史来源",
        "原名称",
        "参数过多\n{USAGE}",
        "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增",
        "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录",
        "取消",
        "取消收藏",
        "只读解析并合并本机 OpenSSH 配置",
        "可选，便于区分用途",
        "名称",
        "名称不能包含 . 或 :",
        "名称不能包含 . 或 :；若同名会话已存在将直接接入",
        "后台上传",
        "向上 / 向下翻页",
        "启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}",
        "启动 shell 失败：{err}",
        "命令提示符",
        "在主机树中浏览与连接",
        "基于 Rust + cpui 的原生 SSH 终端启动器",
        "备注",
        "复制 ssh 命令",
        "复制 ssh 命令 / 打开设置",
        "复制命令",
        "复制完整 ssh 命令（⌘C）",
        "复制终端当前内容",
        "外观",
        "外观与字体",
        "大号（115%）",
        "字体",
        "完成",
        "密码与口令仅用于本次连接，不会保存到配置文件。",
        "导入 JSON",
        "导入 OpenSSH 配置文件",
        "导入 {added} 台主机（跳过 {skipped} 条无效记录）",
        "导入 ~/.ssh/config",
        "导入与导出",
        "导入主机配置",
        "导入其他 SSH 配置…",
        "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。",
        "导出 JSON",
        "导出主机配置",
        "导出失败 ({}): {e}",
        "将当前窗格移出为独立窗口",
        "尚未保存任何主机",
        "尚未选择本地文件或文件夹",
        "展开主机面板",
        "左右分屏（垂直切分）",
        "已切换到 tmux 会话「{name}」",
        "已切换回默认主机配置",
        "已加载配置「{}」（{} 台主机）",
        "已取消收藏",
        "已唤起运行中的 Keyterm",
        "已在内嵌终端连接「{}」",
        "已在系统终端中连接「{}」",
        "已复制 ssh 命令到剪贴板",
        "已复制终端内容到剪贴板",
        "已复制选中的终端文本",
        "已导出 {} 台主机到 {}",
        "已开始 SFTP 上传",
        "已恢复终端默认字号",
        "已收藏置顶",
        "已断开 · {reason}",
        "已有实例在运行，但无法与之通信；请关闭旧窗口后重试",
        "已记住凭证",
        "已记住登录密码，下次连接将自动登录",
        "已连接",
        "已重命名为「{new}」",
        "序列化设置失败: {e}",
        "序列化配置失败: {e}",
        "延迟",
        "开始上传",
        "开始选区 / 复制选区",
        "开源许可",
        "当前加载的主机配置文件",
        "当前平台暂不支持自动打开系统终端",
        "循环切换到下一个窗格",
        "快捷键",
        "恢复终端默认字号",
        "恢复终端默认字号 {} px（⌘0）；当前 {} px",
        "恢复默认",
        "恢复默认终端字号（⌘0）",
        "恢复默认配置",
        "打开 SFTP 通道失败：{err}",
        "打开 tmux 改名通道失败：{e}",
        "打开 tmux 查询通道失败：{e}",
        "打开会话通道失败：{err}",
        "打开所在目录",
        "执行 tmux list-sessions 失败：{e}",
        "执行 tmux rename-session 失败：{e}",
        "拒绝连接",
        "按方向切换窗格",
        "探测中…",
        "接入已有会话",
        "搜索主机 / 刷新延迟",
        "搜索主机…（⌘F）",
        "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示",
        "收藏主机",
        "收藏主机   {favorites_count}",
        "收藏后置顶显示",
        "收起主机面板",
        "断开并关闭该会话",
        "新名称",
        "新增 / 编辑 / 删除主机",
        "新增主机",
        "新增主机…",
        "新增主机到此分组…",
        "新增主机（⌘N）",
        "新建 tmux 会话",
        "新建 tmux 会话（⌘⇧T）",
        "新建 tmux 会话（需先在内嵌终端连接主机）",
        "新建会话",
        "新建指定名称的会话",
        "新建窗口",
        "无法启动终端 {terminal}: {e}",
        "无法打开 PowerShell: {e}",
        "无法打开 Terminal.app: {e}",
        "无法打开 Windows Terminal: {e}",
        "无法打开命令提示符: {e}",
        "无法确定 known_hosts 所在目录",
        "无法调用 iTerm2: {e}",
        "显示 tmux 内置快捷键帮助",
        "显示时钟",
        "显示窗格编号",
        "暂时收起历史候选框",
        "更新 {} 失败: {e}",
        "替换配置失败 ({}): {e}",
        "最大化 / 还原当前窗格",
        "最近连接",
        "最近连接主机   {}",
        "服务器要求交互式认证",
        "未保存",
        "未分组",
        "未分组   {}",
        "未找到 APPDATA 环境变量",
        "未找到 HOME 环境变量",
        "未找到 {}，无需导入",
        "未找到 ~/.ssh/config",
        "未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）",
        "未找到用户主目录",
        "本启动器中的主机别名，或 user@host:port",
        "本机 + 远端主机",
        "标准（100%）",
        "校验主机密钥",
        "正在上传 {file} · {} / {}（{}%）",
        "正在准备上传 {files} 个文件（{}）…",
        "正在探测延迟…",
        "正在新建 tmux 会话「{name}」",
        "正在读取远端 tmux 会话…",
        "没有找到可上传的文件或文件夹",
        "浅色",
        "深色",
        "清空",
        "清空已保存的密码与私钥口令",
        "清除已保存凭证",
        "滚动与复制",
        "版本 {}",
        "特大（130%）",
        "用户 {user}",
        "用户取消认证",
        "用户名",
        "用户名包含非法字符",
        "界面字体",
        "界面文字大小",
        "界面缩放",
        "界面语言",
        "留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519",
        "留空则使用当前系统用户",
        "留空则使用私钥 / ssh-agent 认证",
        "留空则连接时输入；填写后自动登录",
        "登录",
        "登录凭证（可选）",
        "登录命令",
        "登录密码",
        "确认",
        "确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。",
        "私钥口令",
        "私钥口令（可选）",
        "私钥文件不存在，请检查路径",
        "私钥权限过宽，建议执行 chmod 600",
        "私钥路径不是有效文件",
        "移除该项",
        "窗口",
        "窗格",
        "立即连接到该主机",
        "端口",
        "端口需为 1–65535 的数字",
        "端口需在 1–65535 之间",
        "粘贴最近一次复制的内容",
        "系统文字大小",
        "系统终端 + ssh 命令",
        "系统默认",
        "紧凑（90%）",
        "终端字号",
        "终端程序",
        "终端等宽字体",
        "编辑…",
        "编辑主机",
        "脱离当前会话（保持后台运行）",
        "自动探测",
        "自动探测延迟（启动与每 30 秒刷新）",
        "苹方 / PingFang SC",
        "解析 {} 失败: {e}",
        "解析配置失败 ({}): {e}",
        "认证中",
        "认证响应数量不匹配",
        "认证失败：密码错误或服务器拒绝登录",
        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）",
        "记住此密码（明文保存到当前主机配置，下次自动登录）",
        "记住首项输入（明文保存到当前主机配置）",
        "设置与数据",
        "设置与数据导入导出（⌘,）",
        "设置脚本权限失败: {e}",
        "证书 / 密钥",
        "证书 / 私钥路径",
        "证书路径不能包含换行符",
        "语言",
        "请先在内嵌终端连接主机",
        "请填写主机名称",
        "请填写主机地址",
        "请求 PTY 失败：{err}",
        "读取 OpenSSH 证书 {cert_path} 失败：{e}",
        "读取 {} 失败: {e}",
        "读取「{}」失败：{err}",
        "读取会话失败：{err}",
        "读取失败 ({}): {e}",
        "读取本地文件「{}」失败：{err}",
        "读取私钥 {} 失败：{err}",
        "读取配置失败 ({}): {e}",
        "读取配置失败: {}",
        "调整窗格大小",
        "调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app",
        "跟随系统",
        "跳板机",
        "跳板机包含非法字符",
        "跳板机（可选）",
        "跳转到指定编号窗口",
        "输入 {}@{} 的密码",
        "输入命令时自动提示历史命令（灰色预览）",
        "输入密码后按回车登录",
        "输入新的会话名称",
        "进入 tmux 命令提示符",
        "进入复制 / 滚动模式",
        "远端暂无 tmux 会话，可点击下方「新建会话」启动",
        "远端目录「{base}」不存在或不可访问：{err}",
        "远端目标目录",
        "连接",
        "连接中",
        "连接凭证",
        "连接失败：{err}",
        "连接方式",
        "连接次数",
        "连接超时（{connect_timeout} 秒）",
        "退出复制模式",
        "选择一台主机开始连接",
        "选择并接受历史命令提示",
        "选择文件…",
        "选择文件夹…",
        "选择私钥文件",
        "选择要上传的文件",
        "选择要上传的文件夹（含子目录）",
        "配置与数据",
        "重命名 tmux 会话",
        "重命名会话",
        "重命名失败：{err}",
        "重命名当前会话",
        "重命名当前窗口",
        "重新加载 tmux.conf",
        "重新探测连接延迟（⌘R）",
        "附加参数",
        "额外 SSH 参数中的引号未闭合",
        "额外 SSH 参数包含不允许的 shell 字符",
        "额外 SSH 参数（可选）",
        "首次连接该主机，请确认主机密钥指纹",
        "默认密钥",
    ]
}

fn en(key: &str) -> &'static str {
    match key {
        "\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n" => {
            "\r\n\x1b[31m[SFTP upload failed: {err}]\x1b[0m\r\n"
        }
        "\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n" => {
            "\r\n\x1b[90m[SFTP upload complete: {files} files, {} bytes]\x1b[0m\r\n"
        }
        "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n" => {
            "\x1b[31mConnection refused: server host key revoked (@revoked, {})\x1b[0m\r\n"
        }
        "\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n" => {
            "\x1b[33mFailed to write known_hosts: {err}\x1b[0m\r\n"
        }
        "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n" => {
            "\x1b[90mKeyterm built-in client · connecting to {}@{}:{}\x1b[0m\r\n"
        }
        "10 秒" => "10 s",
        "20 秒" => "20 s",
        "30 秒" => "30 s",
        "5 秒" => "5 s",
        "Keyterm 图标" => "Keyterm icon",
        "Prefix + Ctrl+方向键" => "Prefix + Ctrl+Arrow",
        "Prefix + 方向键" => "Prefix + Arrow",
        "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）" => {
            "Prefix defaults to Ctrl+B (Ctrl+A if set -g prefix C-a is configured)"
        }
        "SFTP 上传" => "SFTP Upload",
        "SFTP 上传文件 / 文件夹到远端" => "SFTP: upload files / folders to remote host",
        "SSH 连接" => "SSH Connection",
        "SSH 连接超时" => "SSH connect timeout",
        "Terminal.app（默认）" => "Terminal.app (default)",
        "UI 框架：cpui (github.com/DEEIX-AI/cpui)" => {
            "UI framework: cpui (github.com/DEEIX-AI/cpui)"
        }
        "example.com 或 192.168.1.10" => "example.com or 192.168.1.10",
        "iTerm2（需授权）" => "iTerm2 (requires permission)",
        "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi" => {
            "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux not installed' >&2; fi"
        }
        "keyboard-interactive 认证失败" => "keyboard-interactive authentication failed",
        "keyboard-interactive 认证轮次过多" => "Too many keyboard-interactive rounds",
        "tmux attach -t <名>" => "tmux attach -t <name>",
        "tmux kill-session -t <名>" => "tmux kill-session -t <name>",
        "tmux new -s <名>" => "tmux new -s <name>",
        "tmux 会话" => "tmux Sessions",
        "tmux 快捷键速查" => "tmux Keybinding Cheat Sheet",
        "tmux 改名失败（退出码 {status}）" => "tmux rename failed (exit code {status})",
        "{err}；已以空列表启动" => "{err}; started with an empty list",
        "{identity}（文件不存在）" => "{identity} (file does not exist)",
        "{identity}（权限过宽）" => "{identity} (permissions too open)",
        "{identity}（路径无效）" => "{identity} (invalid path)",
        "{} 分钟前" => "{} min ago",
        "{} 天前" => "{} days ago",
        "{} 小时前" => "{} hours ago",
        "{} 窗口" => "{} windows",
        "↑↓ / 回车" => "↑↓ / Enter",
        "★ 已收藏" => "★ Favorited",
        "☆ 收藏" => "☆ Favorite",
        "⚠ 服务器主机密钥已变更" => "⚠ Server host key has changed",
        "✓ 上传完成：{files} 个文件，{}" => "✓ Upload complete: {files} files, {}",
        "✗ 上传失败：{err}" => "✗ Upload failed: {err}",
        "「{}」({}) 将从配置中移除，此操作不可撤销。" => {
            "\"{}\" ({}) will be removed from the configuration. This cannot be undone."
        }
        "上下分屏（水平切分）" => "Split horizontally (top / bottom)",
        "上传文件到远端主机" => "Upload files to the remote host",
        "上次指纹：{old}" => "Previous fingerprint: {old}",
        "下一个 / 上一个窗口" => "Next / previous window",
        "不可达" => "Unreachable",
        "不是有效的主机配置文件: {e}" => "Not a valid hosts config file: {e}",
        "与左 / 右窗格交换位置" => "Swap pane with left / right",
        "主机列表" => "Hosts",
        "主机地址" => "Host",
        "主机地址包含非法字符" => "Host address contains invalid characters",
        "主机已删除" => "Host deleted",
        "主机已更新" => "Host updated",
        "主机已添加" => "Host added",
        "主题外观" => "Theme appearance",
        "仅当私钥已加密时填写" => "Only needed if the private key is encrypted",
        "仅本机历史文件" => "Local history files only",
        "仅远端主机历史" => "Remote host history only",
        "从 {} 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "Imported {added} hosts from {} ({skipped} skipped)"
        }
        "从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "Imported {added} hosts from ~/.ssh/config ({skipped} skipped)"
        }
        "从未" => "Never",
        "以列表选择窗口" => "List and select a window",
        "会话" => "Sessions",
        "会话名称" => "Session name",
        "会话名称不能为空" => "Session name cannot be empty",
        "会话名称不能包含 . 、: 或控制字符" => {
            "Session name cannot contain '.', ':' or control characters"
        }
        "会话结束" => "Session ended",
        "例如 /tmp/uploads 或 . （远端家目录）" => "e.g. /tmp/uploads or . (remote home)",
        "例如：dev、logs、work" => "e.g. dev, logs, work",
        "例如：生产 / 开发 / 测试，留空为未分组" => {
            "e.g. Prod / Dev / Test, leave empty for ungrouped"
        }
        "例如：生产服务器" => "e.g. Production server",
        "保存" => "Save",
        "保存配置失败 ({}): {e}" => "Failed to save config ({}): {e}",
        "信任并继续" => "Trust and continue",
        "全部主机" => "All Hosts",
        "全部主机   {all_count}" => "All Hosts   {all_count}",
        "共 {} 个文件 · {}（文件夹将保留原有层级）" => {
            "{} files · {} (folder hierarchy preserved)"
        }
        "关于 Keyterm" => "About Keyterm",
        "关于 Keyterm（v{}）" => "About Keyterm (v{})",
        "关闭" => "Close",
        "关闭当前窗口" => "Close current window",
        "关闭当前窗格" => "Close current pane",
        "关闭当前终端会话" => "Close current terminal session",
        "关闭指定会话" => "Kill specified session",
        "关闭远端文件「{remote}」失败：{err}" => {
            "Failed to close remote file \"{remote}\": {err}"
        }
        "其他" => "Other",
        "内置客户端" => "Built-in client",
        "内置客户端（内嵌终端）" => "Built-in client (embedded terminal)",
        "写入 {} 失败: {e}" => "Failed to write {}: {e}",
        "写入「{remote}」失败：{err}" => "Failed to write \"{remote}\": {err}",
        "写入启动脚本失败: {e}" => "Failed to write launcher script: {e}",
        "写入配置失败 ({}): {e}" => "Failed to write config ({}): {e}",
        "分组" => "Groups",
        "分组   {group_children}" => "Groups   {group_children}",
        "分组 {}" => "Group {}",
        "切换 tmux 会话（⌘T）" => "Switch tmux session (⌘T)",
        "切换 tmux 会话（需先在内嵌终端连接主机）" => {
            "Switch tmux session (connect to a host in the embedded terminal first)"
        }
        "切换上一个 / 下一个会话" => "Switch to previous / next session",
        "切换到该会话" => "Switch to this session",
        "切换外观（跟随系统 / 浅色 / 深色）" => {
            "Toggle appearance (System / Light / Dark)"
        }
        "切换远端 tmux 会话" => "Switch remote tmux session",
        "列出全部会话" => "List all sessions",
        "列出并选择会话" => "List and select sessions",
        "刚刚" => "Just now",
        "创建 Tokio 运行时失败" => "Failed to create Tokio runtime",
        "创建 {} 失败: {e}" => "Failed to create {}: {e}",
        "创建并进入" => "Create and attach",
        "创建远端文件「{remote}」失败：{err}" => {
            "Failed to create remote file \"{remote}\": {err}"
        }
        "创建远端目录「{parent}」失败：{err}" => {
            "Failed to create remote directory \"{parent}\": {err}"
        }
        "创建配置目录失败 ({}): {e}" => "Failed to create config directory ({}): {e}",
        "初始化 SFTP 会话失败：{err}" => "Failed to initialize SFTP session: {err}",
        "删除" => "Delete",
        "删除这台主机？" => "Delete this host?",
        "刷新" => "Refresh",
        "刷新延迟" => "Refresh latency",
        "加载主机配置文件" => "Load hosts config file",
        "加载其他配置…" => "Load another config…",
        "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。" => {
            "Loading another config switches the active hosts file; all later edits are written to it. Settings always stay in the default directory."
        }
        "勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。" => {
            "Checked items are stored in plaintext in the current hosts config; you can clear them anytime in the host editor."
        }
        "历史命令提示" => "Command history suggestions",
        "历史来源" => "History source",
        "原名称" => "Current name",
        "参数过多\n{USAGE}" => "Too many arguments\n{USAGE}",
        "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增" => {
            "Double-click a host to connect · Drag divider to resize · ⌘F Search · ⌘N Add"
        }
        "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录" => {
            "Double-click any host in the left tree to open the embedded terminal and log in"
        }
        "取消" => "Cancel",
        "取消收藏" => "Remove favorite",
        "只读解析并合并本机 OpenSSH 配置" => {
            "Read-only parse and merge local OpenSSH config"
        }
        "可选，便于区分用途" => "Optional, to help distinguish hosts",
        "名称" => "Name",
        "名称不能包含 . 或 :" => "Name cannot contain '.' or ':'",
        "名称不能包含 . 或 :；若同名会话已存在将直接接入" => {
            "Name cannot contain '.' or ':'; an existing session with the same name will be attached"
        }
        "后台上传" => "Upload in background",
        "向上 / 向下翻页" => "Page up / down",
        "启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}" => {
            "Failed to start SFTP subsystem (server may not enable sftp): {err}"
        }
        "启动 shell 失败：{err}" => "Failed to start shell: {err}",
        "命令提示符" => "Command prompt",
        "在主机树中浏览与连接" => "Browse and connect in the host tree",
        "基于 Rust + cpui 的原生 SSH 终端启动器" => {
            "A native SSH terminal launcher built with Rust + cpui"
        }
        "备注" => "Notes",
        "复制 ssh 命令" => "Copy ssh command",
        "复制 ssh 命令 / 打开设置" => "Copy ssh command / Open settings",
        "复制命令" => "Copy command",
        "复制完整 ssh 命令（⌘C）" => "Copy full ssh command (⌘C)",
        "复制终端当前内容" => "Copy terminal contents",
        "外观" => "Appearance",
        "外观与字体" => "Appearance & Fonts",
        "大号（115%）" => "Large (115%)",
        "字体" => "Fonts",
        "完成" => "Done",
        "密码与口令仅用于本次连接，不会保存到配置文件。" => {
            "Password and passphrase are used only for this connection and are not saved to the config."
        }
        "导入 JSON" => "Import JSON",
        "导入 OpenSSH 配置文件" => "Import OpenSSH config file",
        "导入 {added} 台主机（跳过 {skipped} 条无效记录）" => {
            "Imported {added} hosts ({skipped} invalid entries skipped)"
        }
        "导入 ~/.ssh/config" => "Import ~/.ssh/config",
        "导入与导出" => "Import & Export",
        "导入主机配置" => "Import hosts config",
        "导入其他 SSH 配置…" => "Import another SSH config…",
        "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。" => {
            "Imports deduplicate by host + port + user; every save keeps a .bak backup."
        }
        "导出 JSON" => "Export JSON",
        "导出主机配置" => "Export hosts config",
        "导出失败 ({}): {e}" => "Export failed ({}): {e}",
        "将当前窗格移出为独立窗口" => "Break pane out into a window",
        "尚未保存任何主机" => "No hosts saved yet",
        "尚未选择本地文件或文件夹" => "No local files or folders selected",
        "展开主机面板" => "Expand host panel",
        "左右分屏（垂直切分）" => "Split vertically (left / right)",
        "已切换到 tmux 会话「{name}」" => "Switched to tmux session \"{name}\"",
        "已切换回默认主机配置" => "Switched back to the default hosts config",
        "已加载配置「{}」（{} 台主机）" => "Loaded config \"{}\" ({} hosts)",
        "已取消收藏" => "Removed from favorites",
        "已唤起运行中的 Keyterm" => "Activated the running Keyterm",
        "已在内嵌终端连接「{}」" => "Connected to \"{}\" in the embedded terminal",
        "已在系统终端中连接「{}」" => "Connected to \"{}\" in the system terminal",
        "已复制 ssh 命令到剪贴板" => "Copied ssh command to clipboard",
        "已复制终端内容到剪贴板" => "Copied terminal contents to clipboard",
        "已复制选中的终端文本" => "Copied selected terminal text",
        "已导出 {} 台主机到 {}" => "Exported {} hosts to {}",
        "已开始 SFTP 上传" => "SFTP upload started",
        "已恢复终端默认字号" => "Restored default terminal font size",
        "已收藏置顶" => "Favorited and pinned to top",
        "已断开 · {reason}" => "Disconnected · {reason}",
        "已有实例在运行，但无法与之通信；请关闭旧窗口后重试" => {
            "An instance is already running but cannot be reached; close the old window and retry"
        }
        "已记住凭证" => "Credentials remembered",
        "已记住登录密码，下次连接将自动登录" => {
            "Login password remembered; next connection will log in automatically"
        }
        "已连接" => "Attached",
        "已重命名为「{new}」" => "Renamed to \"{new}\"",
        "序列化设置失败: {e}" => "Failed to serialize settings: {e}",
        "序列化配置失败: {e}" => "Failed to serialize config: {e}",
        "延迟" => "Latency",
        "开始上传" => "Start upload",
        "开始选区 / 复制选区" => "Start selection / copy selection",
        "开源许可" => "License",
        "当前加载的主机配置文件" => "Active hosts config file",
        "当前平台暂不支持自动打开系统终端" => {
            "Auto-launching the system terminal is not supported on this platform"
        }
        "循环切换到下一个窗格" => "Cycle to next pane",
        "快捷键" => "Shortcuts",
        "恢复终端默认字号" => "Restore default terminal font size",
        "恢复终端默认字号 {} px（⌘0）；当前 {} px" => {
            "Restore default terminal font size to {} px (⌘0); current {} px"
        }
        "恢复默认" => "Restore default",
        "恢复默认终端字号（⌘0）" => "Restore default terminal font size (⌘0)",
        "恢复默认配置" => "Restore default config",
        "打开 SFTP 通道失败：{err}" => "Failed to open SFTP channel: {err}",
        "打开 tmux 改名通道失败：{e}" => "Failed to open tmux rename channel: {e}",
        "打开 tmux 查询通道失败：{e}" => "Failed to open tmux query channel: {e}",
        "打开会话通道失败：{err}" => "Failed to open session channel: {err}",
        "打开所在目录" => "Open containing folder",
        "执行 tmux list-sessions 失败：{e}" => "Failed to run tmux list-sessions: {e}",
        "执行 tmux rename-session 失败：{e}" => "Failed to run tmux rename-session: {e}",
        "拒绝连接" => "Reject",
        "按方向切换窗格" => "Select pane by direction",
        "探测中…" => "Probing…",
        "接入已有会话" => "Attach to existing session",
        "搜索主机 / 刷新延迟" => "Search hosts / Refresh latency",
        "搜索主机…（⌘F）" => "Search hosts… (⌘F)",
        "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示" => {
            "Built-in SSH or system terminal, SFTP upload, tmux sessions, history suggestions"
        }
        "收藏主机" => "Favorites",
        "收藏主机   {favorites_count}" => "Favorites   {favorites_count}",
        "收藏后置顶显示" => "Pin to top when favorited",
        "收起主机面板" => "Collapse host panel",
        "断开并关闭该会话" => "Disconnect and close session",
        "新名称" => "New name",
        "新增 / 编辑 / 删除主机" => "Add / edit / delete host",
        "新增主机" => "Add Host",
        "新增主机…" => "Add host…",
        "新增主机到此分组…" => "Add host to this group…",
        "新增主机（⌘N）" => "Add host (⌘N)",
        "新建 tmux 会话" => "New tmux Session",
        "新建 tmux 会话（⌘⇧T）" => "New tmux session (⌘⇧T)",
        "新建 tmux 会话（需先在内嵌终端连接主机）" => {
            "New tmux session (connect to a host in the embedded terminal first)"
        }
        "新建会话" => "New session",
        "新建指定名称的会话" => "Create a session with a specific name",
        "新建窗口" => "Create window",
        "无法启动终端 {terminal}: {e}" => "Failed to launch terminal {terminal}: {e}",
        "无法打开 PowerShell: {e}" => "Failed to open PowerShell: {e}",
        "无法打开 Terminal.app: {e}" => "Failed to open Terminal.app: {e}",
        "无法打开 Windows Terminal: {e}" => "Failed to open Windows Terminal: {e}",
        "无法打开命令提示符: {e}" => "Failed to open Command Prompt: {e}",
        "无法确定 known_hosts 所在目录" => "Cannot determine the known_hosts directory",
        "无法调用 iTerm2: {e}" => "Failed to invoke iTerm2: {e}",
        "显示 tmux 内置快捷键帮助" => "Show tmux built-in key bindings",
        "显示时钟" => "Show clock",
        "显示窗格编号" => "Show pane numbers",
        "暂时收起历史候选框" => "Dismiss history suggestions temporarily",
        "更新 {} 失败: {e}" => "Failed to update {}: {e}",
        "替换配置失败 ({}): {e}" => "Failed to replace config ({}): {e}",
        "最大化 / 还原当前窗格" => "Zoom / restore current pane",
        "最近连接" => "Last used",
        "最近连接主机   {}" => "Recent Hosts   {}",
        "服务器要求交互式认证" => "Server requires interactive authentication",
        "未保存" => "Not saved",
        "未分组" => "Ungrouped",
        "未分组   {}" => "Ungrouped   {}",
        "未找到 APPDATA 环境变量" => "APPDATA environment variable not found",
        "未找到 HOME 环境变量" => "HOME environment variable not found",
        "未找到 {}，无需导入" => "{} not found; nothing to import",
        "未找到 ~/.ssh/config" => "~/.ssh/config not found",
        "未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）" => {
            "No usable terminal emulator found (set TERMINAL or install gnome-terminal)"
        }
        "未找到用户主目录" => "User home directory not found",
        "本启动器中的主机别名，或 user@host:port" => {
            "Host alias in this launcher, or user@host:port"
        }
        "本机 + 远端主机" => "Local + remote host",
        "标准（100%）" => "Normal (100%)",
        "校验主机密钥" => "Verify host key",
        "正在上传 {file} · {} / {}（{}%）" => "Uploading {file} · {} / {} ({}%)",
        "正在准备上传 {files} 个文件（{}）…" => {
            "Preparing to upload {files} files ({})…"
        }
        "正在探测延迟…" => "Probing latency…",
        "正在新建 tmux 会话「{name}」" => "Creating tmux session \"{name}\"",
        "正在读取远端 tmux 会话…" => "Reading remote tmux sessions…",
        "没有找到可上传的文件或文件夹" => "No files or folders found to upload",
        "浅色" => "Light",
        "深色" => "Dark",
        "清空" => "Clear",
        "清空已保存的密码与私钥口令" => "Clear saved password and passphrase",
        "清除已保存凭证" => "Clear saved credentials",
        "滚动与复制" => "Scroll & Copy",
        "版本 {}" => "Version {}",
        "特大（130%）" => "Extra large (130%)",
        "用户 {user}" => "User {user}",
        "用户取消认证" => "Authentication cancelled by user",
        "用户名" => "Username",
        "用户名包含非法字符" => "Username contains invalid characters",
        "界面字体" => "UI font",
        "界面文字大小" => "UI text size",
        "界面缩放" => "UI zoom",
        "界面语言" => "Interface language",
        "留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519" => {
            "Leave empty to use ssh default keys, e.g. ~/.ssh/id_ed25519"
        }
        "留空则使用当前系统用户" => "Leave empty to use the current system user",
        "留空则使用私钥 / ssh-agent 认证" => {
            "Leave empty to use private key / ssh-agent authentication"
        }
        "留空则连接时输入；填写后自动登录" => {
            "Leave empty to prompt on connect; fill in for automatic login"
        }
        "登录" => "Log in",
        "登录凭证（可选）" => "Login credentials (optional)",
        "登录命令" => "Login command",
        "登录密码" => "Login password",
        "确认" => "Confirm",
        "确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。" => {
            "Confirming will append to ~/.ssh/known_hosts, shared with OpenSSH."
        }
        "私钥口令" => "Private key passphrase",
        "私钥口令（可选）" => "Private key passphrase (optional)",
        "私钥文件不存在，请检查路径" => {
            "Private key file does not exist; check the path"
        }
        "私钥权限过宽，建议执行 chmod 600" => {
            "Private key permissions are too open; run chmod 600"
        }
        "私钥路径不是有效文件" => "Private key path is not a valid file",
        "移除该项" => "Remove item",
        "窗口" => "Windows",
        "窗格" => "Panes",
        "立即连接到该主机" => "Connect to this host now",
        "端口" => "Port",
        "端口需为 1–65535 的数字" => "Port must be a number between 1 and 65535",
        "端口需在 1–65535 之间" => "Port must be between 1 and 65535",
        "粘贴最近一次复制的内容" => "Paste most recently copied text",
        "系统文字大小" => "System text size",
        "系统终端 + ssh 命令" => "System terminal + ssh command",
        "系统默认" => "System default",
        "紧凑（90%）" => "Compact (90%)",
        "终端字号" => "Terminal font size",
        "终端程序" => "Terminal program",
        "终端等宽字体" => "Terminal monospace font",
        "编辑…" => "Edit…",
        "编辑主机" => "Edit Host",
        "脱离当前会话（保持后台运行）" => "Detach from session (keep running)",
        "自动探测" => "Auto probe",
        "自动探测延迟（启动与每 30 秒刷新）" => {
            "Auto-probe latency (on startup and every 30 seconds)"
        }
        "苹方 / PingFang SC" => "PingFang SC",
        "解析 {} 失败: {e}" => "Failed to parse {}: {e}",
        "解析配置失败 ({}): {e}" => "Failed to parse config ({}): {e}",
        "认证中" => "Authenticating",
        "认证响应数量不匹配" => "Authentication response count mismatch",
        "认证失败：密码错误或服务器拒绝登录" => {
            "Authentication failed: wrong password or server rejected login"
        }
        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）" => {
            "Remember password and passphrase (stored in plaintext in the current config for auto-login)"
        }
        "记住此密码（明文保存到当前主机配置，下次自动登录）" => {
            "Remember this password (stored in plaintext in the current host config for auto-login)"
        }
        "记住首项输入（明文保存到当前主机配置）" => {
            "Remember first answer (stored in plaintext in the current host config)"
        }
        "设置与数据" => "Settings & Data",
        "设置与数据导入导出（⌘,）" => "Settings and data import/export (⌘,)",
        "设置脚本权限失败: {e}" => "Failed to set script permissions: {e}",
        "证书 / 密钥" => "Certificate / Key",
        "证书 / 私钥路径" => "Certificate / private key path",
        "证书路径不能包含换行符" => "Certificate path cannot contain newlines",
        "语言" => "Language",
        "请先在内嵌终端连接主机" => "Connect to a host in the embedded terminal first",
        "请填写主机名称" => "Please enter a host name",
        "请填写主机地址" => "Please enter a host address",
        "请求 PTY 失败：{err}" => "Failed to request PTY: {err}",
        "读取 OpenSSH 证书 {cert_path} 失败：{e}" => {
            "Failed to read OpenSSH certificate {cert_path}: {e}"
        }
        "读取 {} 失败: {e}" => "Failed to read {}: {e}",
        "读取「{}」失败：{err}" => "Failed to read \"{}\": {err}",
        "读取会话失败：{err}" => "Failed to read sessions: {err}",
        "读取失败 ({}): {e}" => "Failed to read ({}): {e}",
        "读取本地文件「{}」失败：{err}" => "Failed to read local file \"{}\": {err}",
        "读取私钥 {} 失败：{err}" => "Failed to read private key {}: {err}",
        "读取配置失败 ({}): {e}" => "Failed to read config ({}): {e}",
        "读取配置失败: {}" => "Failed to read config: {}",
        "调整窗格大小" => "Resize pane",
        "调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app" => {
            "Failed to invoke iTerm2: allow this app to control iTerm2 in System Settings, or use Terminal.app"
        }
        "跟随系统" => "Follow system",
        "跳板机" => "Jump host",
        "跳板机包含非法字符" => "Jump host contains invalid characters",
        "跳板机（可选）" => "Jump host (optional)",
        "跳转到指定编号窗口" => "Jump to window by number",
        "输入 {}@{} 的密码" => "Enter password for {}@{}",
        "输入命令时自动提示历史命令（灰色预览）" => {
            "Suggest history commands while typing (ghost preview)"
        }
        "输入密码后按回车登录" => "Enter password and press Enter to log in",
        "输入新的会话名称" => "Enter a new session name",
        "进入 tmux 命令提示符" => "Enter tmux command prompt",
        "进入复制 / 滚动模式" => "Enter copy / scroll mode",
        "远端暂无 tmux 会话，可点击下方「新建会话」启动" => {
            "No remote tmux sessions; click \"New session\" below to start one"
        }
        "远端目录「{base}」不存在或不可访问：{err}" => {
            "Remote directory \"{base}\" does not exist or is inaccessible: {err}"
        }
        "远端目标目录" => "Remote target directory",
        "连接" => "Connect",
        "连接中" => "Connecting",
        "连接凭证" => "Connection Credentials",
        "连接失败：{err}" => "Connection failed: {err}",
        "连接方式" => "Connection mode",
        "连接次数" => "Connections",
        "连接超时（{connect_timeout} 秒）" => "Connection timed out ({connect_timeout} s)",
        "退出复制模式" => "Exit copy mode",
        "选择一台主机开始连接" => "Select a host to start connecting",
        "选择并接受历史命令提示" => "Select and accept history suggestion",
        "选择文件…" => "Select files…",
        "选择文件夹…" => "Select folder…",
        "选择私钥文件" => "Select private key file",
        "选择要上传的文件" => "Select files to upload",
        "选择要上传的文件夹（含子目录）" => {
            "Select folder to upload (including subfolders)"
        }
        "配置与数据" => "Config & Data",
        "重命名 tmux 会话" => "Rename tmux Session",
        "重命名会话" => "Rename session",
        "重命名失败：{err}" => "Rename failed: {err}",
        "重命名当前会话" => "Rename current session",
        "重命名当前窗口" => "Rename current window",
        "重新加载 tmux.conf" => "Reload tmux.conf",
        "重新探测连接延迟（⌘R）" => "Re-probe connection latency (⌘R)",
        "附加参数" => "Extra args",
        "额外 SSH 参数中的引号未闭合" => "Unclosed quote in extra SSH arguments",
        "额外 SSH 参数包含不允许的 shell 字符" => {
            "Extra SSH arguments contain disallowed shell characters"
        }
        "额外 SSH 参数（可选）" => "Extra SSH arguments (optional)",
        "首次连接该主机，请确认主机密钥指纹" => {
            "First connection to this host; please verify the host key fingerprint"
        }
        "默认密钥" => "Default key",
        _ => "",
    }
}

fn zh_cn(key: &str) -> &'static str {
    match key {
        "\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n" => {
            "\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n"
        }
        "\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n" => {
            "\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n"
        }
        "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n" => {
            "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n"
        }
        "\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n" => {
            "\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n"
        }
        "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n" => {
            "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n"
        }
        "10 秒" => "10 秒",
        "20 秒" => "20 秒",
        "30 秒" => "30 秒",
        "5 秒" => "5 秒",
        "Keyterm 图标" => "Keyterm 图标",
        "Prefix + Ctrl+方向键" => "Prefix + Ctrl+方向键",
        "Prefix + 方向键" => "Prefix + 方向键",
        "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）" => {
            "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）"
        }
        "SFTP 上传" => "SFTP 上传",
        "SFTP 上传文件 / 文件夹到远端" => "SFTP 上传文件 / 文件夹到远端",
        "SSH 连接" => "SSH 连接",
        "SSH 连接超时" => "SSH 连接超时",
        "Terminal.app（默认）" => "Terminal.app（默认）",
        "UI 框架：cpui (github.com/DEEIX-AI/cpui)" => "UI 框架：cpui (github.com/DEEIX-AI/cpui)",
        "example.com 或 192.168.1.10" => "example.com 或 192.168.1.10",
        "iTerm2（需授权）" => "iTerm2（需授权）",
        "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi" => {
            "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi"
        }
        "keyboard-interactive 认证失败" => "keyboard-interactive 认证失败",
        "keyboard-interactive 认证轮次过多" => "keyboard-interactive 认证轮次过多",
        "tmux attach -t <名>" => "tmux attach -t <名>",
        "tmux kill-session -t <名>" => "tmux kill-session -t <名>",
        "tmux new -s <名>" => "tmux new -s <名>",
        "tmux 会话" => "tmux 会话",
        "tmux 快捷键速查" => "tmux 快捷键速查",
        "tmux 改名失败（退出码 {status}）" => "tmux 改名失败（退出码 {status}）",
        "{err}；已以空列表启动" => "{err}；已以空列表启动",
        "{identity}（文件不存在）" => "{identity}（文件不存在）",
        "{identity}（权限过宽）" => "{identity}（权限过宽）",
        "{identity}（路径无效）" => "{identity}（路径无效）",
        "{} 分钟前" => "{} 分钟前",
        "{} 天前" => "{} 天前",
        "{} 小时前" => "{} 小时前",
        "{} 窗口" => "{} 窗口",
        "↑↓ / 回车" => "↑↓ / 回车",
        "★ 已收藏" => "★ 已收藏",
        "☆ 收藏" => "☆ 收藏",
        "⚠ 服务器主机密钥已变更" => "⚠ 服务器主机密钥已变更",
        "✓ 上传完成：{files} 个文件，{}" => "✓ 上传完成：{files} 个文件，{}",
        "✗ 上传失败：{err}" => "✗ 上传失败：{err}",
        "「{}」({}) 将从配置中移除，此操作不可撤销。" => {
            "「{}」({}) 将从配置中移除，此操作不可撤销。"
        }
        "上下分屏（水平切分）" => "上下分屏（水平切分）",
        "上传文件到远端主机" => "上传文件到远端主机",
        "上次指纹：{old}" => "上次指纹：{old}",
        "下一个 / 上一个窗口" => "下一个 / 上一个窗口",
        "不可达" => "不可达",
        "不是有效的主机配置文件: {e}" => "不是有效的主机配置文件: {e}",
        "与左 / 右窗格交换位置" => "与左 / 右窗格交换位置",
        "主机列表" => "主机列表",
        "主机地址" => "主机地址",
        "主机地址包含非法字符" => "主机地址包含非法字符",
        "主机已删除" => "主机已删除",
        "主机已更新" => "主机已更新",
        "主机已添加" => "主机已添加",
        "主题外观" => "主题外观",
        "仅当私钥已加密时填写" => "仅当私钥已加密时填写",
        "仅本机历史文件" => "仅本机历史文件",
        "仅远端主机历史" => "仅远端主机历史",
        "从 {} 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "从 {} 导入 {added} 台主机（跳过 {skipped} 条）"
        }
        "从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）"
        }
        "从未" => "从未",
        "以列表选择窗口" => "以列表选择窗口",
        "会话" => "会话",
        "会话名称" => "会话名称",
        "会话名称不能为空" => "会话名称不能为空",
        "会话名称不能包含 . 、: 或控制字符" => "会话名称不能包含 . 、: 或控制字符",
        "会话结束" => "会话结束",
        "例如 /tmp/uploads 或 . （远端家目录）" => {
            "例如 /tmp/uploads 或 . （远端家目录）"
        }
        "例如：dev、logs、work" => "例如：dev、logs、work",
        "例如：生产 / 开发 / 测试，留空为未分组" => {
            "例如：生产 / 开发 / 测试，留空为未分组"
        }
        "例如：生产服务器" => "例如：生产服务器",
        "保存" => "保存",
        "保存配置失败 ({}): {e}" => "保存配置失败 ({}): {e}",
        "信任并继续" => "信任并继续",
        "全部主机" => "全部主机",
        "全部主机   {all_count}" => "全部主机   {all_count}",
        "共 {} 个文件 · {}（文件夹将保留原有层级）" => {
            "共 {} 个文件 · {}（文件夹将保留原有层级）"
        }
        "关于 Keyterm" => "关于 Keyterm",
        "关于 Keyterm（v{}）" => "关于 Keyterm（v{}）",
        "关闭" => "关闭",
        "关闭当前窗口" => "关闭当前窗口",
        "关闭当前窗格" => "关闭当前窗格",
        "关闭当前终端会话" => "关闭当前终端会话",
        "关闭指定会话" => "关闭指定会话",
        "关闭远端文件「{remote}」失败：{err}" => "关闭远端文件「{remote}」失败：{err}",
        "其他" => "其他",
        "内置客户端" => "内置客户端",
        "内置客户端（内嵌终端）" => "内置客户端（内嵌终端）",
        "写入 {} 失败: {e}" => "写入 {} 失败: {e}",
        "写入「{remote}」失败：{err}" => "写入「{remote}」失败：{err}",
        "写入启动脚本失败: {e}" => "写入启动脚本失败: {e}",
        "写入配置失败 ({}): {e}" => "写入配置失败 ({}): {e}",
        "分组" => "分组",
        "分组   {group_children}" => "分组   {group_children}",
        "分组 {}" => "分组 {}",
        "切换 tmux 会话（⌘T）" => "切换 tmux 会话（⌘T）",
        "切换 tmux 会话（需先在内嵌终端连接主机）" => {
            "切换 tmux 会话（需先在内嵌终端连接主机）"
        }
        "切换上一个 / 下一个会话" => "切换上一个 / 下一个会话",
        "切换到该会话" => "切换到该会话",
        "切换外观（跟随系统 / 浅色 / 深色）" => "切换外观（跟随系统 / 浅色 / 深色）",
        "切换远端 tmux 会话" => "切换远端 tmux 会话",
        "列出全部会话" => "列出全部会话",
        "列出并选择会话" => "列出并选择会话",
        "刚刚" => "刚刚",
        "创建 Tokio 运行时失败" => "创建 Tokio 运行时失败",
        "创建 {} 失败: {e}" => "创建 {} 失败: {e}",
        "创建并进入" => "创建并进入",
        "创建远端文件「{remote}」失败：{err}" => "创建远端文件「{remote}」失败：{err}",
        "创建远端目录「{parent}」失败：{err}" => "创建远端目录「{parent}」失败：{err}",
        "创建配置目录失败 ({}): {e}" => "创建配置目录失败 ({}): {e}",
        "初始化 SFTP 会话失败：{err}" => "初始化 SFTP 会话失败：{err}",
        "删除" => "删除",
        "删除这台主机？" => "删除这台主机？",
        "刷新" => "刷新",
        "刷新延迟" => "刷新延迟",
        "加载主机配置文件" => "加载主机配置文件",
        "加载其他配置…" => "加载其他配置…",
        "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。" => {
            "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。"
        }
        "勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。" => {
            "勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。"
        }
        "历史命令提示" => "历史命令提示",
        "历史来源" => "历史来源",
        "原名称" => "原名称",
        "参数过多\n{USAGE}" => "参数过多\n{USAGE}",
        "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增" => {
            "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增"
        }
        "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录" => {
            "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录"
        }
        "取消" => "取消",
        "取消收藏" => "取消收藏",
        "只读解析并合并本机 OpenSSH 配置" => "只读解析并合并本机 OpenSSH 配置",
        "可选，便于区分用途" => "可选，便于区分用途",
        "名称" => "名称",
        "名称不能包含 . 或 :" => "名称不能包含 . 或 :",
        "名称不能包含 . 或 :；若同名会话已存在将直接接入" => {
            "名称不能包含 . 或 :；若同名会话已存在将直接接入"
        }
        "后台上传" => "后台上传",
        "向上 / 向下翻页" => "向上 / 向下翻页",
        "启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}" => {
            "启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}"
        }
        "启动 shell 失败：{err}" => "启动 shell 失败：{err}",
        "命令提示符" => "命令提示符",
        "在主机树中浏览与连接" => "在主机树中浏览与连接",
        "基于 Rust + cpui 的原生 SSH 终端启动器" => {
            "基于 Rust + cpui 的原生 SSH 终端启动器"
        }
        "备注" => "备注",
        "复制 ssh 命令" => "复制 ssh 命令",
        "复制 ssh 命令 / 打开设置" => "复制 ssh 命令 / 打开设置",
        "复制命令" => "复制命令",
        "复制完整 ssh 命令（⌘C）" => "复制完整 ssh 命令（⌘C）",
        "复制终端当前内容" => "复制终端当前内容",
        "外观" => "外观",
        "外观与字体" => "外观与字体",
        "大号（115%）" => "大号（115%）",
        "字体" => "字体",
        "完成" => "完成",
        "密码与口令仅用于本次连接，不会保存到配置文件。" => {
            "密码与口令仅用于本次连接，不会保存到配置文件。"
        }
        "导入 JSON" => "导入 JSON",
        "导入 OpenSSH 配置文件" => "导入 OpenSSH 配置文件",
        "导入 {added} 台主机（跳过 {skipped} 条无效记录）" => {
            "导入 {added} 台主机（跳过 {skipped} 条无效记录）"
        }
        "导入 ~/.ssh/config" => "导入 ~/.ssh/config",
        "导入与导出" => "导入与导出",
        "导入主机配置" => "导入主机配置",
        "导入其他 SSH 配置…" => "导入其他 SSH 配置…",
        "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。" => {
            "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。"
        }
        "导出 JSON" => "导出 JSON",
        "导出主机配置" => "导出主机配置",
        "导出失败 ({}): {e}" => "导出失败 ({}): {e}",
        "将当前窗格移出为独立窗口" => "将当前窗格移出为独立窗口",
        "尚未保存任何主机" => "尚未保存任何主机",
        "尚未选择本地文件或文件夹" => "尚未选择本地文件或文件夹",
        "展开主机面板" => "展开主机面板",
        "左右分屏（垂直切分）" => "左右分屏（垂直切分）",
        "已切换到 tmux 会话「{name}」" => "已切换到 tmux 会话「{name}」",
        "已切换回默认主机配置" => "已切换回默认主机配置",
        "已加载配置「{}」（{} 台主机）" => "已加载配置「{}」（{} 台主机）",
        "已取消收藏" => "已取消收藏",
        "已唤起运行中的 Keyterm" => "已唤起运行中的 Keyterm",
        "已在内嵌终端连接「{}」" => "已在内嵌终端连接「{}」",
        "已在系统终端中连接「{}」" => "已在系统终端中连接「{}」",
        "已复制 ssh 命令到剪贴板" => "已复制 ssh 命令到剪贴板",
        "已复制终端内容到剪贴板" => "已复制终端内容到剪贴板",
        "已复制选中的终端文本" => "已复制选中的终端文本",
        "已导出 {} 台主机到 {}" => "已导出 {} 台主机到 {}",
        "已开始 SFTP 上传" => "已开始 SFTP 上传",
        "已恢复终端默认字号" => "已恢复终端默认字号",
        "已收藏置顶" => "已收藏置顶",
        "已断开 · {reason}" => "已断开 · {reason}",
        "已有实例在运行，但无法与之通信；请关闭旧窗口后重试" => {
            "已有实例在运行，但无法与之通信；请关闭旧窗口后重试"
        }
        "已记住凭证" => "已记住凭证",
        "已记住登录密码，下次连接将自动登录" => {
            "已记住登录密码，下次连接将自动登录"
        }
        "已连接" => "已连接",
        "已重命名为「{new}」" => "已重命名为「{new}」",
        "序列化设置失败: {e}" => "序列化设置失败: {e}",
        "序列化配置失败: {e}" => "序列化配置失败: {e}",
        "延迟" => "延迟",
        "开始上传" => "开始上传",
        "开始选区 / 复制选区" => "开始选区 / 复制选区",
        "开源许可" => "开源许可",
        "当前加载的主机配置文件" => "当前加载的主机配置文件",
        "当前平台暂不支持自动打开系统终端" => "当前平台暂不支持自动打开系统终端",
        "循环切换到下一个窗格" => "循环切换到下一个窗格",
        "快捷键" => "快捷键",
        "恢复终端默认字号" => "恢复终端默认字号",
        "恢复终端默认字号 {} px（⌘0）；当前 {} px" => {
            "恢复终端默认字号 {} px（⌘0）；当前 {} px"
        }
        "恢复默认" => "恢复默认",
        "恢复默认终端字号（⌘0）" => "恢复默认终端字号（⌘0）",
        "恢复默认配置" => "恢复默认配置",
        "打开 SFTP 通道失败：{err}" => "打开 SFTP 通道失败：{err}",
        "打开 tmux 改名通道失败：{e}" => "打开 tmux 改名通道失败：{e}",
        "打开 tmux 查询通道失败：{e}" => "打开 tmux 查询通道失败：{e}",
        "打开会话通道失败：{err}" => "打开会话通道失败：{err}",
        "打开所在目录" => "打开所在目录",
        "执行 tmux list-sessions 失败：{e}" => "执行 tmux list-sessions 失败：{e}",
        "执行 tmux rename-session 失败：{e}" => "执行 tmux rename-session 失败：{e}",
        "拒绝连接" => "拒绝连接",
        "按方向切换窗格" => "按方向切换窗格",
        "探测中…" => "探测中…",
        "接入已有会话" => "接入已有会话",
        "搜索主机 / 刷新延迟" => "搜索主机 / 刷新延迟",
        "搜索主机…（⌘F）" => "搜索主机…（⌘F）",
        "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示" => {
            "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示"
        }
        "收藏主机" => "收藏主机",
        "收藏主机   {favorites_count}" => "收藏主机   {favorites_count}",
        "收藏后置顶显示" => "收藏后置顶显示",
        "收起主机面板" => "收起主机面板",
        "断开并关闭该会话" => "断开并关闭该会话",
        "新名称" => "新名称",
        "新增 / 编辑 / 删除主机" => "新增 / 编辑 / 删除主机",
        "新增主机" => "新增主机",
        "新增主机…" => "新增主机…",
        "新增主机到此分组…" => "新增主机到此分组…",
        "新增主机（⌘N）" => "新增主机（⌘N）",
        "新建 tmux 会话" => "新建 tmux 会话",
        "新建 tmux 会话（⌘⇧T）" => "新建 tmux 会话（⌘⇧T）",
        "新建 tmux 会话（需先在内嵌终端连接主机）" => {
            "新建 tmux 会话（需先在内嵌终端连接主机）"
        }
        "新建会话" => "新建会话",
        "新建指定名称的会话" => "新建指定名称的会话",
        "新建窗口" => "新建窗口",
        "无法启动终端 {terminal}: {e}" => "无法启动终端 {terminal}: {e}",
        "无法打开 PowerShell: {e}" => "无法打开 PowerShell: {e}",
        "无法打开 Terminal.app: {e}" => "无法打开 Terminal.app: {e}",
        "无法打开 Windows Terminal: {e}" => "无法打开 Windows Terminal: {e}",
        "无法打开命令提示符: {e}" => "无法打开命令提示符: {e}",
        "无法确定 known_hosts 所在目录" => "无法确定 known_hosts 所在目录",
        "无法调用 iTerm2: {e}" => "无法调用 iTerm2: {e}",
        "显示 tmux 内置快捷键帮助" => "显示 tmux 内置快捷键帮助",
        "显示时钟" => "显示时钟",
        "显示窗格编号" => "显示窗格编号",
        "暂时收起历史候选框" => "暂时收起历史候选框",
        "更新 {} 失败: {e}" => "更新 {} 失败: {e}",
        "替换配置失败 ({}): {e}" => "替换配置失败 ({}): {e}",
        "最大化 / 还原当前窗格" => "最大化 / 还原当前窗格",
        "最近连接" => "最近连接",
        "最近连接主机   {}" => "最近连接主机   {}",
        "服务器要求交互式认证" => "服务器要求交互式认证",
        "未保存" => "未保存",
        "未分组" => "未分组",
        "未分组   {}" => "未分组   {}",
        "未找到 APPDATA 环境变量" => "未找到 APPDATA 环境变量",
        "未找到 HOME 环境变量" => "未找到 HOME 环境变量",
        "未找到 {}，无需导入" => "未找到 {}，无需导入",
        "未找到 ~/.ssh/config" => "未找到 ~/.ssh/config",
        "未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）" => {
            "未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）"
        }
        "未找到用户主目录" => "未找到用户主目录",
        "本启动器中的主机别名，或 user@host:port" => {
            "本启动器中的主机别名，或 user@host:port"
        }
        "本机 + 远端主机" => "本机 + 远端主机",
        "标准（100%）" => "标准（100%）",
        "校验主机密钥" => "校验主机密钥",
        "正在上传 {file} · {} / {}（{}%）" => "正在上传 {file} · {} / {}（{}%）",
        "正在准备上传 {files} 个文件（{}）…" => "正在准备上传 {files} 个文件（{}）…",
        "正在探测延迟…" => "正在探测延迟…",
        "正在新建 tmux 会话「{name}」" => "正在新建 tmux 会话「{name}」",
        "正在读取远端 tmux 会话…" => "正在读取远端 tmux 会话…",
        "没有找到可上传的文件或文件夹" => "没有找到可上传的文件或文件夹",
        "浅色" => "浅色",
        "深色" => "深色",
        "清空" => "清空",
        "清空已保存的密码与私钥口令" => "清空已保存的密码与私钥口令",
        "清除已保存凭证" => "清除已保存凭证",
        "滚动与复制" => "滚动与复制",
        "版本 {}" => "版本 {}",
        "特大（130%）" => "特大（130%）",
        "用户 {user}" => "用户 {user}",
        "用户取消认证" => "用户取消认证",
        "用户名" => "用户名",
        "用户名包含非法字符" => "用户名包含非法字符",
        "界面字体" => "界面字体",
        "界面文字大小" => "界面文字大小",
        "界面缩放" => "界面缩放",
        "界面语言" => "界面语言",
        "留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519" => {
            "留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519"
        }
        "留空则使用当前系统用户" => "留空则使用当前系统用户",
        "留空则使用私钥 / ssh-agent 认证" => "留空则使用私钥 / ssh-agent 认证",
        "留空则连接时输入；填写后自动登录" => "留空则连接时输入；填写后自动登录",
        "登录" => "登录",
        "登录凭证（可选）" => "登录凭证（可选）",
        "登录命令" => "登录命令",
        "登录密码" => "登录密码",
        "确认" => "确认",
        "确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。" => {
            "确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。"
        }
        "私钥口令" => "私钥口令",
        "私钥口令（可选）" => "私钥口令（可选）",
        "私钥文件不存在，请检查路径" => "私钥文件不存在，请检查路径",
        "私钥权限过宽，建议执行 chmod 600" => "私钥权限过宽，建议执行 chmod 600",
        "私钥路径不是有效文件" => "私钥路径不是有效文件",
        "移除该项" => "移除该项",
        "窗口" => "窗口",
        "窗格" => "窗格",
        "立即连接到该主机" => "立即连接到该主机",
        "端口" => "端口",
        "端口需为 1–65535 的数字" => "端口需为 1–65535 的数字",
        "端口需在 1–65535 之间" => "端口需在 1–65535 之间",
        "粘贴最近一次复制的内容" => "粘贴最近一次复制的内容",
        "系统文字大小" => "系统文字大小",
        "系统终端 + ssh 命令" => "系统终端 + ssh 命令",
        "系统默认" => "系统默认",
        "紧凑（90%）" => "紧凑（90%）",
        "终端字号" => "终端字号",
        "终端程序" => "终端程序",
        "终端等宽字体" => "终端等宽字体",
        "编辑…" => "编辑…",
        "编辑主机" => "编辑主机",
        "脱离当前会话（保持后台运行）" => "脱离当前会话（保持后台运行）",
        "自动探测" => "自动探测",
        "自动探测延迟（启动与每 30 秒刷新）" => "自动探测延迟（启动与每 30 秒刷新）",
        "苹方 / PingFang SC" => "苹方 / PingFang SC",
        "解析 {} 失败: {e}" => "解析 {} 失败: {e}",
        "解析配置失败 ({}): {e}" => "解析配置失败 ({}): {e}",
        "认证中" => "认证中",
        "认证响应数量不匹配" => "认证响应数量不匹配",
        "认证失败：密码错误或服务器拒绝登录" => {
            "认证失败：密码错误或服务器拒绝登录"
        }
        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）" => {
            "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）"
        }
        "记住此密码（明文保存到当前主机配置，下次自动登录）" => {
            "记住此密码（明文保存到当前主机配置，下次自动登录）"
        }
        "记住首项输入（明文保存到当前主机配置）" => {
            "记住首项输入（明文保存到当前主机配置）"
        }
        "设置与数据" => "设置与数据",
        "设置与数据导入导出（⌘,）" => "设置与数据导入导出（⌘,）",
        "设置脚本权限失败: {e}" => "设置脚本权限失败: {e}",
        "证书 / 密钥" => "证书 / 密钥",
        "证书 / 私钥路径" => "证书 / 私钥路径",
        "证书路径不能包含换行符" => "证书路径不能包含换行符",
        "语言" => "语言",
        "请先在内嵌终端连接主机" => "请先在内嵌终端连接主机",
        "请填写主机名称" => "请填写主机名称",
        "请填写主机地址" => "请填写主机地址",
        "请求 PTY 失败：{err}" => "请求 PTY 失败：{err}",
        "读取 OpenSSH 证书 {cert_path} 失败：{e}" => {
            "读取 OpenSSH 证书 {cert_path} 失败：{e}"
        }
        "读取 {} 失败: {e}" => "读取 {} 失败: {e}",
        "读取「{}」失败：{err}" => "读取「{}」失败：{err}",
        "读取会话失败：{err}" => "读取会话失败：{err}",
        "读取失败 ({}): {e}" => "读取失败 ({}): {e}",
        "读取本地文件「{}」失败：{err}" => "读取本地文件「{}」失败：{err}",
        "读取私钥 {} 失败：{err}" => "读取私钥 {} 失败：{err}",
        "读取配置失败 ({}): {e}" => "读取配置失败 ({}): {e}",
        "读取配置失败: {}" => "读取配置失败: {}",
        "调整窗格大小" => "调整窗格大小",
        "调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app" => {
            "调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app"
        }
        "跟随系统" => "跟随系统",
        "跳板机" => "跳板机",
        "跳板机包含非法字符" => "跳板机包含非法字符",
        "跳板机（可选）" => "跳板机（可选）",
        "跳转到指定编号窗口" => "跳转到指定编号窗口",
        "输入 {}@{} 的密码" => "输入 {}@{} 的密码",
        "输入命令时自动提示历史命令（灰色预览）" => {
            "输入命令时自动提示历史命令（灰色预览）"
        }
        "输入密码后按回车登录" => "输入密码后按回车登录",
        "输入新的会话名称" => "输入新的会话名称",
        "进入 tmux 命令提示符" => "进入 tmux 命令提示符",
        "进入复制 / 滚动模式" => "进入复制 / 滚动模式",
        "远端暂无 tmux 会话，可点击下方「新建会话」启动" => {
            "远端暂无 tmux 会话，可点击下方「新建会话」启动"
        }
        "远端目录「{base}」不存在或不可访问：{err}" => {
            "远端目录「{base}」不存在或不可访问：{err}"
        }
        "远端目标目录" => "远端目标目录",
        "连接" => "连接",
        "连接中" => "连接中",
        "连接凭证" => "连接凭证",
        "连接失败：{err}" => "连接失败：{err}",
        "连接方式" => "连接方式",
        "连接次数" => "连接次数",
        "连接超时（{connect_timeout} 秒）" => "连接超时（{connect_timeout} 秒）",
        "退出复制模式" => "退出复制模式",
        "选择一台主机开始连接" => "选择一台主机开始连接",
        "选择并接受历史命令提示" => "选择并接受历史命令提示",
        "选择文件…" => "选择文件…",
        "选择文件夹…" => "选择文件夹…",
        "选择私钥文件" => "选择私钥文件",
        "选择要上传的文件" => "选择要上传的文件",
        "选择要上传的文件夹（含子目录）" => "选择要上传的文件夹（含子目录）",
        "配置与数据" => "配置与数据",
        "重命名 tmux 会话" => "重命名 tmux 会话",
        "重命名会话" => "重命名会话",
        "重命名失败：{err}" => "重命名失败：{err}",
        "重命名当前会话" => "重命名当前会话",
        "重命名当前窗口" => "重命名当前窗口",
        "重新加载 tmux.conf" => "重新加载 tmux.conf",
        "重新探测连接延迟（⌘R）" => "重新探测连接延迟（⌘R）",
        "附加参数" => "附加参数",
        "额外 SSH 参数中的引号未闭合" => "额外 SSH 参数中的引号未闭合",
        "额外 SSH 参数包含不允许的 shell 字符" => {
            "额外 SSH 参数包含不允许的 shell 字符"
        }
        "额外 SSH 参数（可选）" => "额外 SSH 参数（可选）",
        "首次连接该主机，请确认主机密钥指纹" => {
            "首次连接该主机，请确认主机密钥指纹"
        }
        "默认密钥" => "默认密钥",
        _ => "",
    }
}

fn zh_tw(key: &str) -> &'static str {
    match key {
        "\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n" => {
            "\r\n\x1b[31m[SFTP 上傳失敗：{err}]\x1b[0m\r\n"
        }
        "\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n" => {
            "\r\n\x1b[90m[SFTP 上傳完成：{files} 個文件，{} 字節]\x1b[0m\r\n"
        }
        "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n" => {
            "\x1b[31m拒絕連接：服務器主機密鑰已被 @revoked 撤銷（{}）\x1b[0m\r\n"
        }
        "\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n" => {
            "\x1b[33m寫入 known_hosts 失敗：{err}\x1b[0m\r\n"
        }
        "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n" => {
            "\x1b[90mKeyterm 內置客戶端 · 正在連接 {}@{}:{}\x1b[0m\r\n"
        }
        "10 秒" => "10 秒",
        "20 秒" => "20 秒",
        "30 秒" => "30 秒",
        "5 秒" => "5 秒",
        "Keyterm 图标" => "Keyterm 圖標",
        "Prefix + Ctrl+方向键" => "Prefix + Ctrl+方向鍵",
        "Prefix + 方向键" => "Prefix + 方向鍵",
        "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）" => {
            "Prefix 默認爲 Ctrl+B（若配置過 set -g prefix C-a，則爲 Ctrl+A）"
        }
        "SFTP 上传" => "SFTP 上傳",
        "SFTP 上传文件 / 文件夹到远端" => "SFTP 上傳文件 / 文件夾到遠端",
        "SSH 连接" => "SSH 連接",
        "SSH 连接超时" => "SSH 連接超時",
        "Terminal.app（默认）" => "Terminal.app（默認）",
        "UI 框架：cpui (github.com/DEEIX-AI/cpui)" => "UI 框架：cpui (github.com/DEEIX-AI/cpui)",
        "example.com 或 192.168.1.10" => "example.com 或 192.168.1.10",
        "iTerm2（需授权）" => "iTerm2（需授權）",
        "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi" => {
            "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安裝' >&2; fi"
        }
        "keyboard-interactive 认证失败" => "keyboard-interactive 認證失敗",
        "keyboard-interactive 认证轮次过多" => "keyboard-interactive 認證輪次過多",
        "tmux attach -t <名>" => "tmux attach -t <名>",
        "tmux kill-session -t <名>" => "tmux kill-session -t <名>",
        "tmux new -s <名>" => "tmux new -s <名>",
        "tmux 会话" => "tmux 會話",
        "tmux 快捷键速查" => "tmux 快捷鍵速查",
        "tmux 改名失败（退出码 {status}）" => "tmux 改名失敗（退出碼 {status}）",
        "{err}；已以空列表启动" => "{err}；已以空列表啓動",
        "{identity}（文件不存在）" => "{identity}（文件不存在）",
        "{identity}（权限过宽）" => "{identity}（權限過寬）",
        "{identity}（路径无效）" => "{identity}（路徑無效）",
        "{} 分钟前" => "{} 分鐘前",
        "{} 天前" => "{} 天前",
        "{} 小时前" => "{} 小時前",
        "{} 窗口" => "{} 窗口",
        "↑↓ / 回车" => "↑↓ / 回車",
        "★ 已收藏" => "★ 已收藏",
        "☆ 收藏" => "☆ 收藏",
        "⚠ 服务器主机密钥已变更" => "⚠ 服務器主機密鑰已變更",
        "✓ 上传完成：{files} 个文件，{}" => "✓ 上傳完成：{files} 個文件，{}",
        "✗ 上传失败：{err}" => "✗ 上傳失敗：{err}",
        "「{}」({}) 将从配置中移除，此操作不可撤销。" => {
            "「{}」({}) 將從配置中移除，此操作不可撤銷。"
        }
        "上下分屏（水平切分）" => "上下分屏（水平切分）",
        "上传文件到远端主机" => "上傳文件到遠端主機",
        "上次指纹：{old}" => "上次指紋：{old}",
        "下一个 / 上一个窗口" => "下一個 / 上一個窗口",
        "不可达" => "不可達",
        "不是有效的主机配置文件: {e}" => "不是有效的主機配置文件: {e}",
        "与左 / 右窗格交换位置" => "與左 / 右窗格交換位置",
        "主机列表" => "主機列表",
        "主机地址" => "主機地址",
        "主机地址包含非法字符" => "主機地址包含非法字符",
        "主机已删除" => "主機已刪除",
        "主机已更新" => "主機已更新",
        "主机已添加" => "主機已添加",
        "主题外观" => "主題外觀",
        "仅当私钥已加密时填写" => "僅當私鑰已加密時填寫",
        "仅本机历史文件" => "僅本機歷史文件",
        "仅远端主机历史" => "僅遠端主機歷史",
        "从 {} 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "從 {} 導入 {added} 臺主機（跳過 {skipped} 條）"
        }
        "从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "從 ~/.ssh/config 導入 {added} 臺主機（跳過 {skipped} 條）"
        }
        "从未" => "從未",
        "以列表选择窗口" => "以列表選擇窗口",
        "会话" => "會話",
        "会话名称" => "會話名稱",
        "会话名称不能为空" => "會話名稱不能爲空",
        "会话名称不能包含 . 、: 或控制字符" => "會話名稱不能包含 . 、: 或控制字符",
        "会话结束" => "會話結束",
        "例如 /tmp/uploads 或 . （远端家目录）" => {
            "例如 /tmp/uploads 或 . （遠端家目錄）"
        }
        "例如：dev、logs、work" => "例如：dev、logs、work",
        "例如：生产 / 开发 / 测试，留空为未分组" => {
            "例如：生產 / 開發 / 測試，留空爲未分組"
        }
        "例如：生产服务器" => "例如：生產服務器",
        "保存" => "保存",
        "保存配置失败 ({}): {e}" => "保存配置失敗 ({}): {e}",
        "信任并继续" => "信任並繼續",
        "全部主机" => "全部主機",
        "全部主机   {all_count}" => "全部主機   {all_count}",
        "共 {} 个文件 · {}（文件夹将保留原有层级）" => {
            "共 {} 個文件 · {}（文件夾將保留原有層級）"
        }
        "关于 Keyterm" => "關於 Keyterm",
        "关于 Keyterm（v{}）" => "關於 Keyterm（v{}）",
        "关闭" => "關閉",
        "关闭当前窗口" => "關閉當前窗口",
        "关闭当前窗格" => "關閉當前窗格",
        "关闭当前终端会话" => "關閉當前終端會話",
        "关闭指定会话" => "關閉指定會話",
        "关闭远端文件「{remote}」失败：{err}" => "關閉遠端文件「{remote}」失敗：{err}",
        "其他" => "其他",
        "内置客户端" => "內置客戶端",
        "内置客户端（内嵌终端）" => "內置客戶端（內嵌終端）",
        "写入 {} 失败: {e}" => "寫入 {} 失敗: {e}",
        "写入「{remote}」失败：{err}" => "寫入「{remote}」失敗：{err}",
        "写入启动脚本失败: {e}" => "寫入啓動腳本失敗: {e}",
        "写入配置失败 ({}): {e}" => "寫入配置失敗 ({}): {e}",
        "分组" => "分組",
        "分组   {group_children}" => "分組   {group_children}",
        "分组 {}" => "分組 {}",
        "切换 tmux 会话（⌘T）" => "切換 tmux 會話（⌘T）",
        "切换 tmux 会话（需先在内嵌终端连接主机）" => {
            "切換 tmux 會話（需先在內嵌終端連接主機）"
        }
        "切换上一个 / 下一个会话" => "切換上一個 / 下一個會話",
        "切换到该会话" => "切換到該會話",
        "切换外观（跟随系统 / 浅色 / 深色）" => "切換外觀（跟隨系統 / 淺色 / 深色）",
        "切换远端 tmux 会话" => "切換遠端 tmux 會話",
        "列出全部会话" => "列出全部會話",
        "列出并选择会话" => "列出並選擇會話",
        "刚刚" => "剛剛",
        "创建 Tokio 运行时失败" => "創建 Tokio 運行時失敗",
        "创建 {} 失败: {e}" => "創建 {} 失敗: {e}",
        "创建并进入" => "創建並進入",
        "创建远端文件「{remote}」失败：{err}" => "創建遠端文件「{remote}」失敗：{err}",
        "创建远端目录「{parent}」失败：{err}" => "創建遠端目錄「{parent}」失敗：{err}",
        "创建配置目录失败 ({}): {e}" => "創建配置目錄失敗 ({}): {e}",
        "初始化 SFTP 会话失败：{err}" => "初始化 SFTP 會話失敗：{err}",
        "删除" => "刪除",
        "删除这台主机？" => "刪除這臺主機？",
        "刷新" => "刷新",
        "刷新延迟" => "刷新延遲",
        "加载主机配置文件" => "加載主機配置文件",
        "加载其他配置…" => "加載其他配置…",
        "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。" => {
            "加載其他配置會切換當前生效的主機文件，之後的增刪改都會寫回該文件；設置始終保存在默認目錄。"
        }
        "勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。" => {
            "勾選內容將明文寫入當前主機配置文件；可在主機編輯中隨時清除。"
        }
        "历史命令提示" => "歷史命令提示",
        "历史来源" => "歷史來源",
        "原名称" => "原名稱",
        "参数过多\n{USAGE}" => "參數過多\n{USAGE}",
        "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增" => {
            "雙擊主機連接 · 拖拽分隔條調整面板寬度 · ⌘F 搜索 · ⌘N 新增"
        }
        "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录" => {
            "雙擊左側主機樹中的任意主機，即可打開內嵌終端並自動登錄"
        }
        "取消" => "取消",
        "取消收藏" => "取消收藏",
        "只读解析并合并本机 OpenSSH 配置" => "只讀解析併合並本機 OpenSSH 配置",
        "可选，便于区分用途" => "可選，便於區分用途",
        "名称" => "名稱",
        "名称不能包含 . 或 :" => "名稱不能包含 . 或 :",
        "名称不能包含 . 或 :；若同名会话已存在将直接接入" => {
            "名稱不能包含 . 或 :；若同名會話已存在將直接接入"
        }
        "后台上传" => "後臺上傳",
        "向上 / 向下翻页" => "向上 / 向下翻頁",
        "启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}" => {
            "啓動 SFTP 子系統失敗（服務器可能未開啓 sftp）：{err}"
        }
        "启动 shell 失败：{err}" => "啓動 shell 失敗：{err}",
        "命令提示符" => "命令提示符",
        "在主机树中浏览与连接" => "在主機樹中瀏覽與連接",
        "基于 Rust + cpui 的原生 SSH 终端启动器" => {
            "基於 Rust + cpui 的原生 SSH 終端啓動器"
        }
        "备注" => "備註",
        "复制 ssh 命令" => "複製 ssh 命令",
        "复制 ssh 命令 / 打开设置" => "複製 ssh 命令 / 打開設置",
        "复制命令" => "複製命令",
        "复制完整 ssh 命令（⌘C）" => "複製完整 ssh 命令（⌘C）",
        "复制终端当前内容" => "複製終端當前內容",
        "外观" => "外觀",
        "外观与字体" => "外觀與字體",
        "大号（115%）" => "大號（115%）",
        "字体" => "字體",
        "完成" => "完成",
        "密码与口令仅用于本次连接，不会保存到配置文件。" => {
            "密碼與口令僅用於本次連接，不會保存到配置文件。"
        }
        "导入 JSON" => "導入 JSON",
        "导入 OpenSSH 配置文件" => "導入 OpenSSH 配置文件",
        "导入 {added} 台主机（跳过 {skipped} 条无效记录）" => {
            "導入 {added} 臺主機（跳過 {skipped} 條無效記錄）"
        }
        "导入 ~/.ssh/config" => "導入 ~/.ssh/config",
        "导入与导出" => "導入與導出",
        "导入主机配置" => "導入主機配置",
        "导入其他 SSH 配置…" => "導入其他 SSH 配置…",
        "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。" => {
            "導入時按「地址 + 端口 + 用戶名」自動去重；每次保存會自動保留 .bak 備份。"
        }
        "导出 JSON" => "導出 JSON",
        "导出主机配置" => "導出主機配置",
        "导出失败 ({}): {e}" => "導出失敗 ({}): {e}",
        "将当前窗格移出为独立窗口" => "將當前窗格移出爲獨立窗口",
        "尚未保存任何主机" => "尚未保存任何主機",
        "尚未选择本地文件或文件夹" => "尚未選擇本地文件或文件夾",
        "展开主机面板" => "展開主機面板",
        "左右分屏（垂直切分）" => "左右分屏（垂直切分）",
        "已切换到 tmux 会话「{name}」" => "已切換到 tmux 會話「{name}」",
        "已切换回默认主机配置" => "已切換回默認主機配置",
        "已加载配置「{}」（{} 台主机）" => "已加載配置「{}」（{} 臺主機）",
        "已取消收藏" => "已取消收藏",
        "已唤起运行中的 Keyterm" => "已喚起運行中的 Keyterm",
        "已在内嵌终端连接「{}」" => "已在內嵌終端連接「{}」",
        "已在系统终端中连接「{}」" => "已在系統終端中連接「{}」",
        "已复制 ssh 命令到剪贴板" => "已複製 ssh 命令到剪貼板",
        "已复制终端内容到剪贴板" => "已複製終端內容到剪貼板",
        "已复制选中的终端文本" => "已複製選中的終端文本",
        "已导出 {} 台主机到 {}" => "已導出 {} 臺主機到 {}",
        "已开始 SFTP 上传" => "已開始 SFTP 上傳",
        "已恢复终端默认字号" => "已恢復終端默認字號",
        "已收藏置顶" => "已收藏置頂",
        "已断开 · {reason}" => "已斷開 · {reason}",
        "已有实例在运行，但无法与之通信；请关闭旧窗口后重试" => {
            "已有實例在運行，但無法與之通信；請關閉舊窗口後重試"
        }
        "已记住凭证" => "已記住憑證",
        "已记住登录密码，下次连接将自动登录" => {
            "已記住登錄密碼，下次連接將自動登錄"
        }
        "已连接" => "已連接",
        "已重命名为「{new}」" => "已重命名爲「{new}」",
        "序列化设置失败: {e}" => "序列化設置失敗: {e}",
        "序列化配置失败: {e}" => "序列化配置失敗: {e}",
        "延迟" => "延遲",
        "开始上传" => "開始上傳",
        "开始选区 / 复制选区" => "開始選區 / 複製選區",
        "开源许可" => "開源許可",
        "当前加载的主机配置文件" => "當前加載的主機配置文件",
        "当前平台暂不支持自动打开系统终端" => "當前平臺暫不支持自動打開系統終端",
        "循环切换到下一个窗格" => "循環切換到下一個窗格",
        "快捷键" => "快捷鍵",
        "恢复终端默认字号" => "恢復終端默認字號",
        "恢复终端默认字号 {} px（⌘0）；当前 {} px" => {
            "恢復終端默認字號 {} px（⌘0）；當前 {} px"
        }
        "恢复默认" => "恢復默認",
        "恢复默认终端字号（⌘0）" => "恢復默認終端字號（⌘0）",
        "恢复默认配置" => "恢復默認配置",
        "打开 SFTP 通道失败：{err}" => "打開 SFTP 通道失敗：{err}",
        "打开 tmux 改名通道失败：{e}" => "打開 tmux 改名通道失敗：{e}",
        "打开 tmux 查询通道失败：{e}" => "打開 tmux 查詢通道失敗：{e}",
        "打开会话通道失败：{err}" => "打開會話通道失敗：{err}",
        "打开所在目录" => "打開所在目錄",
        "执行 tmux list-sessions 失败：{e}" => "執行 tmux list-sessions 失敗：{e}",
        "执行 tmux rename-session 失败：{e}" => "執行 tmux rename-session 失敗：{e}",
        "拒绝连接" => "拒絕連接",
        "按方向切换窗格" => "按方向切換窗格",
        "探测中…" => "探測中…",
        "接入已有会话" => "接入已有會話",
        "搜索主机 / 刷新延迟" => "搜索主機 / 刷新延遲",
        "搜索主机…（⌘F）" => "搜索主機…（⌘F）",
        "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示" => {
            "支持內置 SSH 與系統終端、SFTP 上傳、tmux 會話、歷史命令提示"
        }
        "收藏主机" => "收藏主機",
        "收藏主机   {favorites_count}" => "收藏主機   {favorites_count}",
        "收藏后置顶显示" => "收藏後置頂顯示",
        "收起主机面板" => "收起主機面板",
        "断开并关闭该会话" => "斷開並關閉該會話",
        "新名称" => "新名稱",
        "新增 / 编辑 / 删除主机" => "新增 / 編輯 / 刪除主機",
        "新增主机" => "新增主機",
        "新增主机…" => "新增主機…",
        "新增主机到此分组…" => "新增主機到此分組…",
        "新增主机（⌘N）" => "新增主機（⌘N）",
        "新建 tmux 会话" => "新建 tmux 會話",
        "新建 tmux 会话（⌘⇧T）" => "新建 tmux 會話（⌘⇧T）",
        "新建 tmux 会话（需先在内嵌终端连接主机）" => {
            "新建 tmux 會話（需先在內嵌終端連接主機）"
        }
        "新建会话" => "新建會話",
        "新建指定名称的会话" => "新建指定名稱的會話",
        "新建窗口" => "新建窗口",
        "无法启动终端 {terminal}: {e}" => "無法啓動終端 {terminal}: {e}",
        "无法打开 PowerShell: {e}" => "無法打開 PowerShell: {e}",
        "无法打开 Terminal.app: {e}" => "無法打開 Terminal.app: {e}",
        "无法打开 Windows Terminal: {e}" => "無法打開 Windows Terminal: {e}",
        "无法打开命令提示符: {e}" => "無法打開命令提示符: {e}",
        "无法确定 known_hosts 所在目录" => "無法確定 known_hosts 所在目錄",
        "无法调用 iTerm2: {e}" => "無法調用 iTerm2: {e}",
        "显示 tmux 内置快捷键帮助" => "顯示 tmux 內置快捷鍵幫助",
        "显示时钟" => "顯示時鐘",
        "显示窗格编号" => "顯示窗格編號",
        "暂时收起历史候选框" => "暫時收起歷史候選框",
        "更新 {} 失败: {e}" => "更新 {} 失敗: {e}",
        "替换配置失败 ({}): {e}" => "替換配置失敗 ({}): {e}",
        "最大化 / 还原当前窗格" => "最大化 / 還原當前窗格",
        "最近连接" => "最近連接",
        "最近连接主机   {}" => "最近連接主機   {}",
        "服务器要求交互式认证" => "服務器要求交互式認證",
        "未保存" => "未保存",
        "未分组" => "未分組",
        "未分组   {}" => "未分組   {}",
        "未找到 APPDATA 环境变量" => "未找到 APPDATA 環境變量",
        "未找到 HOME 环境变量" => "未找到 HOME 環境變量",
        "未找到 {}，无需导入" => "未找到 {}，無需導入",
        "未找到 ~/.ssh/config" => "未找到 ~/.ssh/config",
        "未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）" => {
            "未找到可用的終端模擬器（可設置 TERMINAL 環境變量或安裝 gnome-terminal）"
        }
        "未找到用户主目录" => "未找到用戶主目錄",
        "本启动器中的主机别名，或 user@host:port" => {
            "本啓動器中的主機別名，或 user@host:port"
        }
        "本机 + 远端主机" => "本機 + 遠端主機",
        "标准（100%）" => "標準（100%）",
        "校验主机密钥" => "校驗主機密鑰",
        "正在上传 {file} · {} / {}（{}%）" => "正在上傳 {file} · {} / {}（{}%）",
        "正在准备上传 {files} 个文件（{}）…" => "正在準備上傳 {files} 個文件（{}）…",
        "正在探测延迟…" => "正在探測延遲…",
        "正在新建 tmux 会话「{name}」" => "正在新建 tmux 會話「{name}」",
        "正在读取远端 tmux 会话…" => "正在讀取遠端 tmux 會話…",
        "没有找到可上传的文件或文件夹" => "沒有找到可上傳的文件或文件夾",
        "浅色" => "淺色",
        "深色" => "深色",
        "清空" => "清空",
        "清空已保存的密码与私钥口令" => "清空已保存的密碼與私鑰口令",
        "清除已保存凭证" => "清除已保存憑證",
        "滚动与复制" => "滾動與複製",
        "版本 {}" => "版本 {}",
        "特大（130%）" => "特大（130%）",
        "用户 {user}" => "用戶 {user}",
        "用户取消认证" => "用戶取消認證",
        "用户名" => "用戶名",
        "用户名包含非法字符" => "用戶名包含非法字符",
        "界面字体" => "界面字體",
        "界面文字大小" => "界面文字大小",
        "界面缩放" => "界面縮放",
        "界面语言" => "界面語言",
        "留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519" => {
            "留空則使用 ssh 默認密鑰，例如 ~/.ssh/id_ed25519"
        }
        "留空则使用当前系统用户" => "留空則使用當前系統用戶",
        "留空则使用私钥 / ssh-agent 认证" => "留空則使用私鑰 / ssh-agent 認證",
        "留空则连接时输入；填写后自动登录" => "留空則連接時輸入；填寫後自動登錄",
        "登录" => "登錄",
        "登录凭证（可选）" => "登錄憑證（可選）",
        "登录命令" => "登錄命令",
        "登录密码" => "登錄密碼",
        "确认" => "確認",
        "确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。" => {
            "確認後將寫入 ~/.ssh/known_hosts，與 OpenSSH 共用。"
        }
        "私钥口令" => "私鑰口令",
        "私钥口令（可选）" => "私鑰口令（可選）",
        "私钥文件不存在，请检查路径" => "私鑰文件不存在，請檢查路徑",
        "私钥权限过宽，建议执行 chmod 600" => "私鑰權限過寬，建議執行 chmod 600",
        "私钥路径不是有效文件" => "私鑰路徑不是有效文件",
        "移除该项" => "移除該項",
        "窗口" => "窗口",
        "窗格" => "窗格",
        "立即连接到该主机" => "立即連接到該主機",
        "端口" => "端口",
        "端口需为 1–65535 的数字" => "端口需爲 1–65535 的數字",
        "端口需在 1–65535 之间" => "端口需在 1–65535 之間",
        "粘贴最近一次复制的内容" => "粘貼最近一次複製的內容",
        "系统文字大小" => "系統文字大小",
        "系统终端 + ssh 命令" => "系統終端 + ssh 命令",
        "系统默认" => "系統默認",
        "紧凑（90%）" => "緊湊（90%）",
        "终端字号" => "終端字號",
        "终端程序" => "終端程序",
        "终端等宽字体" => "終端等寬字體",
        "编辑…" => "編輯…",
        "编辑主机" => "編輯主機",
        "脱离当前会话（保持后台运行）" => "脫離當前會話（保持後臺運行）",
        "自动探测" => "自動探測",
        "自动探测延迟（启动与每 30 秒刷新）" => "自動探測延遲（啓動與每 30 秒刷新）",
        "苹方 / PingFang SC" => "蘋方 / PingFang SC",
        "解析 {} 失败: {e}" => "解析 {} 失敗: {e}",
        "解析配置失败 ({}): {e}" => "解析配置失敗 ({}): {e}",
        "认证中" => "認證中",
        "认证响应数量不匹配" => "認證響應數量不匹配",
        "认证失败：密码错误或服务器拒绝登录" => {
            "認證失敗：密碼錯誤或服務器拒絕登錄"
        }
        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）" => {
            "記住密碼與私鑰口令（明文保存到當前配置文件，下次自動登錄）"
        }
        "记住此密码（明文保存到当前主机配置，下次自动登录）" => {
            "記住此密碼（明文保存到當前主機配置，下次自動登錄）"
        }
        "记住首项输入（明文保存到当前主机配置）" => {
            "記住首項輸入（明文保存到當前主機配置）"
        }
        "设置与数据" => "設置與數據",
        "设置与数据导入导出（⌘,）" => "設置與數據導入導出（⌘,）",
        "设置脚本权限失败: {e}" => "設置腳本權限失敗: {e}",
        "证书 / 密钥" => "證書 / 密鑰",
        "证书 / 私钥路径" => "證書 / 私鑰路徑",
        "证书路径不能包含换行符" => "證書路徑不能包含換行符",
        "语言" => "語言",
        "请先在内嵌终端连接主机" => "請先在內嵌終端連接主機",
        "请填写主机名称" => "請填寫主機名稱",
        "请填写主机地址" => "請填寫主機地址",
        "请求 PTY 失败：{err}" => "請求 PTY 失敗：{err}",
        "读取 OpenSSH 证书 {cert_path} 失败：{e}" => {
            "讀取 OpenSSH 證書 {cert_path} 失敗：{e}"
        }
        "读取 {} 失败: {e}" => "讀取 {} 失敗: {e}",
        "读取「{}」失败：{err}" => "讀取「{}」失敗：{err}",
        "读取会话失败：{err}" => "讀取會話失敗：{err}",
        "读取失败 ({}): {e}" => "讀取失敗 ({}): {e}",
        "读取本地文件「{}」失败：{err}" => "讀取本地文件「{}」失敗：{err}",
        "读取私钥 {} 失败：{err}" => "讀取私鑰 {} 失敗：{err}",
        "读取配置失败 ({}): {e}" => "讀取配置失敗 ({}): {e}",
        "读取配置失败: {}" => "讀取配置失敗: {}",
        "调整窗格大小" => "調整窗格大小",
        "调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app" => {
            "調用 iTerm2 失敗：請在系統設置中允許本應用控制 iTerm2，或改用 Terminal.app"
        }
        "跟随系统" => "跟隨系統",
        "跳板机" => "跳板機",
        "跳板机包含非法字符" => "跳板機包含非法字符",
        "跳板机（可选）" => "跳板機（可選）",
        "跳转到指定编号窗口" => "跳轉到指定編號窗口",
        "输入 {}@{} 的密码" => "輸入 {}@{} 的密碼",
        "输入命令时自动提示历史命令（灰色预览）" => {
            "輸入命令時自動提示歷史命令（灰色預覽）"
        }
        "输入密码后按回车登录" => "輸入密碼後按回車登錄",
        "输入新的会话名称" => "輸入新的會話名稱",
        "进入 tmux 命令提示符" => "進入 tmux 命令提示符",
        "进入复制 / 滚动模式" => "進入複製 / 滾動模式",
        "远端暂无 tmux 会话，可点击下方「新建会话」启动" => {
            "遠端暫無 tmux 會話，可點擊下方「新建會話」啓動"
        }
        "远端目录「{base}」不存在或不可访问：{err}" => {
            "遠端目錄「{base}」不存在或不可訪問：{err}"
        }
        "远端目标目录" => "遠端目標目錄",
        "连接" => "連接",
        "连接中" => "連接中",
        "连接凭证" => "連接憑證",
        "连接失败：{err}" => "連接失敗：{err}",
        "连接方式" => "連接方式",
        "连接次数" => "連接次數",
        "连接超时（{connect_timeout} 秒）" => "連接超時（{connect_timeout} 秒）",
        "退出复制模式" => "退出複製模式",
        "选择一台主机开始连接" => "選擇一臺主機開始連接",
        "选择并接受历史命令提示" => "選擇並接受歷史命令提示",
        "选择文件…" => "選擇文件…",
        "选择文件夹…" => "選擇文件夾…",
        "选择私钥文件" => "選擇私鑰文件",
        "选择要上传的文件" => "選擇要上傳的文件",
        "选择要上传的文件夹（含子目录）" => "選擇要上傳的文件夾（含子目錄）",
        "配置与数据" => "配置與數據",
        "重命名 tmux 会话" => "重命名 tmux 會話",
        "重命名会话" => "重命名會話",
        "重命名失败：{err}" => "重命名失敗：{err}",
        "重命名当前会话" => "重命名當前會話",
        "重命名当前窗口" => "重命名當前窗口",
        "重新加载 tmux.conf" => "重新加載 tmux.conf",
        "重新探测连接延迟（⌘R）" => "重新探測連接延遲（⌘R）",
        "附加参数" => "附加參數",
        "额外 SSH 参数中的引号未闭合" => "額外 SSH 參數中的引號未閉合",
        "额外 SSH 参数包含不允许的 shell 字符" => {
            "額外 SSH 參數包含不允許的 shell 字符"
        }
        "额外 SSH 参数（可选）" => "額外 SSH 參數（可選）",
        "首次连接该主机，请确认主机密钥指纹" => {
            "首次連接該主機，請確認主機密鑰指紋"
        }
        "默认密钥" => "默認密鑰",
        _ => "",
    }
}

fn ja(key: &str) -> &'static str {
    match key {
        "\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n" => {
            "\r\n\x1b[31m[SFTP アップロード失敗：{err}]\x1b[0m\r\n"
        }
        "\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n" => {
            "\r\n\x1b[90m[SFTP アップロード完了：{files} ファイル、{} バイト]\x1b[0m\r\n"
        }
        "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n" => {
            "\x1b[31m接続拒否：サーバーのホストキーが @revoked で失効しています（{}）\x1b[0m\r\n"
        }
        "\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n" => {
            "\x1b[33mknown_hosts への書き込み失敗：{err}\x1b[0m\r\n"
        }
        "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n" => {
            "\x1b[90mKeyterm 内蔵クライアント · {}@{}:{} に接続中\x1b[0m\r\n"
        }
        "10 秒" => "10 秒",
        "20 秒" => "20 秒",
        "30 秒" => "30 秒",
        "5 秒" => "5 秒",
        "Keyterm 图标" => "Keyterm アイコン",
        "Prefix + Ctrl+方向键" => "Prefix + Ctrl+矢印キー",
        "Prefix + 方向键" => "Prefix + 矢印キー",
        "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）" => {
            "Prefix は既定で Ctrl+B（set -g prefix C-a を設定している場合は Ctrl+A）"
        }
        "SFTP 上传" => "SFTP アップロード",
        "SFTP 上传文件 / 文件夹到远端" => {
            "SFTP でファイル / フォルダをリモートへアップロード"
        }
        "SSH 连接" => "SSH 接続",
        "SSH 连接超时" => "SSH 接続タイムアウト",
        "Terminal.app（默认）" => "Terminal.app（既定）",
        "UI 框架：cpui (github.com/DEEIX-AI/cpui)" => {
            "UI フレームワーク：cpui (github.com/DEEIX-AI/cpui)"
        }
        "example.com 或 192.168.1.10" => "example.com または 192.168.1.10",
        "iTerm2（需授权）" => "iTerm2（許可が必要）",
        "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi" => {
            "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux がインストールされていません' >&2; fi"
        }
        "keyboard-interactive 认证失败" => "keyboard-interactive 認証に失敗しました",
        "keyboard-interactive 认证轮次过多" => {
            "keyboard-interactive 認証のやり取りが多すぎます"
        }
        "tmux attach -t <名>" => "tmux attach -t <名前>",
        "tmux kill-session -t <名>" => "tmux kill-session -t <名前>",
        "tmux new -s <名>" => "tmux new -s <名前>",
        "tmux 会话" => "tmux セッション",
        "tmux 快捷键速查" => "tmux ショートカット一覧",
        "tmux 改名失败（退出码 {status}）" => {
            "tmux の名前変更に失敗（終了コード {status}）"
        }
        "{err}；已以空列表启动" => "{err}；空のリストで起動しました",
        "{identity}（文件不存在）" => "{identity}（ファイルが存在しません）",
        "{identity}（权限过宽）" => "{identity}（権限が広すぎます）",
        "{identity}（路径无效）" => "{identity}（パスが無効です）",
        "{} 分钟前" => "{} 分前",
        "{} 天前" => "{} 日前",
        "{} 小时前" => "{} 時間前",
        "{} 窗口" => "{} ウィンドウ",
        "↑↓ / 回车" => "↑↓ / Enter",
        "★ 已收藏" => "★ お気に入り",
        "☆ 收藏" => "☆ お気に入りに追加",
        "⚠ 服务器主机密钥已变更" => "⚠ サーバーのホストキーが変更されました",
        "✓ 上传完成：{files} 个文件，{}" => "✓ アップロード完了：{files} ファイル、{}",
        "✗ 上传失败：{err}" => "✗ アップロード失敗：{err}",
        "「{}」({}) 将从配置中移除，此操作不可撤销。" => {
            "「{}」({}) を設定から削除します。この操作は取り消せません。"
        }
        "上下分屏（水平切分）" => "上下に分割（水平分割）",
        "上传文件到远端主机" => "リモートホストへファイルをアップロード",
        "上次指纹：{old}" => "前回のフィンガープリント：{old}",
        "下一个 / 上一个窗口" => "次の / 前のウィンドウ",
        "不可达" => "到達不可",
        "不是有效的主机配置文件: {e}" => "有効なホスト設定ファイルではありません: {e}",
        "与左 / 右窗格交换位置" => "左右のペインと位置を入れ替え",
        "主机列表" => "ホスト一覧",
        "主机地址" => "ホストアドレス",
        "主机地址包含非法字符" => "ホストアドレスに無効な文字が含まれています",
        "主机已删除" => "ホストを削除しました",
        "主机已更新" => "ホストを更新しました",
        "主机已添加" => "ホストを追加しました",
        "主题外观" => "テーマ外観",
        "仅当私钥已加密时填写" => "秘密鍵が暗号化されている場合のみ入力",
        "仅本机历史文件" => "ローカルの履歴ファイルのみ",
        "仅远端主机历史" => "リモートホストの履歴のみ",
        "从 {} 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "{} から {added} 台のホストをインポート（{skipped} 件をスキップ）"
        }
        "从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "~/.ssh/config から {added} 台のホストをインポート（{skipped} 件をスキップ）"
        }
        "从未" => "なし",
        "以列表选择窗口" => "一覧からウィンドウを選択",
        "会话" => "セッション",
        "会话名称" => "セッション名",
        "会话名称不能为空" => "セッション名は空にできません",
        "会话名称不能包含 . 、: 或控制字符" => {
            "セッション名に . 、: および制御文字は使用できません"
        }
        "会话结束" => "セッション終了",
        "例如 /tmp/uploads 或 . （远端家目录）" => {
            "例：/tmp/uploads または .（リモートのホームディレクトリ）"
        }
        "例如：dev、logs、work" => "例：dev、logs、work",
        "例如：生产 / 开发 / 测试，留空为未分组" => {
            "例：本番 / 開発 / テスト、空欄は未グループ"
        }
        "例如：生产服务器" => "例：本番サーバー",
        "保存" => "保存",
        "保存配置失败 ({}): {e}" => "設定の保存に失敗 ({}): {e}",
        "信任并继续" => "信頼して続行",
        "全部主机" => "すべてのホスト",
        "全部主机   {all_count}" => "すべてのホスト   {all_count}",
        "共 {} 个文件 · {}（文件夹将保留原有层级）" => {
            "合計 {} ファイル · {}（フォルダの階層は保持されます）"
        }
        "关于 Keyterm" => "Keyterm について",
        "关于 Keyterm（v{}）" => "Keyterm について（v{}）",
        "关闭" => "閉じる",
        "关闭当前窗口" => "現在のウィンドウを閉じる",
        "关闭当前窗格" => "現在のペインを閉じる",
        "关闭当前终端会话" => "現在の端末セッションを閉じる",
        "关闭指定会话" => "指定したセッションを閉じる",
        "关闭远端文件「{remote}」失败：{err}" => {
            "リモートファイル「{remote}」のクローズに失敗：{err}"
        }
        "其他" => "その他",
        "内置客户端" => "内蔵クライアント",
        "内置客户端（内嵌终端）" => "内蔵クライアント（内蔵端末）",
        "写入 {} 失败: {e}" => "{} への書き込みに失敗: {e}",
        "写入「{remote}」失败：{err}" => "「{remote}」への書き込みに失敗：{err}",
        "写入启动脚本失败: {e}" => "起動スクリプトの書き込みに失敗: {e}",
        "写入配置失败 ({}): {e}" => "設定の書き込みに失敗 ({}): {e}",
        "分组" => "グループ",
        "分组   {group_children}" => "グループ   {group_children}",
        "分组 {}" => "グループ {}",
        "切换 tmux 会话（⌘T）" => "tmux セッションを切り替え（⌘T）",
        "切换 tmux 会话（需先在内嵌终端连接主机）" => {
            "tmux セッションを切り替え（先に内蔵端末でホストへ接続してください）"
        }
        "切换上一个 / 下一个会话" => "前 / 次のセッションに切り替え",
        "切换到该会话" => "このセッションに切り替え",
        "切换外观（跟随系统 / 浅色 / 深色）" => {
            "外観を切り替え（システム / ライト / ダーク）"
        }
        "切换远端 tmux 会话" => "リモートの tmux セッションを切り替え",
        "列出全部会话" => "すべてのセッションを表示",
        "列出并选择会话" => "セッションを一覧から選択",
        "刚刚" => "たった今",
        "创建 Tokio 运行时失败" => "Tokio ランタイムの作成に失敗",
        "创建 {} 失败: {e}" => "{} の作成に失敗: {e}",
        "创建并进入" => "作成して接続",
        "创建远端文件「{remote}」失败：{err}" => {
            "リモートファイル「{remote}」の作成に失敗：{err}"
        }
        "创建远端目录「{parent}」失败：{err}" => {
            "リモートディレクトリ「{parent}」の作成に失敗：{err}"
        }
        "创建配置目录失败 ({}): {e}" => "設定ディレクトリの作成に失敗 ({}): {e}",
        "初始化 SFTP 会话失败：{err}" => "SFTP セッションの初期化に失敗：{err}",
        "删除" => "削除",
        "删除这台主机？" => "このホストを削除しますか？",
        "刷新" => "更新",
        "刷新延迟" => "遅延を再測定",
        "加载主机配置文件" => "ホスト設定ファイルを読み込む",
        "加载其他配置…" => "別の設定を読み込む…",
        "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。" => {
            "別の設定を読み込むと有効なホストファイルが切り替わり、以降の変更はそのファイルに保存されます。設定は常に既定のディレクトリに保存されます。"
        }
        "勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。" => {
            "チェックした内容は現在のホスト設定ファイルに平文で保存されます。ホスト編集でいつでも消去できます。"
        }
        "历史命令提示" => "履歴コマンド候補",
        "历史来源" => "履歴の取得元",
        "原名称" => "現在の名前",
        "参数过多\n{USAGE}" => "引数が多すぎます\n{USAGE}",
        "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增" => {
            "ホストをダブルクリックで接続 · 区切り線をドラッグして幅を調整 · ⌘F 検索 · ⌘N 追加"
        }
        "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录" => {
            "左のホストツリーからホストをダブルクリックすると、内蔵端末が開いて自動ログインします"
        }
        "取消" => "キャンセル",
        "取消收藏" => "お気に入りから削除",
        "只读解析并合并本机 OpenSSH 配置" => {
            "ローカルの OpenSSH 設定を読み取り専用で解析し結合"
        }
        "可选，便于区分用途" => "任意。用途の識別に便利です",
        "名称" => "名前",
        "名称不能包含 . 或 :" => "名前に . または : は使用できません",
        "名称不能包含 . 或 :；若同名会话已存在将直接接入" => {
            "名前に . または : は使用できません。同名セッションが既に存在する場合はそのまま接続します"
        }
        "后台上传" => "バックグラウンドでアップロード",
        "向上 / 向下翻页" => "ページアップ / ページダウン",
        "启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}" => {
            "SFTP サブシステムの起動に失敗（サーバーで sftp が無効の可能性）：{err}"
        }
        "启动 shell 失败：{err}" => "シェルの起動に失敗：{err}",
        "命令提示符" => "コマンドプロンプト",
        "在主机树中浏览与连接" => "ホストツリーで参照・接続",
        "基于 Rust + cpui 的原生 SSH 终端启动器" => {
            "Rust + cpui で構築したネイティブ SSH 端末ランチャー"
        }
        "备注" => "メモ",
        "复制 ssh 命令" => "ssh コマンドをコピー",
        "复制 ssh 命令 / 打开设置" => "ssh コマンドをコピー / 設定を開く",
        "复制命令" => "コマンドをコピー",
        "复制完整 ssh 命令（⌘C）" => "完全な ssh コマンドをコピー（⌘C）",
        "复制终端当前内容" => "端末の内容をコピー",
        "外观" => "外観",
        "外观与字体" => "外観とフォント",
        "大号（115%）" => "大（115%）",
        "字体" => "フォント",
        "完成" => "完了",
        "密码与口令仅用于本次连接，不会保存到配置文件。" => {
            "パスワードとパスフレーズは今回の接続のみに使用され、設定ファイルには保存されません。"
        }
        "导入 JSON" => "JSON をインポート",
        "导入 OpenSSH 配置文件" => "OpenSSH 設定ファイルをインポート",
        "导入 {added} 台主机（跳过 {skipped} 条无效记录）" => {
            "{added} 台のホストをインポート（無効な {skipped} 件をスキップ）"
        }
        "导入 ~/.ssh/config" => "~/.ssh/config をインポート",
        "导入与导出" => "インポート / エクスポート",
        "导入主机配置" => "ホスト設定をインポート",
        "导入其他 SSH 配置…" => "別の SSH 設定をインポート…",
        "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。" => {
            "インポート時は「アドレス + ポート + ユーザー名」で重複を除去します。保存のたびに .bak バックアップが作られます。"
        }
        "导出 JSON" => "JSON をエクスポート",
        "导出主机配置" => "ホスト設定をエクスポート",
        "导出失败 ({}): {e}" => "エクスポートに失敗 ({}): {e}",
        "将当前窗格移出为独立窗口" => "現在のペインを別ウィンドウへ切り離す",
        "尚未保存任何主机" => "ホストはまだ保存されていません",
        "尚未选择本地文件或文件夹" => {
            "ローカルのファイルまたはフォルダが選択されていません"
        }
        "展开主机面板" => "ホストパネルを展開",
        "左右分屏（垂直切分）" => "左右に分割（垂直分割）",
        "已切换到 tmux 会话「{name}」" => "tmux セッション「{name}」に切り替えました",
        "已切换回默认主机配置" => "既定のホスト設定に戻しました",
        "已加载配置「{}」（{} 台主机）" => "設定「{}」を読み込みました（{} 台）",
        "已取消收藏" => "お気に入りから削除しました",
        "已唤起运行中的 Keyterm" => "実行中の Keyterm をアクティブにしました",
        "已在内嵌终端连接「{}」" => "内蔵端末で「{}」に接続しました",
        "已在系统终端中连接「{}」" => "システム端末で「{}」に接続しました",
        "已复制 ssh 命令到剪贴板" => "ssh コマンドをクリップボードにコピーしました",
        "已复制终端内容到剪贴板" => "端末の内容をクリップボードにコピーしました",
        "已复制选中的终端文本" => "選択した端末テキストをコピーしました",
        "已导出 {} 台主机到 {}" => "{} 台のホストを {} へエクスポートしました",
        "已开始 SFTP 上传" => "SFTP アップロードを開始しました",
        "已恢复终端默认字号" => "端末の既定フォントサイズに戻しました",
        "已收藏置顶" => "お気に入りに追加し先頭に固定しました",
        "已断开 · {reason}" => "切断されました · {reason}",
        "已有实例在运行，但无法与之通信；请关闭旧窗口后重试" => {
            "既存のインスタンスが動作中ですが通信できません。古いウィンドウを閉じて再試行してください"
        }
        "已记住凭证" => "認証情報を保存しました",
        "已记住登录密码，下次连接将自动登录" => {
            "ログインパスワードを保存しました。次回接続時に自動ログインします"
        }
        "已连接" => "アタッチ済み",
        "已重命名为「{new}」" => "「{new}」に名前を変更しました",
        "序列化设置失败: {e}" => "設定のシリアライズに失敗: {e}",
        "序列化配置失败: {e}" => "設定のシリアライズに失敗: {e}",
        "延迟" => "遅延",
        "开始上传" => "アップロード開始",
        "开始选区 / 复制选区" => "選択開始 / 選択範囲をコピー",
        "开源许可" => "ライセンス",
        "当前加载的主机配置文件" => "現在読み込んでいるホスト設定ファイル",
        "当前平台暂不支持自动打开系统终端" => {
            "このプラットフォームではシステム端末の自動起動に対応していません"
        }
        "循环切换到下一个窗格" => "次のペインへ順に切り替え",
        "快捷键" => "ショートカット",
        "恢复终端默认字号" => "端末の既定フォントサイズに戻す",
        "恢复终端默认字号 {} px（⌘0）；当前 {} px" => {
            "端末の既定フォントサイズ {} px に戻す（⌘0）；現在 {} px"
        }
        "恢复默认" => "既定値に戻す",
        "恢复默认终端字号（⌘0）" => "端末の既定フォントサイズに戻す（⌘0）",
        "恢复默认配置" => "既定の設定に戻す",
        "打开 SFTP 通道失败：{err}" => "SFTP チャネルのオープンに失敗：{err}",
        "打开 tmux 改名通道失败：{e}" => "tmux 名前変更チャネルのオープンに失敗：{e}",
        "打开 tmux 查询通道失败：{e}" => "tmux 問い合わせチャネルのオープンに失敗：{e}",
        "打开会话通道失败：{err}" => "セッションチャネルのオープンに失敗：{err}",
        "打开所在目录" => "フォルダを開く",
        "执行 tmux list-sessions 失败：{e}" => "tmux list-sessions の実行に失敗：{e}",
        "执行 tmux rename-session 失败：{e}" => "tmux rename-session の実行に失敗：{e}",
        "拒绝连接" => "拒否",
        "按方向切换窗格" => "矢印方向でペインを選択",
        "探测中…" => "測定中…",
        "接入已有会话" => "既存セッションに接続",
        "搜索主机 / 刷新延迟" => "ホストを検索 / 遅延を再測定",
        "搜索主机…（⌘F）" => "ホストを検索…（⌘F）",
        "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示" => {
            "内蔵 SSH とシステム端末、SFTP アップロード、tmux セッション、履歴候補に対応"
        }
        "收藏主机" => "お気に入り",
        "收藏主机   {favorites_count}" => "お気に入り   {favorites_count}",
        "收藏后置顶显示" => "お気に入りにしたホストを先頭に固定",
        "收起主机面板" => "ホストパネルを折りたたむ",
        "断开并关闭该会话" => "切断してセッションを閉じる",
        "新名称" => "新しい名前",
        "新增 / 编辑 / 删除主机" => "ホストの追加 / 編集 / 削除",
        "新增主机" => "ホストを追加",
        "新增主机…" => "ホストを追加…",
        "新增主机到此分组…" => "このグループにホストを追加…",
        "新增主机（⌘N）" => "ホストを追加（⌘N）",
        "新建 tmux 会话" => "新しい tmux セッション",
        "新建 tmux 会话（⌘⇧T）" => "新しい tmux セッション（⌘⇧T）",
        "新建 tmux 会话（需先在内嵌终端连接主机）" => {
            "新しい tmux セッション（先に内蔵端末でホストへ接続してください）"
        }
        "新建会话" => "新しいセッション",
        "新建指定名称的会话" => "名前を指定してセッションを作成",
        "新建窗口" => "新しいウィンドウ",
        "无法启动终端 {terminal}: {e}" => "端末 {terminal} を起動できません: {e}",
        "无法打开 PowerShell: {e}" => "PowerShell を開けません: {e}",
        "无法打开 Terminal.app: {e}" => "Terminal.app を開けません: {e}",
        "无法打开 Windows Terminal: {e}" => "Windows Terminal を開けません: {e}",
        "无法打开命令提示符: {e}" => "コマンドプロンプトを開けません: {e}",
        "无法确定 known_hosts 所在目录" => "known_hosts のディレクトリを特定できません",
        "无法调用 iTerm2: {e}" => "iTerm2 を起動できません: {e}",
        "显示 tmux 内置快捷键帮助" => "tmux 内蔵のキーバインドヘルプを表示",
        "显示时钟" => "時計を表示",
        "显示窗格编号" => "ペイン番号を表示",
        "暂时收起历史候选框" => "履歴候補を一時的に閉じる",
        "更新 {} 失败: {e}" => "{} の更新に失敗: {e}",
        "替换配置失败 ({}): {e}" => "設定の置換に失敗 ({}): {e}",
        "最大化 / 还原当前窗格" => "現在のペインを最大化 / 元に戻す",
        "最近连接" => "最終接続",
        "最近连接主机   {}" => "最近の接続   {}",
        "服务器要求交互式认证" => "サーバーが対話型認証を要求しています",
        "未保存" => "未保存",
        "未分组" => "未グループ",
        "未分组   {}" => "未グループ   {}",
        "未找到 APPDATA 环境变量" => "APPDATA 環境変数が見つかりません",
        "未找到 HOME 环境变量" => "HOME 環境変数が見つかりません",
        "未找到 {}，无需导入" => "{} が見つからないため、インポートは不要です",
        "未找到 ~/.ssh/config" => "~/.ssh/config が見つかりません",
        "未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）" => {
            "利用可能な端末エミュレータが見つかりません（TERMINAL を設定するか gnome-terminal をインストールしてください）"
        }
        "未找到用户主目录" => "ユーザーのホームディレクトリが見つかりません",
        "本启动器中的主机别名，或 user@host:port" => {
            "本ランチャー内のホスト別名、または user@host:port"
        }
        "本机 + 远端主机" => "ローカル + リモート",
        "标准（100%）" => "標準（100%）",
        "校验主机密钥" => "ホストキーを検証",
        "正在上传 {file} · {} / {}（{}%）" => "{file} をアップロード中 · {} / {}（{}%）",
        "正在准备上传 {files} 个文件（{}）…" => {
            "{files} ファイル（{}）のアップロードを準備中…"
        }
        "正在探测延迟…" => "遅延を測定中…",
        "正在新建 tmux 会话「{name}」" => "tmux セッション「{name}」を作成中",
        "正在读取远端 tmux 会话…" => "リモートの tmux セッションを読み込み中…",
        "没有找到可上传的文件或文件夹" => {
            "アップロード可能なファイルまたはフォルダが見つかりません"
        }
        "浅色" => "ライト",
        "深色" => "ダーク",
        "清空" => "クリア",
        "清空已保存的密码与私钥口令" => "保存したパスワードとパスフレーズを消去",
        "清除已保存凭证" => "保存した認証情報を消去",
        "滚动与复制" => "スクロールとコピー",
        "版本 {}" => "バージョン {}",
        "特大（130%）" => "特大（130%）",
        "用户 {user}" => "ユーザー {user}",
        "用户取消认证" => "ユーザーが認証をキャンセルしました",
        "用户名" => "ユーザー名",
        "用户名包含非法字符" => "ユーザー名に無効な文字が含まれています",
        "界面字体" => "UI フォント",
        "界面文字大小" => "UI 文字サイズ",
        "界面缩放" => "UI ズーム",
        "界面语言" => "表示言語",
        "留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519" => {
            "空欄の場合は ssh の既定鍵を使用（例：~/.ssh/id_ed25519）"
        }
        "留空则使用当前系统用户" => "空欄の場合は現在のシステムユーザーを使用",
        "留空则使用私钥 / ssh-agent 认证" => "空欄の場合は秘密鍵 / ssh-agent で認証",
        "留空则连接时输入；填写后自动登录" => {
            "空欄なら接続時に入力、記載すると自動ログイン"
        }
        "登录" => "ログイン",
        "登录凭证（可选）" => "ログイン認証情報（任意）",
        "登录命令" => "ログインコマンド",
        "登录密码" => "ログインパスワード",
        "确认" => "確認",
        "确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。" => {
            "確認すると ~/.ssh/known_hosts に追記され、OpenSSH と共有されます。"
        }
        "私钥口令" => "秘密鍵のパスフレーズ",
        "私钥口令（可选）" => "秘密鍵のパスフレーズ（任意）",
        "私钥文件不存在，请检查路径" => {
            "秘密鍵ファイルが存在しません。パスを確認してください"
        }
        "私钥权限过宽，建议执行 chmod 600" => {
            "秘密鍵の権限が広すぎます。chmod 600 を実行してください"
        }
        "私钥路径不是有效文件" => "秘密鍵のパスが有効なファイルではありません",
        "移除该项" => "この項目を削除",
        "窗口" => "ウィンドウ",
        "窗格" => "ペイン",
        "立即连接到该主机" => "このホストに今すぐ接続",
        "端口" => "ポート",
        "端口需为 1–65535 的数字" => "ポートは 1〜65535 の数値で入力してください",
        "端口需在 1–65535 之间" => "ポートは 1〜65535 の範囲で指定してください",
        "粘贴最近一次复制的内容" => "最後にコピーした内容を貼り付け",
        "系统文字大小" => "システム文字サイズ",
        "系统终端 + ssh 命令" => "システム端末 + ssh コマンド",
        "系统默认" => "システム既定",
        "紧凑（90%）" => "コンパクト（90%）",
        "终端字号" => "端末フォントサイズ",
        "终端程序" => "端末プログラム",
        "终端等宽字体" => "端末等幅フォント",
        "编辑…" => "編集…",
        "编辑主机" => "ホストを編集",
        "脱离当前会话（保持后台运行）" => {
            "セッションから切断（バックグラウンドで維持）"
        }
        "自动探测" => "自動測定",
        "自动探测延迟（启动与每 30 秒刷新）" => {
            "遅延を自動測定（起動時と 30 秒ごと）"
        }
        "苹方 / PingFang SC" => "PingFang SC",
        "解析 {} 失败: {e}" => "{} の解析に失敗: {e}",
        "解析配置失败 ({}): {e}" => "設定の解析に失敗 ({}): {e}",
        "认证中" => "認証中",
        "认证响应数量不匹配" => "認証応答の数が一致しません",
        "认证失败：密码错误或服务器拒绝登录" => {
            "認証失敗：パスワードが間違っているか、サーバーに拒否されました"
        }
        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）" => {
            "パスワードとパスフレーズを記憶（現在の設定ファイルに平文保存、次回自動ログイン）"
        }
        "记住此密码（明文保存到当前主机配置，下次自动登录）" => {
            "このパスワードを記憶（現在のホスト設定に平文保存、次回自動ログイン）"
        }
        "记住首项输入（明文保存到当前主机配置）" => {
            "最初の入力を記憶（現在のホスト設定に平文保存）"
        }
        "设置与数据" => "設定とデータ",
        "设置与数据导入导出（⌘,）" => "設定とデータのインポート / エクスポート（⌘,）",
        "设置脚本权限失败: {e}" => "スクリプトの権限設定に失敗: {e}",
        "证书 / 密钥" => "証明書 / 鍵",
        "证书 / 私钥路径" => "証明書 / 秘密鍵のパス",
        "证书路径不能包含换行符" => "証明書のパスに改行は使用できません",
        "语言" => "言語",
        "请先在内嵌终端连接主机" => "先に内蔵端末でホストに接続してください",
        "请填写主机名称" => "ホスト名を入力してください",
        "请填写主机地址" => "ホストアドレスを入力してください",
        "请求 PTY 失败：{err}" => "PTY の要求に失敗：{err}",
        "读取 OpenSSH 证书 {cert_path} 失败：{e}" => {
            "OpenSSH 証明書 {cert_path} の読み取りに失敗：{e}"
        }
        "读取 {} 失败: {e}" => "{} の読み取りに失敗: {e}",
        "读取「{}」失败：{err}" => "「{}」の読み取りに失敗：{err}",
        "读取会话失败：{err}" => "セッション一覧の読み取りに失敗：{err}",
        "读取失败 ({}): {e}" => "読み取りに失敗 ({}): {e}",
        "读取本地文件「{}」失败：{err}" => {
            "ローカルファイル「{}」の読み取りに失敗：{err}"
        }
        "读取私钥 {} 失败：{err}" => "秘密鍵 {} の読み取りに失敗：{err}",
        "读取配置失败 ({}): {e}" => "設定の読み取りに失敗 ({}): {e}",
        "读取配置失败: {}" => "設定の読み取りに失敗: {}",
        "调整窗格大小" => "ペインサイズを変更",
        "调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app" => {
            "iTerm2 の起動に失敗：システム設定で本アプリからの iTerm2 制御を許可するか、Terminal.app を使用してください"
        }
        "跟随系统" => "システムに従う",
        "跳板机" => "踏み台ホスト",
        "跳板机包含非法字符" => "踏み台ホストに無効な文字が含まれています",
        "跳板机（可选）" => "踏み台ホスト（任意）",
        "跳转到指定编号窗口" => "番号でウィンドウへ移動",
        "输入 {}@{} 的密码" => "{}@{} のパスワードを入力",
        "输入命令时自动提示历史命令（灰色预览）" => {
            "入力中に履歴コマンドを候補表示（薄色プレビュー）"
        }
        "输入密码后按回车登录" => "パスワードを入力して Enter でログイン",
        "输入新的会话名称" => "新しいセッション名を入力",
        "进入 tmux 命令提示符" => "tmux コマンドプロンプトを開く",
        "进入复制 / 滚动模式" => "コピー / スクロールモードに入る",
        "远端暂无 tmux 会话，可点击下方「新建会话」启动" => {
            "リモートに tmux セッションはありません。下の「新しいセッション」から起動できます"
        }
        "远端目录「{base}」不存在或不可访问：{err}" => {
            "リモートディレクトリ「{base}」が存在しないかアクセスできません：{err}"
        }
        "远端目标目录" => "リモートの保存先ディレクトリ",
        "连接" => "接続",
        "连接中" => "接続中",
        "连接凭证" => "接続認証情報",
        "连接失败：{err}" => "接続に失敗：{err}",
        "连接方式" => "接続方式",
        "连接次数" => "接続回数",
        "连接超时（{connect_timeout} 秒）" => {
            "接続がタイムアウトしました（{connect_timeout} 秒）"
        }
        "退出复制模式" => "コピーモードを終了",
        "选择一台主机开始连接" => "ホストを選択して接続を開始",
        "选择并接受历史命令提示" => "履歴候補を選択して適用",
        "选择文件…" => "ファイルを選択…",
        "选择文件夹…" => "フォルダを選択…",
        "选择私钥文件" => "秘密鍵ファイルを選択",
        "选择要上传的文件" => "アップロードするファイルを選択",
        "选择要上传的文件夹（含子目录）" => {
            "アップロードするフォルダを選択（サブフォルダを含む）"
        }
        "配置与数据" => "設定とデータ",
        "重命名 tmux 会话" => "tmux セッションの名前を変更",
        "重命名会话" => "セッション名を変更",
        "重命名失败：{err}" => "名前の変更に失敗：{err}",
        "重命名当前会话" => "現在のセッション名を変更",
        "重命名当前窗口" => "現在のウィンドウ名を変更",
        "重新加载 tmux.conf" => "tmux.conf を再読み込み",
        "重新探测连接延迟（⌘R）" => "接続遅延を再測定（⌘R）",
        "附加参数" => "追加引数",
        "额外 SSH 参数中的引号未闭合" => "追加 SSH 引数の引用符が閉じられていません",
        "额外 SSH 参数包含不允许的 shell 字符" => {
            "追加 SSH 引数に許可されていないシェル文字が含まれています"
        }
        "额外 SSH 参数（可选）" => "追加 SSH 引数（任意）",
        "首次连接该主机，请确认主机密钥指纹" => {
            "このホストへの初回接続です。ホストキーのフィンガープリントを確認してください"
        }
        "默认密钥" => "既定の鍵",
        _ => "",
    }
}

fn ko(key: &str) -> &'static str {
    match key {
        "\r\n\x1b[31m[SFTP 上传失败：{err}]\x1b[0m\r\n" => {
            "\r\n\x1b[31m[SFTP 업로드 실패: {err}]\x1b[0m\r\n"
        }
        "\r\n\x1b[90m[SFTP 上传完成：{files} 个文件，{} 字节]\x1b[0m\r\n" => {
            "\r\n\x1b[90m[SFTP 업로드 완료: {files}개 파일, {}바이트]\x1b[0m\r\n"
        }
        "\x1b[31m拒绝连接：服务器主机密钥已被 @revoked 撤销（{}）\x1b[0m\r\n" => {
            "\x1b[31m연결 거부: 서버 호스트 키가 @revoked로 폐기됨({})\x1b[0m\r\n"
        }
        "\x1b[33m写入 known_hosts 失败：{err}\x1b[0m\r\n" => {
            "\x1b[33mknown_hosts 쓰기 실패: {err}\x1b[0m\r\n"
        }
        "\x1b[90mKeyterm 内置客户端 · 正在连接 {}@{}:{}\x1b[0m\r\n" => {
            "\x1b[90mKeyterm 내장 클라이언트 · {}@{}:{} 연결 중\x1b[0m\r\n"
        }
        "10 秒" => "10초",
        "20 秒" => "20초",
        "30 秒" => "30초",
        "5 秒" => "5초",
        "Keyterm 图标" => "Keyterm 아이콘",
        "Prefix + Ctrl+方向键" => "Prefix + Ctrl+방향키",
        "Prefix + 方向键" => "Prefix + 방향키",
        "Prefix 默认为 Ctrl+B（若配置过 set -g prefix C-a，则为 Ctrl+A）" => {
            "Prefix 기본값은 Ctrl+B입니다(set -g prefix C-a 설정 시 Ctrl+A)"
        }
        "SFTP 上传" => "SFTP 업로드",
        "SFTP 上传文件 / 文件夹到远端" => "SFTP로 파일 / 폴더를 원격 호스트에 업로드",
        "SSH 连接" => "SSH 연결",
        "SSH 连接超时" => "SSH 연결 시간 초과",
        "Terminal.app（默认）" => "Terminal.app(기본)",
        "UI 框架：cpui (github.com/DEEIX-AI/cpui)" => {
            "UI 프레임워크: cpui (github.com/DEEIX-AI/cpui)"
        }
        "example.com 或 192.168.1.10" => "example.com 또는 192.168.1.10",
        "iTerm2（需授权）" => "iTerm2(권한 필요)",
        "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux 未安装' >&2; fi" => {
            "if command -v tmux >/dev/null 2>&1; then if tmux has-session -t {target} 2>/dev/null; then if [ -n \"$TMUX\" ]; then tmux switch-client -t {target}; else tmux attach-session -t {target}; fi; else if [ -n \"$TMUX\" ]; then tmux new-session -d -s {q} && tmux switch-client -t {target}; else tmux new-session -s {q}; fi; fi; else echo 'tmux가 설치되지 않음' >&2; fi"
        }
        "keyboard-interactive 认证失败" => "keyboard-interactive 인증 실패",
        "keyboard-interactive 认证轮次过多" => {
            "keyboard-interactive 인증 횟수가 너무 많습니다"
        }
        "tmux attach -t <名>" => "tmux attach -t <이름>",
        "tmux kill-session -t <名>" => "tmux kill-session -t <이름>",
        "tmux new -s <名>" => "tmux new -s <이름>",
        "tmux 会话" => "tmux 세션",
        "tmux 快捷键速查" => "tmux 단축키 요약",
        "tmux 改名失败（退出码 {status}）" => "tmux 이름 변경 실패(종료 코드 {status})",
        "{err}；已以空列表启动" => "{err}. 빈 목록으로 시작했습니다",
        "{identity}（文件不存在）" => "{identity}(파일 없음)",
        "{identity}（权限过宽）" => "{identity}(권한이 너무 넓음)",
        "{identity}（路径无效）" => "{identity}(잘못된 경로)",
        "{} 分钟前" => "{}분 전",
        "{} 天前" => "{}일 전",
        "{} 小时前" => "{}시간 전",
        "{} 窗口" => "{}개 창",
        "↑↓ / 回车" => "↑↓ / Enter",
        "★ 已收藏" => "★ 즐겨찾기",
        "☆ 收藏" => "☆ 즐겨찾기 추가",
        "⚠ 服务器主机密钥已变更" => "⚠ 서버 호스트 키가 변경되었습니다",
        "✓ 上传完成：{files} 个文件，{}" => "✓ 업로드 완료: {files}개 파일, {}",
        "✗ 上传失败：{err}" => "✗ 업로드 실패: {err}",
        "「{}」({}) 将从配置中移除，此操作不可撤销。" => {
            "\"{}\"({})을(를) 설정에서 제거합니다. 이 작업은 되돌릴 수 없습니다."
        }
        "上下分屏（水平切分）" => "위/아래 분할(수평 분할)",
        "上传文件到远端主机" => "원격 호스트에 파일 업로드",
        "上次指纹：{old}" => "이전 지문: {old}",
        "下一个 / 上一个窗口" => "다음 / 이전 창",
        "不可达" => "연결 불가",
        "不是有效的主机配置文件: {e}" => "유효한 호스트 설정 파일이 아닙니다: {e}",
        "与左 / 右窗格交换位置" => "왼쪽 / 오른쪽 패널과 위치 교환",
        "主机列表" => "호스트 목록",
        "主机地址" => "호스트 주소",
        "主机地址包含非法字符" => "호스트 주소에 잘못된 문자가 포함되어 있습니다",
        "主机已删除" => "호스트를 삭제했습니다",
        "主机已更新" => "호스트를 업데이트했습니다",
        "主机已添加" => "호스트를 추가했습니다",
        "主题外观" => "테마 외관",
        "仅当私钥已加密时填写" => "개인 키가 암호화된 경우에만 입력",
        "仅本机历史文件" => "로컬 기록 파일만",
        "仅远端主机历史" => "원격 호스트 기록만",
        "从 {} 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "{}에서 {added}대 호스트 가져옴({skipped}건 건너뜀)"
        }
        "从 ~/.ssh/config 导入 {added} 台主机（跳过 {skipped} 条）" => {
            "~/.ssh/config에서 {added}대 호스트 가져옴({skipped}건 건너뜀)"
        }
        "从未" => "없음",
        "以列表选择窗口" => "목록에서 창 선택",
        "会话" => "세션",
        "会话名称" => "세션 이름",
        "会话名称不能为空" => "세션 이름은 비워 둘 수 없습니다",
        "会话名称不能包含 . 、: 或控制字符" => {
            "세션 이름에는 . , : 및 제어 문자를 사용할 수 없습니다"
        }
        "会话结束" => "세션 종료",
        "例如 /tmp/uploads 或 . （远端家目录）" => {
            "예: /tmp/uploads 또는 .(원격 홈 디렉터리)"
        }
        "例如：dev、logs、work" => "예: dev, logs, work",
        "例如：生产 / 开发 / 测试，留空为未分组" => {
            "예: 운영 / 개발 / 테스트, 비워 두면 미분류"
        }
        "例如：生产服务器" => "예: 운영 서버",
        "保存" => "저장",
        "保存配置失败 ({}): {e}" => "설정 저장 실패 ({}): {e}",
        "信任并继续" => "신뢰하고 계속",
        "全部主机" => "모든 호스트",
        "全部主机   {all_count}" => "모든 호스트   {all_count}",
        "共 {} 个文件 · {}（文件夹将保留原有层级）" => {
            "총 {}개 파일 · {}(폴더 계층 유지)"
        }
        "关于 Keyterm" => "Keyterm 정보",
        "关于 Keyterm（v{}）" => "Keyterm 정보(v{})",
        "关闭" => "닫기",
        "关闭当前窗口" => "현재 창 닫기",
        "关闭当前窗格" => "현재 패널 닫기",
        "关闭当前终端会话" => "현재 터미널 세션 닫기",
        "关闭指定会话" => "지정한 세션 종료",
        "关闭远端文件「{remote}」失败：{err}" => {
            "원격 파일 \"{remote}\" 닫기 실패: {err}"
        }
        "其他" => "기타",
        "内置客户端" => "내장 클라이언트",
        "内置客户端（内嵌终端）" => "내장 클라이언트(내장 터미널)",
        "写入 {} 失败: {e}" => "{} 쓰기 실패: {e}",
        "写入「{remote}」失败：{err}" => "\"{remote}\" 쓰기 실패: {err}",
        "写入启动脚本失败: {e}" => "실행 스크립트 쓰기 실패: {e}",
        "写入配置失败 ({}): {e}" => "설정 쓰기 실패 ({}): {e}",
        "分组" => "그룹",
        "分组   {group_children}" => "그룹   {group_children}",
        "分组 {}" => "그룹 {}",
        "切换 tmux 会话（⌘T）" => "tmux 세션 전환(⌘T)",
        "切换 tmux 会话（需先在内嵌终端连接主机）" => {
            "tmux 세션 전환(먼저 내장 터미널에서 호스트에 연결하세요)"
        }
        "切换上一个 / 下一个会话" => "이전 / 다음 세션으로 전환",
        "切换到该会话" => "이 세션으로 전환",
        "切换外观（跟随系统 / 浅色 / 深色）" => "외관 전환(시스템 / 라이트 / 다크)",
        "切换远端 tmux 会话" => "원격 tmux 세션 전환",
        "列出全部会话" => "모든 세션 나열",
        "列出并选择会话" => "세션 목록에서 선택",
        "刚刚" => "방금 전",
        "创建 Tokio 运行时失败" => "Tokio 런타임 생성 실패",
        "创建 {} 失败: {e}" => "{} 생성 실패: {e}",
        "创建并进入" => "만들고 연결",
        "创建远端文件「{remote}」失败：{err}" => {
            "원격 파일 \"{remote}\" 생성 실패: {err}"
        }
        "创建远端目录「{parent}」失败：{err}" => {
            "원격 디렉터리 \"{parent}\" 생성 실패: {err}"
        }
        "创建配置目录失败 ({}): {e}" => "설정 디렉터리 생성 실패 ({}): {e}",
        "初始化 SFTP 会话失败：{err}" => "SFTP 세션 초기화 실패: {err}",
        "删除" => "삭제",
        "删除这台主机？" => "이 호스트를 삭제할까요?",
        "刷新" => "새로고침",
        "刷新延迟" => "지연 시간 재측정",
        "加载主机配置文件" => "호스트 설정 파일 불러오기",
        "加载其他配置…" => "다른 설정 불러오기…",
        "加载其他配置会切换当前生效的主机文件，之后的增删改都会写回该文件；设置始终保存在默认目录。" => {
            "다른 설정을 불러오면 활성 호스트 파일이 바뀌고 이후 변경은 해당 파일에 저장됩니다. 설정은 항상 기본 디렉터리에 보관됩니다."
        }
        "勾选内容将明文写入当前主机配置文件；可在主机编辑中随时清除。" => {
            "선택한 항목은 현재 호스트 설정 파일에 평문으로 저장되며 호스트 편집에서 언제든 지울 수 있습니다."
        }
        "历史命令提示" => "명령 기록 자동 완성",
        "历史来源" => "기록 출처",
        "原名称" => "기존 이름",
        "参数过多\n{USAGE}" => "인자가 너무 많습니다\n{USAGE}",
        "双击主机连接 · 拖拽分隔条调整面板宽度 · ⌘F 搜索 · ⌘N 新增" => {
            "호스트 더블클릭으로 연결 · 구분선 드래그로 패널 너비 조절 · ⌘F 검색 · ⌘N 추가"
        }
        "双击左侧主机树中的任意主机，即可打开内嵌终端并自动登录" => {
            "왼쪽 호스트 트리에서 호스트를 더블클릭하면 내장 터미널이 열리고 자동 로그인합니다"
        }
        "取消" => "취소",
        "取消收藏" => "즐겨찾기 해제",
        "只读解析并合并本机 OpenSSH 配置" => {
            "로컬 OpenSSH 설정을 읽기 전용으로 분석해 병합"
        }
        "可选，便于区分用途" => "선택 사항, 용도 구분용",
        "名称" => "이름",
        "名称不能包含 . 或 :" => "이름에는 . 또는 :를 사용할 수 없습니다",
        "名称不能包含 . 或 :；若同名会话已存在将直接接入" => {
            "이름에는 . 또는 :를 사용할 수 없습니다. 같은 이름의 세션이 있으면 바로 연결합니다"
        }
        "后台上传" => "백그라운드 업로드",
        "向上 / 向下翻页" => "페이지 위 / 아래",
        "启动 SFTP 子系统失败（服务器可能未开启 sftp）：{err}" => {
            "SFTP 하위 시스템 시작 실패(서버에서 sftp가 꺼져 있을 수 있음): {err}"
        }
        "启动 shell 失败：{err}" => "셸 시작 실패: {err}",
        "命令提示符" => "명령 프롬프트",
        "在主机树中浏览与连接" => "호스트 트리에서 탐색 및 연결",
        "基于 Rust + cpui 的原生 SSH 终端启动器" => {
            "Rust + cpui로 만든 네이티브 SSH 터미널 런처"
        }
        "备注" => "메모",
        "复制 ssh 命令" => "ssh 명령 복사",
        "复制 ssh 命令 / 打开设置" => "ssh 명령 복사 / 설정 열기",
        "复制命令" => "명령 복사",
        "复制完整 ssh 命令（⌘C）" => "전체 ssh 명령 복사(⌘C)",
        "复制终端当前内容" => "터미널 내용 복사",
        "外观" => "외관",
        "外观与字体" => "외관 및 글꼴",
        "大号（115%）" => "큰 글씨(115%)",
        "字体" => "글꼴",
        "完成" => "완료",
        "密码与口令仅用于本次连接，不会保存到配置文件。" => {
            "비밀번호와 암호 구문은 이번 연결에만 사용되며 설정 파일에 저장되지 않습니다."
        }
        "导入 JSON" => "JSON 가져오기",
        "导入 OpenSSH 配置文件" => "OpenSSH 설정 파일 가져오기",
        "导入 {added} 台主机（跳过 {skipped} 条无效记录）" => {
            "{added}대 호스트 가져옴(잘못된 {skipped}건 건너뜀)"
        }
        "导入 ~/.ssh/config" => "~/.ssh/config 가져오기",
        "导入与导出" => "가져오기 / 내보내기",
        "导入主机配置" => "호스트 설정 가져오기",
        "导入其他 SSH 配置…" => "다른 SSH 설정 가져오기…",
        "导入时按「地址 + 端口 + 用户名」自动去重；每次保存会自动保留 .bak 备份。" => {
            "가져올 때 '주소 + 포트 + 사용자' 기준으로 중복을 제거하며, 저장 시마다 .bak 백업을 남깁니다."
        }
        "导出 JSON" => "JSON 내보내기",
        "导出主机配置" => "호스트 설정 내보내기",
        "导出失败 ({}): {e}" => "내보내기 실패 ({}): {e}",
        "将当前窗格移出为独立窗口" => "현재 패널을 별도 창으로 분리",
        "尚未保存任何主机" => "저장된 호스트가 없습니다",
        "尚未选择本地文件或文件夹" => "로컬 파일 또는 폴더를 선택하지 않았습니다",
        "展开主机面板" => "호스트 패널 펼치기",
        "左右分屏（垂直切分）" => "좌우 분할(수직 분할)",
        "已切换到 tmux 会话「{name}」" => "tmux 세션 \"{name}\"으로 전환했습니다",
        "已切换回默认主机配置" => "기본 호스트 설정으로 돌아갔습니다",
        "已加载配置「{}」（{} 台主机）" => "설정 \"{}\"을(를) 불러왔습니다({}대)",
        "已取消收藏" => "즐겨찾기에서 제거했습니다",
        "已唤起运行中的 Keyterm" => "실행 중인 Keyterm을 활성화했습니다",
        "已在内嵌终端连接「{}」" => "내장 터미널에서 \"{}\"에 연결했습니다",
        "已在系统终端中连接「{}」" => "시스템 터미널에서 \"{}\"에 연결했습니다",
        "已复制 ssh 命令到剪贴板" => "ssh 명령을 클립보드에 복사했습니다",
        "已复制终端内容到剪贴板" => "터미널 내용을 클립보드에 복사했습니다",
        "已复制选中的终端文本" => "선택한 터미널 텍스트를 복사했습니다",
        "已导出 {} 台主机到 {}" => "{}대 호스트를 {}로 내보냈습니다",
        "已开始 SFTP 上传" => "SFTP 업로드를 시작했습니다",
        "已恢复终端默认字号" => "터미널 기본 글꼴 크기로 복원했습니다",
        "已收藏置顶" => "즐겨찾기에 추가하고 맨 위로 고정했습니다",
        "已断开 · {reason}" => "연결 끊김 · {reason}",
        "已有实例在运行，但无法与之通信；请关闭旧窗口后重试" => {
            "실행 중인 인스턴스가 있지만 통신할 수 없습니다. 이전 창을 닫고 다시 시도하세요"
        }
        "已记住凭证" => "인증 정보를 저장했습니다",
        "已记住登录密码，下次连接将自动登录" => {
            "로그인 비밀번호를 저장했습니다. 다음 연결 시 자동 로그인합니다"
        }
        "已连接" => "연결됨",
        "已重命名为「{new}」" => "\"{new}\"(으)로 이름을 바꿨습니다",
        "序列化设置失败: {e}" => "설정 직렬화 실패: {e}",
        "序列化配置失败: {e}" => "설정 직렬화 실패: {e}",
        "延迟" => "지연",
        "开始上传" => "업로드 시작",
        "开始选区 / 复制选区" => "선택 시작 / 선택 영역 복사",
        "开源许可" => "라이선스",
        "当前加载的主机配置文件" => "현재 불러온 호스트 설정 파일",
        "当前平台暂不支持自动打开系统终端" => {
            "이 플랫폼에서는 시스템 터미널 자동 실행을 지원하지 않습니다"
        }
        "循环切换到下一个窗格" => "다음 패널로 순환 전환",
        "快捷键" => "단축키",
        "恢复终端默认字号" => "터미널 기본 글꼴 크기 복원",
        "恢复终端默认字号 {} px（⌘0）；当前 {} px" => {
            "터미널 기본 글꼴 크기를 {} px로 복원(⌘0); 현재 {} px"
        }
        "恢复默认" => "기본값 복원",
        "恢复默认终端字号（⌘0）" => "터미널 기본 글꼴 크기 복원(⌘0)",
        "恢复默认配置" => "기본 설정 복원",
        "打开 SFTP 通道失败：{err}" => "SFTP 채널 열기 실패: {err}",
        "打开 tmux 改名通道失败：{e}" => "tmux 이름 변경 채널 열기 실패: {e}",
        "打开 tmux 查询通道失败：{e}" => "tmux 조회 채널 열기 실패: {e}",
        "打开会话通道失败：{err}" => "세션 채널 열기 실패: {err}",
        "打开所在目录" => "포함된 폴더 열기",
        "执行 tmux list-sessions 失败：{e}" => "tmux list-sessions 실행 실패: {e}",
        "执行 tmux rename-session 失败：{e}" => "tmux rename-session 실행 실패: {e}",
        "拒绝连接" => "거부",
        "按方向切换窗格" => "방향키로 패널 선택",
        "探测中…" => "측정 중…",
        "接入已有会话" => "기존 세션에 연결",
        "搜索主机 / 刷新延迟" => "호스트 검색 / 지연 재측정",
        "搜索主机…（⌘F）" => "호스트 검색…(⌘F)",
        "支持内置 SSH 与系统终端、SFTP 上传、tmux 会话、历史命令提示" => {
            "내장 SSH 및 시스템 터미널, SFTP 업로드, tmux 세션, 명령 기록 힌트 지원"
        }
        "收藏主机" => "즐겨찾기",
        "收藏主机   {favorites_count}" => "즐겨찾기   {favorites_count}",
        "收藏后置顶显示" => "즐겨찾기 시 맨 위에 고정",
        "收起主机面板" => "호스트 패널 접기",
        "断开并关闭该会话" => "연결을 끊고 세션 닫기",
        "新名称" => "새 이름",
        "新增 / 编辑 / 删除主机" => "호스트 추가 / 편집 / 삭제",
        "新增主机" => "호스트 추가",
        "新增主机…" => "호스트 추가…",
        "新增主机到此分组…" => "이 그룹에 호스트 추가…",
        "新增主机（⌘N）" => "호스트 추가(⌘N)",
        "新建 tmux 会话" => "새 tmux 세션",
        "新建 tmux 会话（⌘⇧T）" => "새 tmux 세션(⌘⇧T)",
        "新建 tmux 会话（需先在内嵌终端连接主机）" => {
            "새 tmux 세션(먼저 내장 터미널에서 호스트에 연결하세요)"
        }
        "新建会话" => "새 세션",
        "新建指定名称的会话" => "이름을 지정해 세션 생성",
        "新建窗口" => "새 창",
        "无法启动终端 {terminal}: {e}" => "터미널 {terminal} 실행 실패: {e}",
        "无法打开 PowerShell: {e}" => "PowerShell 열기 실패: {e}",
        "无法打开 Terminal.app: {e}" => "Terminal.app 열기 실패: {e}",
        "无法打开 Windows Terminal: {e}" => "Windows Terminal 열기 실패: {e}",
        "无法打开命令提示符: {e}" => "명령 프롬프트 열기 실패: {e}",
        "无法确定 known_hosts 所在目录" => "known_hosts 디렉터리를 확인할 수 없습니다",
        "无法调用 iTerm2: {e}" => "iTerm2 실행 실패: {e}",
        "显示 tmux 内置快捷键帮助" => "tmux 내장 단축키 도움말 표시",
        "显示时钟" => "시계 표시",
        "显示窗格编号" => "패널 번호 표시",
        "暂时收起历史候选框" => "기록 후보 창 일시 닫기",
        "更新 {} 失败: {e}" => "{} 업데이트 실패: {e}",
        "替换配置失败 ({}): {e}" => "설정 교체 실패 ({}): {e}",
        "最大化 / 还原当前窗格" => "현재 패널 최대화 / 복원",
        "最近连接" => "최근 연결",
        "最近连接主机   {}" => "최근 호스트   {}",
        "服务器要求交互式认证" => "서버가 대화형 인증을 요구합니다",
        "未保存" => "저장 안 됨",
        "未分组" => "미분류",
        "未分组   {}" => "미분류   {}",
        "未找到 APPDATA 环境变量" => "APPDATA 환경 변수를 찾을 수 없습니다",
        "未找到 HOME 环境变量" => "HOME 환경 변수를 찾을 수 없습니다",
        "未找到 {}，无需导入" => "{}을(를) 찾지 못했습니다. 가져올 필요가 없습니다",
        "未找到 ~/.ssh/config" => "~/.ssh/config를 찾을 수 없습니다",
        "未找到可用的终端模拟器（可设置 TERMINAL 环境变量或安装 gnome-terminal）" => {
            "사용 가능한 터미널 에뮬레이터가 없습니다(TERMINAL 설정 또는 gnome-terminal 설치)"
        }
        "未找到用户主目录" => "사용자 홈 디렉터리를 찾을 수 없습니다",
        "本启动器中的主机别名，或 user@host:port" => {
            "이 런처의 호스트 별칭 또는 user@host:port"
        }
        "本机 + 远端主机" => "로컬 + 원격 호스트",
        "标准（100%）" => "보통(100%)",
        "校验主机密钥" => "호스트 키 확인",
        "正在上传 {file} · {} / {}（{}%）" => "{file} 업로드 중 · {} / {} ({}%)",
        "正在准备上传 {files} 个文件（{}）…" => "{files}개 파일({}) 업로드 준비 중…",
        "正在探测延迟…" => "지연 측정 중…",
        "正在新建 tmux 会话「{name}」" => "tmux 세션 \"{name}\" 생성 중",
        "正在读取远端 tmux 会话…" => "원격 tmux 세션 읽는 중…",
        "没有找到可上传的文件或文件夹" => "업로드할 파일이나 폴더를 찾지 못했습니다",
        "浅色" => "라이트",
        "深色" => "다크",
        "清空" => "지우기",
        "清空已保存的密码与私钥口令" => "저장된 비밀번호 및 암호 구문 지우기",
        "清除已保存凭证" => "저장된 인증 정보 지우기",
        "滚动与复制" => "스크롤 및 복사",
        "版本 {}" => "버전 {}",
        "特大（130%）" => "아주 큼(130%)",
        "用户 {user}" => "사용자 {user}",
        "用户取消认证" => "사용자가 인증을 취소했습니다",
        "用户名" => "사용자 이름",
        "用户名包含非法字符" => "사용자 이름에 잘못된 문자가 포함되어 있습니다",
        "界面字体" => "UI 글꼴",
        "界面文字大小" => "UI 글자 크기",
        "界面缩放" => "UI 확대/축소",
        "界面语言" => "인터페이스 언어",
        "留空则使用 ssh 默认密钥，例如 ~/.ssh/id_ed25519" => {
            "비워 두면 ssh 기본 키 사용(예: ~/.ssh/id_ed25519)"
        }
        "留空则使用当前系统用户" => "비워 두면 현재 시스템 사용자 사용",
        "留空则使用私钥 / ssh-agent 认证" => "비워 두면 개인 키 / ssh-agent 인증 사용",
        "留空则连接时输入；填写后自动登录" => {
            "비워 두면 연결 시 입력, 입력하면 자동 로그인"
        }
        "登录" => "로그인",
        "登录凭证（可选）" => "로그인 인증 정보(선택)",
        "登录命令" => "로그인 명령",
        "登录密码" => "로그인 비밀번호",
        "确认" => "확인",
        "确认后将写入 ~/.ssh/known_hosts，与 OpenSSH 共用。" => {
            "확인하면 ~/.ssh/known_hosts에 기록되며 OpenSSH와 공유됩니다."
        }
        "私钥口令" => "개인 키 암호 구문",
        "私钥口令（可选）" => "개인 키 암호 구문(선택)",
        "私钥文件不存在，请检查路径" => "개인 키 파일이 없습니다. 경로를 확인하세요",
        "私钥权限过宽，建议执行 chmod 600" => {
            "개인 키 권한이 너무 넓습니다. chmod 600을 실행하세요"
        }
        "私钥路径不是有效文件" => "개인 키 경로가 올바른 파일이 아닙니다",
        "移除该项" => "항목 제거",
        "窗口" => "창",
        "窗格" => "패널",
        "立即连接到该主机" => "지금 이 호스트에 연결",
        "端口" => "포트",
        "端口需为 1–65535 的数字" => "포트는 1~65535 사이의 숫자여야 합니다",
        "端口需在 1–65535 之间" => "포트는 1~65535 사이여야 합니다",
        "粘贴最近一次复制的内容" => "가장 최근에 복사한 내용 붙여넣기",
        "系统文字大小" => "시스템 글자 크기",
        "系统终端 + ssh 命令" => "시스템 터미널 + ssh 명령",
        "系统默认" => "시스템 기본값",
        "紧凑（90%）" => "작게(90%)",
        "终端字号" => "터미널 글꼴 크기",
        "终端程序" => "터미널 프로그램",
        "终端等宽字体" => "터미널 고정폭 글꼴",
        "编辑…" => "편집…",
        "编辑主机" => "호스트 편집",
        "脱离当前会话（保持后台运行）" => "현재 세션에서 분리(백그라운드 유지)",
        "自动探测" => "자동 측정",
        "自动探测延迟（启动与每 30 秒刷新）" => {
            "지연 자동 측정(시작 시 및 30초마다)"
        }
        "苹方 / PingFang SC" => "PingFang SC",
        "解析 {} 失败: {e}" => "{} 분석 실패: {e}",
        "解析配置失败 ({}): {e}" => "설정 분석 실패 ({}): {e}",
        "认证中" => "인증 중",
        "认证响应数量不匹配" => "인증 응답 개수가 일치하지 않습니다",
        "认证失败：密码错误或服务器拒绝登录" => {
            "인증 실패: 비밀번호가 틀렸거나 서버가 로그인을 거부했습니다"
        }
        "记住密码与私钥口令（明文保存到当前配置文件，下次自动登录）" => {
            "비밀번호 및 암호 구문 저장(현재 설정 파일에 평문 저장, 다음 연결 시 자동 로그인)"
        }
        "记住此密码（明文保存到当前主机配置，下次自动登录）" => {
            "이 비밀번호 저장(현재 호스트 설정에 평문 저장, 다음 연결 시 자동 로그인)"
        }
        "记住首项输入（明文保存到当前主机配置）" => {
            "첫 번째 입력 저장(현재 호스트 설정에 평문 저장)"
        }
        "设置与数据" => "설정 및 데이터",
        "设置与数据导入导出（⌘,）" => "설정 및 데이터 가져오기/내보내기(⌘,)",
        "设置脚本权限失败: {e}" => "스크립트 권한 설정 실패: {e}",
        "证书 / 密钥" => "인증서 / 키",
        "证书 / 私钥路径" => "인증서 / 개인 키 경로",
        "证书路径不能包含换行符" => "인증서 경로에는 줄바꿈을 사용할 수 없습니다",
        "语言" => "언어",
        "请先在内嵌终端连接主机" => "먼저 내장 터미널에서 호스트에 연결하세요",
        "请填写主机名称" => "호스트 이름을 입력하세요",
        "请填写主机地址" => "호스트 주소를 입력하세요",
        "请求 PTY 失败：{err}" => "PTY 요청 실패: {err}",
        "读取 OpenSSH 证书 {cert_path} 失败：{e}" => {
            "OpenSSH 인증서 {cert_path} 읽기 실패: {e}"
        }
        "读取 {} 失败: {e}" => "{} 읽기 실패: {e}",
        "读取「{}」失败：{err}" => "\"{}\" 읽기 실패: {err}",
        "读取会话失败：{err}" => "세션 목록 읽기 실패: {err}",
        "读取失败 ({}): {e}" => "읽기 실패 ({}): {e}",
        "读取本地文件「{}」失败：{err}" => "로컬 파일 \"{}\" 읽기 실패: {err}",
        "读取私钥 {} 失败：{err}" => "개인 키 {} 읽기 실패: {err}",
        "读取配置失败 ({}): {e}" => "설정 읽기 실패 ({}): {e}",
        "读取配置失败: {}" => "설정 읽기 실패: {}",
        "调整窗格大小" => "패널 크기 조절",
        "调用 iTerm2 失败：请在系统设置中允许本应用控制 iTerm2，或改用 Terminal.app" => {
            "iTerm2 실행 실패: 시스템 설정에서 이 앱의 iTerm2 제어를 허용하거나 Terminal.app을 사용하세요"
        }
        "跟随系统" => "시스템 설정 따르기",
        "跳板机" => "점프 호스트",
        "跳板机包含非法字符" => "점프 호스트에 잘못된 문자가 포함되어 있습니다",
        "跳板机（可选）" => "점프 호스트(선택)",
        "跳转到指定编号窗口" => "번호로 창 이동",
        "输入 {}@{} 的密码" => "{}@{} 비밀번호 입력",
        "输入命令时自动提示历史命令（灰色预览）" => {
            "명령 입력 시 기록 자동 제안(흐린 미리보기)"
        }
        "输入密码后按回车登录" => "비밀번호를 입력하고 Enter로 로그인",
        "输入新的会话名称" => "새 세션 이름 입력",
        "进入 tmux 命令提示符" => "tmux 명령 프롬프트 열기",
        "进入复制 / 滚动模式" => "복사 / 스크롤 모드 진입",
        "远端暂无 tmux 会话，可点击下方「新建会话」启动" => {
            "원격에 tmux 세션이 없습니다. 아래 '새 세션'으로 시작하세요"
        }
        "远端目录「{base}」不存在或不可访问：{err}" => {
            "원격 디렉터리 \"{base}\"이(가) 없거나 접근할 수 없습니다: {err}"
        }
        "远端目标目录" => "원격 대상 디렉터리",
        "连接" => "연결",
        "连接中" => "연결 중",
        "连接凭证" => "연결 인증 정보",
        "连接失败：{err}" => "연결 실패: {err}",
        "连接方式" => "연결 방식",
        "连接次数" => "연결 횟수",
        "连接超时（{connect_timeout} 秒）" => "연결 시간 초과({connect_timeout}초)",
        "退出复制模式" => "복사 모드 종료",
        "选择一台主机开始连接" => "호스트를 선택해 연결을 시작하세요",
        "选择并接受历史命令提示" => "기록 제안 선택 및 적용",
        "选择文件…" => "파일 선택…",
        "选择文件夹…" => "폴더 선택…",
        "选择私钥文件" => "개인 키 파일 선택",
        "选择要上传的文件" => "업로드할 파일 선택",
        "选择要上传的文件夹（含子目录）" => "업로드할 폴더 선택(하위 폴더 포함)",
        "配置与数据" => "설정 및 데이터",
        "重命名 tmux 会话" => "tmux 세션 이름 변경",
        "重命名会话" => "세션 이름 변경",
        "重命名失败：{err}" => "이름 변경 실패: {err}",
        "重命名当前会话" => "현재 세션 이름 변경",
        "重命名当前窗口" => "현재 창 이름 변경",
        "重新加载 tmux.conf" => "tmux.conf 다시 불러오기",
        "重新探测连接延迟（⌘R）" => "연결 지연 재측정(⌘R)",
        "附加参数" => "추가 인자",
        "额外 SSH 参数中的引号未闭合" => "추가 SSH 인자의 따옴표가 닫히지 않았습니다",
        "额外 SSH 参数包含不允许的 shell 字符" => {
            "추가 SSH 인자에 허용되지 않는 셸 문자가 있습니다"
        }
        "额外 SSH 参数（可选）" => "추가 SSH 인자(선택)",
        "首次连接该主机，请确认主机密钥指纹" => {
            "이 호스트에 처음 연결합니다. 호스트 키 지문을 확인하세요"
        }
        "默认密钥" => "기본 키",
        _ => "",
    }
}
