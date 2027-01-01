### Buttons of a row in Settings that give or take rights (SPEC-0126 behaviours 3 and 4, SPEC-0278 behaviour 8).
### needs native review

rights-use = 使用
rights-leave = 停止使用
rights-enable = 启用
rights-disable = 停用
rights-grant = 授予权限
rights-withdraw = 收回权限
rights-revoke-network = 撤销网络访问
rights-remove = 移除
rights-keep = 保留

# The question of a plugin's row, on the note line.
rights-remove-plugin = 移除 { $plugin } 及其权限？再按一次 Delete 或“移除”；按 Esc 则保留

# "Approve with the keyboard" asks in its row (SPEC-0388 behaviours 48 and 51).
rights-approval-exposes = 风险：按两次键即可批准智能体的请求；长按或误按也可能授权
rights-keep-off = 保持关闭
rights-turn-on = 开启：{ $choice }

# Buttons of the AI Assistant page (SPEC-0138 v12 behaviour 1a). $file is a path, $reason an error of the system.
rights-ai-sign-in = 登录…
rights-ai-sign-in-plan = 用您的套餐登录…
rights-ai-sign-out = 退出登录
rights-ai-connect = 连接…
rights-ai-install = 安装 Claude Code…
rights-ai-update = 在终端中更新
rights-ai-check = 重新检查
rights-ai-replace-token = 更换令牌…
rights-ai-remove-token = 移除令牌
rights-ai-details = 详细信息
rights-ai-open-terminal = 在终端中打开
rights-ai-find-agents = 查找这台电脑上的智能体…
rights-ai-edit-config = 编辑智能体配置
rights-ai-create-config = 创建文件
rights-ai-config-missing = { $file } 尚不存在。它规定哪些智能体可以启动以及拥有哪些权限。“创建文件”写入的文件不会启动任何智能体；按 Esc 则不创建。
rights-ai-config-failed = 未能创建 { $file }：{ $reason }
rights-ai-person-only = 只有您本人可以按此按钮，程序不可以

# An option that lowers security asks in its row (SPEC-0388 behaviour 48). $setting is its label, $exposes one of these sentences.
rights-exposes-ai = 风险：问题和附加的代码会发送到所选服务
rights-exposes-mcp-http = 风险：此计算机上任何能读取令牌的程序都可以调用本 IDE
rights-exposes-window = 风险：拥有该权限的智能体和脚本可以在窗口中执行您能执行的一切操作
rights-exposes-force-push = 风险：远程分支上的提交可能被您的提交替换
rights-exposes-classic-kex = 风险：到 Azure DevOps 的 SSH 连接无法抵御未来的量子计算机
rights-exposes-proxy-command = 风险：连接会运行一个 Ferris IDEA 无法约束的程序；每次使用都会记录
rights-exposes-ptrace = 风险：此项目容器中的进程可以相互跟踪
rights-exposes-sudo = 风险：此项目容器中的程序可以提升自己的权限
rights-turn-on-now = 开启
rights-is-on = { $setting } 已开启。{ $exposes }

# The badge of a row that lowers security, why two of them are on by default, and the question before an address is taken (SPEC-0388 behaviours 47, 48 and 52). $exposes is one of the sentences, $address the address typed.
rights-lowers-security = 降低安全性
rights-why-force-push = 默认开启。原因：否则您自己变基后的分支无法推送；如果其他人在此期间推送过，则会被拒绝；受保护的分支绝不会被强制推送
rights-why-classic-kex = 默认开启。原因：该服务不提供更新的密钥交换方式，否则通过 SSH 克隆、获取和推送都会失败；仅用于 Azure DevOps 主机
rights-exposes-endpoint = 风险：问题和附加的代码会发送到此地址
rights-exposes-endpoint-key = 风险：问题、附加的代码和您输入的 API 密钥会发送到此地址
rights-exposes-completion-endpoint = 风险：每次输入停顿时，光标附近的代码会发送到此地址
rights-exposes-report-address = 风险：您发送的问题报告会发送到此地址
rights-exposes-at = { $exposes }：{ $address }
rights-not-this-address = 不使用
rights-use-this-address = 使用此地址

# The page Permissions & Access (SPEC-0388 behaviours 54 to 63): the plain name of each right and what it allows. The names are quoted in two of the sentences: “Use Git remotes” and “Change the repository”
rights-name-write = 更改文件
rights-name-vcs-write = 更改仓库
rights-name-vcs-history = 改写 Git 历史
rights-name-trust = 信任项目
rights-name-secret-read = 读取机密文件
rights-name-run = 启动程序
rights-name-debug = 调试
rights-name-terminal-read = 读取终端
rights-name-http = 发送 HTTP 请求
rights-name-remote = 使用 Git 远程仓库
rights-name-ssh = 访问 SSH 主机
rights-name-ports = 转发端口
rights-name-ui = 操作窗口
rights-name-settings = 更改您的设置
rights-name-quit = 退出
rights-name-agents = 驱动其他智能体
rights-name-recent-projects = 读取最近的项目
rights-name-vault = 存储凭据
rights-name-ticket-write = 更改工单
rights-name-portfolio = 读取项目组合
rights-name-audit-read = 读取审计日志
rights-means-write = 创建、更改、移动和删除项目中的文件。
rights-means-vcs-write = 提交、创建和切换分支、合并、贮藏、拉取和推送。“使用 Git 远程仓库”也允许推送。
rights-means-vcs-history = 变基、重置、更改或丢弃提交、删除分支、撤销已推送或较早的工作。
rights-means-trust = 将项目标记为受信任，使其自身的代码可以运行。
rights-means-secret-read = 读取通常包含机密的文件（.env、密钥、凭据）以及 HTTP 客户端的私有值。
rights-means-run = 在此计算机上启动运行配置和命令。
rights-means-debug = 启动调试会话。
rights-means-terminal-read = 读取终端标签页的输出，其中的机密会被遮盖。
rights-means-http = 通过 HTTP 客户端发送请求。
rights-means-remote = 获取、拉取和推送。“更改仓库”也允许推送。
rights-means-ssh = 浏览、读取和写入您的 SSH 主机上的文件。
rights-means-ports = 使远程项目主机的端口仅可在此计算机上访问。
rights-means-ui = 读取界面，并在其中点击、输入和按键。
rights-means-settings = 更改设置、按键映射、主题和插件授权；它们适用于所有项目。
rights-means-quit = 退出 Ferris IDEA 或关闭项目窗口。
rights-means-agents = 启动您配置的智能体，向其发送提示并停止它们，读取其输出，答复其权限请求。
rights-means-recent-projects = 查看您最近打开的其他项目的文件夹。
rights-means-vault = 存储、生成、列出和移除保管库条目，绝不读取其值；每次使用都由您批准。
rights-means-ticket-write = 创建工单、发表评论并推进其状态；关闭工单仍需您确认。
rights-means-portfolio = 读取您项目组合中每个项目的主要数据。
rights-means-audit-read = 读取服务器的审计日志，其中包含人员及其来源地址。

# The page Permissions & Access: headings, counts, the words of a cell for screen readers, taking rights back. $project is a folder name, $right one of the names, $file the file that was written
rights-group-files = 文件和代码
rights-group-run = 运行
rights-group-network = 网络
rights-group-ide = IDE 本身
rights-group-other = 其他数据
rights-page-scope = IDE · { $file }，每个项目一个条目；两个开关保存在 settings.toml 中；项目中的任何内容都不能授予权限
rights-page-intro = 智能体在各个项目中可以做什么。点击勾选标记或在其上按空格键即可收回该权限。权限在智能体请求时授予，不在此处授予。
rights-page-count = 已授予 { $count }/{ $total }
rights-page-shown = 第 { $first } 至 { $last } 个项目，共 { $total } 个
rights-page-earlier = 前面的项目
rights-page-later = 后面的项目
rights-cell-granted = { $right }，{ $project }，已授予
rights-cell-not-granted = { $right }，{ $project }，未授予
rights-page-nothing = { $project } 中未授予“{ $right }”。权限在智能体请求时授予
rights-page-withdrawn = 已收回智能体在 { $project } 中的“{ $right }”权限，已保存到 { $file }
rights-page-returned = 已将“{ $right }”权限还给 { $project } 中的智能体
rights-page-withdraw-all = 全部收回…
rights-page-withdraw-all-in = 全部收回…：{ $project }
rights-page-withdraw = 收回
rights-page-own-program = 此处只有您本人可以更改权限，程序不可以
rights-page-unreadable = 无法读取权限：{ $reason }
rights-page-all-ask = 收回智能体在 { $project } 中的 { $count } 项权限？
rights-page-all-withdrawn = 已收回智能体在 { $project } 中的 { $count } 项权限，已保存到 { $file }
rights-page-all-returned = 已将 { $count } 项权限还给 { $project } 中的智能体

# Under the table of Permissions & Access (SPEC-0388 behaviours 61 and 62): where agents may push, and their rights on database connections. $connection is the name of a connection, $rights a list of the four names
rights-page-push = { $count ->
    [0] 智能体在 { $total } 个项目中均不能推送
   *[other] 智能体可以在 { $total } 个项目中的 { $count } 个中推送
}
rights-page-kept-in = 保存在 { $file }
rights-page-db = 数据库连接
rights-page-db-none = 没有智能体拥有数据库连接的权限。
rights-db-read-schema = 读取结构
rights-db-read-data = 读取数据
rights-db-modify-data = 更改数据
rights-db-modify-schema = 更改结构
rights-page-db-row = { $project } 中的 { $connection }：{ $rights }
rights-page-db-remove = 移除
rights-page-db-remove-in = 移除 { $project } 中 { $connection } 的权限
rights-page-db-withdrawn = 已收回智能体在 { $project } 中对 { $connection } 的权限，已保存到 { $file }
rights-page-db-returned = 已将 { $connection } 的权限还给 { $project } 中的智能体

# Under them the paired devices, such as a phone (SPEC-0388 behaviour 62a), and what each may do. $device is the name the device gave itself, $rights a list of the nine names, $folders a list of folder names
rights-device-view = 读取项目
rights-device-edit = 更改文件
rights-device-run = 启动程序和终端
rights-device-debug = 调试
rights-device-vcs-write = 更改仓库
rights-device-push = 推送和拉取
rights-device-ports = 转发端口
rights-device-agents = 使用智能体工具
rights-device-ui = 操作窗口
rights-page-devices = 已配对设备
rights-page-devices-none = 没有已配对的设备。
rights-page-device = { $device }：{ $rights }
rights-page-device-folders = 只能打开：{ $folders }
rights-page-device-nowhere = 不能打开任何项目
rights-page-devices-help = 设备的权限适用于该设备，而不是某个项目。您可以在设备列表中收回权限或移除设备。
rights-page-devices-open = 设备…
rights-page-devices-unreadable = 无法读取已配对设备的列表：{ $reason }

# The filter of Settings for what lowers security, the state of each row, its help and a search without a hit (SPEC-0388 behaviours 37 and 38). $count is the number of rows, $project a folder name, $query the text typed.
rights-filter-lowers = 降低安全性（{ $count }）
rights-state-on = 已开启
rights-state-off = 已关闭
rights-state-empty = 空
rights-state-granted = 已在 { $project } 中授予
rights-filter-lowers-help = 所有会降低安全性的设置（无论开启或关闭）以及智能体拥有的权限。选择一行即可转到对应设置
rights-filter-lowers-none = 没有降低安全性的项目与“{ $query }”匹配
