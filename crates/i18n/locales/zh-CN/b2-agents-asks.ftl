### 智能体行动前的询问，以及 Claude Agent 的登录令牌。
### protected: bundled texts only
### needs native review

b2-agents-asks-plan-chat = 可像聊天一样使用您的 Claude 套餐
b2-agents-asks-plan-key = 需要您自己的 Anthropic API 密钥——使用套餐请选择 Claude Code（终端）

b2-agents-asks-config = Claude Code 将在 Ferris IDEA 中运行此配置
b2-agents-asks-config-label = Claude Code 将在 Ferris IDEA 中运行此配置：
b2-agents-asks-yours = 您的
b2-agents-asks-project = 本项目的
b2-agents-asks-without = 不使用并运行
b2-agents-asks-mine = 使用我的
b2-agents-asks-both = 使用我的和项目的
b2-agents-asks-cancel = 取消
b2-agents-asks-without-edits = 要让 Claude 更改文件，请选择“不使用并运行”：每次更改前它都会询问您。使用配置时它无法更改文件，因为其中的规则可能允许不经询问就更改。
b2-agents-asks-no-edits-config = 本会话中 Claude 无法更改文件，因为您自己的 Claude 配置可能允许不经询问就更改。请新建会话并选择“不使用并运行”。
b2-agents-asks-no-edits-managed = 本会话中 Claude 无法更改文件，因为您所在组织的 Claude 设置可能允许不经询问就更改。请改用 + 菜单在终端中启动 Claude。
b2-agents-asks-tools-only = Claude Agent 仅使用 Ferris IDEA 的工具运行：项目未受信任
b2-agents-asks-ide-tools = Ferris IDEA 工具：开启（按您的智能体权限）

b2-agents-asks-no-right = Claude 在此无法不经询问就编辑，因为智能体无权更改本项目中的文件。在本会话中它完全无法更改文件。
b2-agents-asks-right-kept = Claude 在此处无法不经询问就进行编辑，因为智能体无权在此项目中更改文件。每次更改前它仍会询问您。
b2-agents-asks-right-later = 本会话中 Claude 无法不经询问就编辑，因为会话启动时智能体无权更改文件。要使用该模式，请新建会话。
b2-agents-asks-unasked-edits = { $agent } 将在 { $folder } 中不经询问就更改文件，直到您切换回来或本会话结束。运行命令前它可能仍会询问。
b2-agents-asks-unasked-all = { $agent } 将在 { $folder } 中不经询问就更改文件并运行命令，直到您切换回来或本会话结束。
b2-agents-asks-shown-unasked = ⚠ { $shown } — 不询问
b2-agents-asks-open-unasked = { $shown } — 不询问
b2-agents-asks-no-questions = ⚠ 不询问
b2-agents-asks-switch = 切换到“不询问”
b2-agents-asks-switch-spoken = 切换到“不询问”——只有您能切换；请点击
b2-agents-asks-switch-cancel = 取消

b2-agents-asks-no-vault = 此窗口中没有可用的保险库。
b2-agents-asks-refused-token = 保险库拒绝将此令牌用于 Claude Agent。请粘贴新令牌。
b2-agents-asks-paste-first = 请先粘贴令牌。
b2-agents-asks-store-failed = 保险库无法保存令牌：{ $why }。
b2-agents-asks-no-settings = 未知设置文件夹
b2-agents-asks-unassigned = 登录令牌未分配：{ $why }。
b2-agents-asks-ready = 已就绪，使用本项目的登录令牌。
b2-agents-asks-none = Claude Agent 没有用于本项目的登录令牌。
b2-agents-asks-reading = 正在读取保险库…
b2-agents-asks-vault-empty = 保险库中还没有本项目的令牌。
b2-agents-asks-assigned = { $name }（已分配）
b2-agents-asks-use = 使用
b2-agents-asks-no-token = 不使用令牌
b2-agents-asks-existing = 使用保险库中已有的令牌
b2-agents-asks-close-tab-hint = 请关闭终端标签页：其中仍显示令牌。
b2-agents-asks-close-tab = 关闭标签页
b2-agents-asks-done = 完成
b2-agents-asks-create-step = 1  创建令牌
b2-agents-asks-terminal = 在终端中打开
b2-agents-asks-create-how = 您在浏览器中确认后，Claude Code 会创建令牌并仅显示一次。请复制。
b2-agents-asks-paste-step = 2  粘贴令牌
b2-agents-asks-token = 登录令牌
b2-agents-asks-paste-here = 在此粘贴令牌
b2-agents-asks-stored = 仅为本项目保存在 Ferris IDEA 的保险库中。只有 Claude Agent 会获得它，且仅在您启动时。它不会再次显示。
b2-agents-asks-token-cancel = 取消
b2-agents-asks-saving = 正在保存…
b2-agents-asks-save = 保存并连接
b2-agents-asks-paste-tip = 请先粘贴令牌

b2-agents-start-terminal = 在终端中启动
b2-agents-start-terminal-spoken = 在终端中启动 Claude Code
b2-agents-add-spoken = 添加 { $name }
b2-agents-add = 添加
b2-agents-running-approval = 智能体“{ $id }”（需要批准）
b2-agents-running-other = 智能体“{ $id }”（{ $state }）
b2-agents-running-working = 智能体“{ $id }”（工作中）
