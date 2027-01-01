### 设置各页面上的内容（SPEC-0105）。外框见 settings.ftl。
### needs native review

settings-miss = 没有与“{ $query }”匹配的设置
settings-miss-actions = 在操作中搜索“{ $query }”
settings-miss-similar = 相近的词：

settings-tabs-top = 顶部
settings-tabs-none = 无
settings-tabs-scroll = 单行，可滚动
settings-tabs-squeeze = 单行，压缩
settings-tabs-wrap = 多行
settings-tabs-right = 右侧
settings-tabs-left = 左侧
settings-tabs-close-none = 无
settings-tabs-every = 每个标签页
settings-tabs-active = 活动标签页和悬停的标签页
settings-tabs-close-unchanged = 关闭未更改的
settings-tabs-close-unused = 关闭未使用的（先保存）
settings-tabs-recent = 最近打开的
settings-tabs-to-left = 左侧的标签页
settings-tabs-to-right = 右侧的标签页

## The page of the rights agents have in every project (SPEC-0388 behaviour 54)
settings-page-rights = 权限与访问
settings-page-appearance = 外观
settings-page-system-settings = 系统设置
settings-page-notifications = 通知
settings-page-advanced-settings = 高级设置
settings-page-keymap = 键盘映射
settings-page-general = 常规
settings-page-font = 字体
settings-page-editor-tabs = 编辑器标签页
settings-page-code-style = 代码样式
settings-page-natural-languages = 自然语言
settings-page-grammar-and-style = 语法和文风
settings-page-inspections = 检查
settings-page-plugins = 插件
settings-page-version-control = 版本控制
settings-page-build-tools = 构建工具
settings-page-dev-containers = 开发容器
settings-page-trusted-locations = 受信任的位置
settings-page-languages-frameworks = 语言和框架
settings-page-terminal = 终端
settings-page-ai-assistant = AI 助手
settings-group-appearance-behavior = 外观与行为
settings-group-editor = 编辑器
settings-group-build-execution-deployment = 构建、执行、部署
settings-group-tools = 工具

settings-scope-all = IDE · settings.toml，对所有项目相同
settings-scope-keymap = IDE · keymaps/FerrisIDEA.toml
settings-scope-plugins = IDE · plugins 文件夹
settings-scope-trusted = IDE · trusted-projects.toml
settings-scope-dev-containers = IDE · devcontainer-hardening.json（按项目）和 devcontainer-features.json，绝不存放在项目中
settings-scope-grammar = IDE · 范围保存在 settings.toml 中；规则保存在项目的检查配置文件中
settings-scope-inspections = 项目 · .idea/inspectionProfiles/Project_Default.xml，随项目文件一起共享
settings-scope-found = 读取自此项目和此计算机；此处不保存任何内容
settings-scope-code-style = IDE · settings.toml，对所有项目相同；项目的 .editorconfig 优先

settings-part-on-save = 保存时
settings-part-code-insight = 代码洞察
settings-part-code-folding = 代码折叠
settings-part-disabled-intentions = 已停用的意图
settings-part-indentation = 缩进
settings-part-installed = 已安装
settings-part-install-plugin-from-disk = 从磁盘安装插件…
settings-part-chat = 聊天
settings-part-open-ai-compatible-api = 兼容 OpenAI 的 API
settings-part-inline-completion = 行内补全
settings-part-agents = 智能体
settings-part-sessions-and-agents = 会话和智能体
settings-part-automation = 自动化
settings-part-attachments = 附件
settings-part-checked = 检查
settings-part-comments = 注释
settings-part-documentation = 文档
settings-part-string-literals = 字符串字面量

settings-page-of-project = 项目
settings-page-of-project-name = 此项目的设置
settings-page-modified = 已修改

settings-macos-takes = { $keys } 已被 macOS 占用（{ $what }）
settings-macos-the-previous-input-source = 上一个输入法
settings-macos-the-next-input-source = 下一个输入法
settings-macos-spotlight = 聚焦搜索
settings-macos-a-finder-search-window = 访达搜索窗口
settings-macos-switching-applications = 切换应用程序
settings-macos-screenshots = 截屏
settings-macos-mission-control = 调度中心
settings-macos-the-application-s-windows = 应用程序的窗口
settings-macos-moving-between-spaces = 在空间之间切换
settings-is-on = { $name } 现已开启
settings-is-off = { $name } 现已关闭
settings-severity-changed = 已更改 { $name } 的严重性
settings-rules-need-project = 规则属于项目：请先打开一个项目
settings-inspection-reset = { $name } 已重置为默认值
settings-inspection-not-saved = 无法写入检查配置文件：{ $why }
settings-not-a-number = “{ $text }”不是数字
settings-set-back =
    { $n ->
       *[other] 已将“{ $page }”的 { $n } 项设置恢复到打开设置时的状态
    }
settings-shell-now = 新终端将启动 { $shell }
settings-shell-system = 新终端将启动 $SHELL

settings-field-apply = 应用
settings-field-revert = 还原
settings-field-not-applied = 未应用
settings-models-none = { $note }；该端点未列出任何模型
settings-models = { $note }；模型：{ $models }
settings-models-more = { $note }；模型：{ $models }，另有 { $more } 个
settings-models-failed = { $note }；没有模型列表：{ $why }
settings-sign-in-where = 登录仅适用于“聊天使用”中的 Codex 和 Gemini CLI
settings-not-installed = 未安装 { $program }；{ $hint }
settings-completion-key-chat = 行内补全向 { $endpoint } 的 { $model } 提问（密钥：聊天所用的密钥）。
settings-completion-key-own = 行内补全向 { $endpoint } 的 { $model } 提问（密钥：已为该主机保存）。
settings-completion-key-checking = 行内补全向 { $endpoint } 的 { $model } 提问（密钥：正在检查钥匙串…）。
settings-completion-key-none = 行内补全向 { $endpoint } 的 { $model } 提问（无密钥：对本地服务器没有问题）。
settings-completion-as-chat = 行内补全使用聊天的模型和端点；如需使用其他的，请指定补全模型或端点。
settings-completion-chat-model = 聊天模型
settings-completion-chat-endpoint = 聊天端点
settings-request-chat = 聊天
settings-request-fim = 中间填充
settings-request-hint = “中间填充”会将光标前后的代码发送到 /completions
settings-ai-billing = API 的使用由提供商计费，与聊天订阅分开。
settings-tab-accepts = 按 Tab 接受

settings-dict-used = { $name } 用于检查拼写错误
settings-dict-built-in-used = { $name } 为内置词典，用于检查拼写错误
settings-dict-downloading = 正在从 LibreOffice 项目下载 { $name }（{ $size } KB）…
settings-dict-downloaded = { $name } 已下载、已校验，并用于检查拼写错误
settings-dict-failed = 未下载：{ $why }
settings-dict-nothing-to-remove = { $name } 为内置词典；没有可移除的内容
settings-dict-copy-removed = 已移除下载的 { $name }；内置词典保留
settings-dict-removed = { $name } 已移除
settings-dict-download-first = 请先按 Enter 下载 { $name }
settings-dict-all-used = 用于检查拼写错误：{ $names }
settings-dict-state-loading = 正在下载…
settings-dict-state-built-in-used = 内置，使用中
settings-dict-state-used = 使用中
settings-dict-state-downloaded = 已下载
settings-dict-state-built-in = 内置
settings-dict-head = 注释、Markdown 和文本中的语法：重复的单词以及 a/an。使用英语词表检查拼写错误；内置英语（美国）和英语（英国）：
settings-dict-help = Enter 仅使用所选词典，非内置词典会先下载；空格将其加入或移出使用中的词典；Delete 移除已下载的词典。内置词典来自 SCOWL；其他为 LibreOffice 项目的 Hunspell 词典，按大小和 SHA-256 校验，保存在 { $folder }。
settings-folder = 设置文件夹
settings-grammar-head = 检查语法和拼写的位置：提交消息，然后按文件类型检查其注释、文档和字符串字面量；下方的写作规则来自项目的检查配置文件。
settings-grammar-help = 空格或 Enter 切换所选开关；左右方向键选择文件类型的列；已打开的编辑器立即生效

settings-level-error = 错误
settings-level-warning = 警告
settings-level-weak = 弱警告
settings-level-weak-short = 弱警告
settings-level-fix-only = 不高亮，仅提供修复
settings-level-fix-only-short = 仅修复
settings-level = 严重性：
settings-on = 开
settings-off = 关
settings-reset-one = 重置
settings-inspections-profile = 配置文件：Project Default · 存储在项目中 (.idea/inspectionProfiles)
settings-inspections-help = 空格：开启或关闭 · Enter：更改严重性 · Delete：重置 · Page Up/Down：滚动说明 · 输入文字可筛选

settings-found-no-project = 没有项目
settings-found-no-jdk = 未找到（JAVA_HOME、/Library/Java、SDKMAN、PATH）
settings-found-no-javac = { $jdk }（无 javac）
settings-found-chosen = 已选择：{ $why }
settings-found-tools = 构建工具
settings-found-wrapper = { $tool }：项目的 ./{ $wrapper }
settings-found-path = { $tool }：来自 PATH
settings-found-missing = { $tool }：未安装
settings-found-used = { $line }（此项目使用）
settings-found-built-in = { $language }：内置 (Ferris IDEA)
settings-found-no-server = { $language }：缺失 — { $hint }
settings-found-unknown-server = 没有已知的服务器

settings-tabs-help = Enter 或空格切换，左右方向键更改值；每个组立即生效
settings-arrows-always = 始终
settings-arrows-hover = 悬停时
settings-editor-help = Enter 或空格切换所选选项；对于已停用的意图，则将其重新启用
settings-font-preview = 预览
settings-font-help = 左右方向键或 −/+ 更改所选值，在字段中按 Enter 应用；编辑器立即生效
settings-update-merge = 合并
settings-update-rebase = 变基
settings-update-hint = 按 Enter 切换
settings-shell-help = 留空：{ $shell }。按 Enter 或离开字段即保存，Esc 恢复；新终端将使用它。

settings-area-page = 页面
settings-area-pages = 页面列表
settings-area-focus = 焦点
settings-change = { $label }现为 { $new }（原为 { $old }）
settings-change-more = { $change }，另有 { $n } 项
settings-reset-ask =
    { $n ->
       *[other] 将“{ $page }”的 { $n } 项设置重置为默认值？
    }
settings-reset-done =
    { $n ->
       *[other] 已将“{ $page }”的 { $n } 项设置重置为默认值
    }
settings-saved-in = { $change }，已保存到 { $file }
settings-not-saved = 设置未保存：{ $why }
settings-undone = 已撤销：{ $change }

settings-named-dark-theme = 系统为深色时的主题
settings-named-light-theme = 系统为浅色时的主题
settings-named-focus-line = 状态栏中的焦点区域
settings-named-success-notes = 状态栏中的成功消息
settings-named-zoom = 界面缩放
settings-named-dictionary = 拼写词典
settings-named-plan-mode = 使用套餐时 Claude Code 运行方式
settings-named-plan-sessions = 套餐下同时进行的 Claude 会话数
settings-named-claude-program = Claude Code 程序
settings-named-an-api = 某个 API
settings-named-empty = 空
settings-named-indent-tabs = 制表符，宽 { $n }
settings-named-indent-spaces =
    { $n ->
       *[other] { $n } 个空格
    }
settings-named-grammar = { $kind } 的语法，{ $what }
settings-named-intention = 意图“{ $name }”

settings-agents-off = AI 功能已关闭。
settings-agents-no-folder = 找不到设置文件夹，因此未配置任何智能体
settings-budget-spent = 已花费 { $spent }，上限 { $cap }
settings-budget-no-cap = 已花费 { $spent }，无上限
settings-budget-unpriced =
    { $n ->
       *[other] { $spent }，另有 { $n } 轮未报告价格
    }
settings-budget-holds = { $spent }；在读取一次不含预算的配置之前，预算视为已用完
settings-budget-all = 所有智能体
settings-budget-each = 每个主导智能体
settings-budget-each-unused = 每个 { $cap }；尚无主导智能体启动过智能体
settings-budget-refusal = 上次拒绝
settings-budget-refused = { $when }，{ $agent } 的 { $what }：{ $why }
settings-limit-rate = 速率限制
settings-limit-rate-each = 每个 MCP 客户端每分钟 { $n } 次更改
settings-limit-calls = { $n } 次工具调用
settings-limit-files = { $n } 个文件
settings-limit-seconds = 运行时间 { $n } 秒
settings-limit-session = 每个会话
settings-limit-share = 在 `{ $caller }` 的 { $share } 份额中已花费 { $spent }
settings-limit-used = { $calls } 次工具调用，{ $files } 个文件，{ $seconds } 秒

settings-uses-claude-plan = Claude — 您的订阅
settings-uses-codex = ChatGPT — 您的订阅（Codex）
settings-uses-gemini = Gemini — 您的 Google 帐户
settings-uses-nothing = 未设置
settings-uses-api-open = 兼容 OpenAI 的 API…
settings-uses-same = 与聊天相同
settings-uses-other = 其他端点…
settings-uses-program = 行内补全使用聊天的程序
settings-uses-chat-api = 使用聊天的 API：与聊天相同
settings-uses-switch-first = 请先将 Claude 切换为您的套餐
settings-uses-switch-where = 请先将 Claude 切换为您的套餐：下方的 Claude › 连接方式。
settings-uses-switch-link = Claude › 连接方式
settings-service-local = 本地 (Ollama)
settings-service-other = 其他 URL
settings-service-filled = { $name }：端点 { $url }；请输入模型和 API 密钥，然后点击“应用”或按 Enter
settings-service-enter = 其他 URL：请输入端点，然后点击“应用”或按 Enter
settings-login-checking = 正在检查登录状态…
settings-login-in = 已登录。
settings-login-out = 未登录。
settings-login-unknown = 首次提问时会显示登录状态。
settings-login-missing = 未安装 { $program }：{ $hint }
settings-uses-fields-unused = 聊天不使用端点、模型和 API 密钥。

settings-claude-checking = 正在检查 Claude Code…
settings-claude-unchecked-line = 尚未检查。
settings-claude-unchecked = 尚未检查
settings-claude-agent-name = Claude Agent
settings-claude-install = Anthropic 提供的 Claude Code 安装方式（{ $page }）。“在终端中打开”会将命令输入到新的终端标签页；请阅读后按回车键运行。

settings-quit-help-key = 即使没有未保存的内容，⌘Q 和菜单也会先询问；不会询问智能体和脚本
settings-quit-help = 即使没有未保存的内容，菜单也会先询问；不会询问智能体和脚本
settings-reopen-help = 关闭：未指定文件夹启动时，Ferris IDEA 会要求选择一个
settings-save-help = 与“全部保存”相同，保存窗口中已修改的文件；默认关闭
settings-value-not-saved = 未保存：{ $why }
settings-system-note = 项目始终在单独的窗口中打开；已打开项目的窗口会移到最前。
settings-option-help = Enter 或空格切换所选选项
settings-notes-help = 无论此处如何设置，失败信息始终保留。状态栏会显示每条提示。
settings-advanced-search = 搜索高级设置
settings-advanced-modified-only = 仅显示已修改的设置
settings-advanced-none = 没有匹配的高级设置。
settings-advanced-key = { $key } · 默认 { $value }
settings-advanced-key-modified = { $key } · 默认 { $value } · 已修改
settings-advanced-empty = （空）
settings-advanced-help = Enter 或空格切换，左右方向键更改数字，在文本上按 Enter 会将其放入字段（在其中按 Enter 保存）。Delete 重置所选设置。

settings-outside-more = { $keys } 等，另有 { $n } 项
settings-outside-taken = 已从 settings.toml 采用：{ $keys }
