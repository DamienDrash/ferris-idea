### 会降低保护或让他人进入的设置的名称 (SPEC-0105)。
### needs native review

settings-vcs-allow-force-push = 允许强制推送（with lease）
settings-git-ssh-allow-classic-kex-for-azure-dev-ops = 允许对 Azure DevOps 使用经典 SSH 密钥交换
settings-ssh-allow-own-proxy-command = 允许使用 SSH 配置中的 ProxyCommand
settings-containers-debugger = 调试器：为此项目添加 SYS_PTRACE
settings-containers-sudo = sudo：对此项目不使用 no-new-privileges
settings-containers-registries = Feature 注册表
settings-ai-endpoint = 端点
settings-ai-completion-endpoint = 补全端点
settings-ai-sessions-keyboard-approval = 用键盘批准
settings-mcp-http = 通过 HTTP 向本地智能体提供 MCP
settings-ui-driver-external = 允许智能体和脚本操作窗口
settings-database-report-url =
    数据库问题报告的地址
    .hint = 留空则使用 Ferris IDEA 的 issue 模板，off 表示仅复制报告，否则填写含 {"{"}title{"}"} 和 {"{"}body{"}"} 的 https 地址。
settings-force-push-help = 以逗号分隔，* 匹配任意文本。绝不会对受保护的分支进行强制推送，无论是从推送对话框还是通过 MCP。按 Enter 或离开字段即保存，Esc 恢复。
settings-classic-kex-help = 通过 SSH 使用 Git 需要后量子密钥交换。Azure DevOps 尚未提供；开启后，Git 连接 ssh.dev.azure.com 和 vs-ssh.visualstudio.com 时也会接受其最强的经典密钥交换并发出警告。使用令牌的 HTTPS 可避免此问题。
settings-proxy-on = 警告：ProxyCommand 会运行一个 Ferris IDEA 无法约束其使用后量子密钥交换的程序；其各跳可能使用经典密钥交换。每次使用都会记录在 ssh-proxy-command.log 中。ProxyJump 不需要例外。
settings-proxy-off = 关闭：SSH 配置中运行自有 ProxyCommand 的主机将被拒绝。ProxyJump 可以使用，且每个跳板主机都采用后量子密钥交换 (ADR-0025)。
settings-ai-help = 聊天、解释代码、行内补全和智能体。关闭时，不会向 AI 服务发送任何内容，也不会启动任何智能体。
settings-mcp-help = 仅限 127.0.0.1，每次启动使用新令牌；地址和令牌位于设置文件夹的 mcp-http/ 中
settings-window-help = 需要项目中的“操作窗口”权限；操作期间会有标记；按 Esc 或“停止”即结束并关闭此项。
settings-terminal-help = 仅在您附加或共享标签页时才会读取终端。

settings-goes-claude-key = Claude 使用 API 密钥；问题将发送到 { $endpoint }
settings-goes-claude-nowhere = Claude 使用 API 密钥；没有 Anthropic API，AI 聊天不会发送任何内容
settings-goes-to = 问题将发送到 { $endpoint }
settings-goes-nowhere = 没有端点：无法发送任何内容

settings-key-ask = 从钥匙串中移除 { $account } 的 API 密钥？
settings-key-ask-remove = 移除
settings-key-ask-cancel = 取消

settings-trust-unread = 无法读取信任文件：{ $why }
settings-trust-by-switch = 此项目受信任：此进程中安全模式已关闭
settings-trust-by-environment = 此项目受信任：{ $variable }
settings-trust-by-session = 此项目受信任：在本次会话中受信任：{ $path }
settings-trust-by-project = 此项目受信任：受信任的项目 { $path }
settings-trust-by-folder = 此项目受信任：受信任的文件夹 { $path }
settings-trust-none = 此项目处于安全模式：在您信任它之前，不会运行其中的任何内容
settings-trust-environment = { $variable } 在本次会话中信任项目
settings-trust-removed = { $path } 已移除：其中的项目将以安全模式打开
settings-trust-head = 这些位置中的项目可以运行其代码：构建脚本、构建工具同步、运行配置、测试和任务。
settings-trust-help = Delete 移除所选位置；其中的项目将以安全模式打开
settings-trust-empty = 没有受信任的位置。
settings-trust-kind-project = 项目
settings-trust-kind-folder = 文件夹及其中的项目

settings-plugin-no-folder = 没有用于插件的设置文件夹
settings-plugin-failed = 未安装：{ $why }
settings-plugin-none-installed = 未安装任何内容
settings-plugin-prompt = 安装插件
settings-plugin-install = 安装 { $plugin }
settings-plugin-update = 更新 { $plugin } { $from } → { $to }
settings-plugin-reinstall = 重新安装 { $plugin }
settings-plugin-downgrade = 降级 { $plugin } { $from } → { $to }
settings-plugin-replace = 用 { $plugin } 替换 { $old }
settings-plugin-installed = 已安装 { $plugin }
settings-plugin-updated = 已更新 { $plugin } { $from } → { $to }
settings-plugin-reinstalled = 已重新安装 { $plugin }
settings-plugin-downgraded = 已降级 { $plugin } { $from } → { $to }
settings-plugin-replaced = 已用 { $plugin } 替换 { $old }
settings-plugin-contributes = 提供：{ $what }
settings-plugin-contributes-nothing = 提供：无
settings-plugin-asks-nothing = 不请求任何权限
settings-plugin-asks = 权限（按空格或单击以在安装时授予）：
settings-plugin-grant = { $right }（授予）
settings-plugin-granted = { $right }（已授予）
settings-plugin-not-granted = { $right }（未授予）
settings-plugin-disabled = 已禁用
settings-plugin-cancel = 取消
settings-plugin-confirm = 安装
settings-plugin-no-permissions = { $file } 不请求任何权限
settings-plugin-rights-granted = 已授予 { $file }：{ $what }
settings-plugin-rights-withdrawn = 已撤回 { $file } 的权限：{ $what }
settings-plugin-no-network = { $file } 没有网络授权
settings-plugin-network-revoked =
    { $n ->
       *[other] { $file }：已撤销 { $n } 项网络授权
    }
settings-plugin-network-you = 网络：{ $host }（您，{ $date }）
settings-plugin-network-agents = 网络：{ $host }（智能体，{ $date }）
settings-plugin-tls = TLS 升级：{ $protocols }（由 Ferris IDEA 发送请求）
settings-plugin-removed = { $file } 已移除
settings-plugin-by-program = 程序发送的按键不会安装插件
settings-plugin-list-help = Enter 启用或停用 · 空格授予或撤回其权限 · ⇧Delete 撤销网络授权 · 按两次 Delete 移除 · ⌘O 安装
settings-plugin-list-empty = 未安装任何插件。
settings-plugin-list-no-folder = 没有设置文件夹
settings-plugin-reads = 读取项目
settings-plugin-suggests = 建议要运行的命令
settings-plugin-connects = 连接到您所选连接的主机和端口
settings-plugin-actions =
    { $n ->
       *[other] { $n } 个操作
    }
settings-plugin-completion = 补全
settings-plugin-inspections = 检查
settings-plugin-status-bar = 状态栏
settings-plugin-tool-window = 工具窗口
settings-plugin-run-configurations = 运行配置
settings-plugin-database-connector = 数据库连接器
settings-plugin-file-types = 文件类型：{ $types }
settings-token-sheet = 连接 Claude Agent
settings-containers-no-project = 请打开一个项目以设置其开关
settings-containers-no-folder = 项目之外没有设置文件夹：无法保存任何内容
settings-containers-kept = 保存在 { $folder }
settings-containers-full = 此项目采用完整加固
settings-containers-loosened = 已为此项目放宽：{ $what }
settings-containers-removed = { $entry } 已移除：其 feature 将再次被拒绝
settings-containers-not-added = 未添加：{ $why }
settings-containers-already = { $entry } 已在列表中
settings-containers-added = { $entry } 已添加：可以安装其中已固定摘要的 feature
settings-containers-head = 您自己的开发容器设置，保存在您的设置文件夹中，绝不保存在项目中。智能体可通过 devcontainer_plan 读取，但无法更改。
settings-containers-debugger-on = 开启：此项目容器中的进程可以相互跟踪；每次启动和每个计划都会说明。
settings-containers-debugger-off = 关闭：附加到运行中进程的调试器在容器中无法使用。
settings-containers-sudo-on = 开启：此项目容器中的程序可以通过 sudo 提升权限；每次启动和每个计划都会说明。
settings-containers-sudo-off = 关闭：容器中的任何程序都无法获得更多权限；需要 root 的生命周期命令以 root 身份运行。
settings-containers-registries-help = 只有当 feature 的注册表路径列于此处且其摘要已固定时，才会安装。Delete 移除所选条目。
settings-containers-registries-none = 没有注册表：所有 feature 都会被拒绝。
settings-containers-registry-name = 要允许的注册表
settings-containers-add = 添加

settings-claude-now-plan = Claude：我的 Claude 套餐 — Claude Code 使用您自己的登录运行
settings-claude-now-key = Claude：API 密钥 — 绝不会为回答而启动 Claude Code
settings-claude-no-token = Claude Agent 没有此项目的登录令牌。
settings-claude-token-stays = 登录令牌未移除：{ $why }
settings-claude-plan-note = 运行安装在此计算机上的 Claude Code，并使用您自己的 Claude 账号登录。使用量计入您套餐的限额，该限额由 Anthropic 设定并可能更改。Ferris IDEA 绝不会看到您的登录信息。
settings-claude-use-plan = 使用我的 Claude 套餐
settings-claude-keep-key = 保留 API 密钥
settings-never-the-plan = 行内补全绝不会使用您的 Claude 套餐。请选择一个 API 以启用它。
settings-approve-pointer = 仅指针
settings-approve-space-twice = 按两次空格
settings-approve-system-check = 系统验证
settings-approve-help = 仅指针：“Allow once”和“登录”需要点击。按两次空格：对获得焦点的“Allow once”按空格，一秒后进入待命状态，2 秒内再按一次空格即允许；Enter 永远不会允许。系统验证：空格打开系统自带的验证（Touch ID、Windows Hello、polkit）。
settings-approve-no-system = 不提供系统验证：{ $why }

settings-stop = 紧急停止
settings-stop-holds-since = 自 { $when } 起生效；通过“工具 › 恢复智能体”解除
settings-stop-holds = 生效中
settings-stop-not-set = 未设置

settings-outside-held = 未采用，因为会降低安全性：{ $keys }。如需使用，请在设置中设定或重新启动
settings-outside-unread = 无法读取 settings.toml：{ $why }。在修复之前，不会保存任何设置更改
settings-branches-none = 现在没有受保护的分支
settings-branches-now = 受保护的分支：{ $names }
settings-part-claude = Claude
settings-part-my-claude-plan = 我的 Claude 套餐
settings-part-anthropic-api-key = Anthropic API 密钥
settings-claude-api-key = API 密钥
settings-revert = 还原更改
settings-undo = 撤销
settings-undo-name = 撤销：{ $change }
settings-reset-keep = 保留
settings-reset-now = 重置
# Closing while AI fields are not applied (SPEC-0138 v11 behaviour 13h).
settings-close-ask = 尚未应用：{ $fields }。仍要关闭吗？
settings-close-stay = 继续编辑
settings-close-discard = 放弃
settings-close-apply = 应用并关闭
settings-uses-claude-key = Claude — Anthropic API 密钥
settings-key-stored-name = API 密钥已保存在钥匙串中
settings-key-stored-for = 在钥匙串中，用于 { $account }
settings-key-replace = 替换
settings-key-remove = 移除…
settings-key-removing = 正在移除密钥…（如果系统请求访问钥匙串，请允许）
settings-key-removed = 密钥已移除
settings-key-not-removed = 密钥未移除：{ $why }
settings-key-storing = 正在保存密钥…（如果系统请求访问钥匙串，请允许）
settings-key-storing-too = { $note }；正在将 API 密钥保存到钥匙串…（如果系统请求访问钥匙串，请允许）
settings-key-stored = 密钥已保存在钥匙串中
settings-key-not-stored = 密钥未保存：{ $why }
settings-key-stored-too = { $note }；API 密钥已保存在钥匙串中
settings-key-not-stored-too = { $note }；API 密钥未保存：{ $why }
settings-agents-closing = 关闭有智能体正在工作的窗口时
settings-agents-closing-ask = 询问
settings-agents-closing-keep = 继续运行
settings-agents-closing-stop = 停止
