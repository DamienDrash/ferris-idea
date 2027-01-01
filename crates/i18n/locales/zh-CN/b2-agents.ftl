### AI Chat 窗口中的智能体。
### needs native review

b2-agents-working = 工作中
b2-agents-needs-approval = 需要批准
b2-agents-needs-input = 需要输入
b2-agents-idle = 空闲
b2-agents-done = 已完成
b2-agents-failed = 失败
b2-agents-unknown = 未知

b2-agents-session-folder = 其会话文件夹：{ $why }
b2-agents-no-settings = 未知设置文件夹，因此未配置任何智能体
b2-agents-started-in-mode = { $id } 以 { $mode } 模式启动（更改前会询问）；可在“模式”中选择其他模式
b2-agents-mode-switch-failed = 无法将 { $id } 切换到 { $mode }：{ $why }
b2-agents-no-model-name = `{ $model }` 不是模型名称
b2-agents-claude-code-failed = 启动 Claude Code 失败：{ $why }
b2-agents-nothing-starts = 无法启动任何智能体：{ $why }
b2-agents-not-configured = agent-host.toml 中没有 `{ $agent }`
b2-agents-start-failed = 启动 { $agent } 失败：{ $why }
b2-agents-checking = 正在检查 Claude Code…
b2-agents-token-error = Claude Agent 的登录令牌：{ $why }
b2-agents-answer-unsaved = 回答未保存：{ $why }
b2-agents-claude-agent-failed = 启动 Claude Agent 失败：{ $why }
b2-agents-added = 已将 { $name } 以 `{ $id }` 添加到 { $file }
b2-agents-add-failed = 添加 { $name } 失败：{ $why }
b2-agents-turn-undone = 第 { $turn } 轮已撤销：已还原 { $files } 个文件
b2-agents-undo-refused = 撤销被拒绝：{ $why }

b2-agents-mode-asks = 更改前询问
b2-agents-mode-edits = 编辑时不询问
b2-agents-mode-plans = 仅规划
b2-agents-mode-button = 模式：{ $words }（{ $mode }）
b2-agents-mode-for-claude = Claude Code 的模式
b2-agents-model = 模型
b2-agents-model-for-claude = Claude Code 的模型（留空：使用其默认值）
b2-agents-model-empty = 留空：Claude Code 默认值

b2-agents-headless = 无界面 CLI，运行一条提示
b2-agents-terminal-agent = 终端智能体，运行于受限终端
b2-agents-acp = ACP 智能体
b2-agents-no-network = 无网络
b2-agents-https = HTTPS 到 { $hosts }
b2-agents-without = 不含 { $features }
b2-agents-tools = 工具：{ $kinds }
b2-agents-budget = 预算 { $amount }

b2-agents-log-error = 错误
b2-agents-log-warning = 警告
b2-agents-log-info = 信息
b2-agents-log-debug = 调试
b2-agents-log-trace = 跟踪
b2-agents-models-more = { $n } 个模型：{ $shown }，另有 { $more } 个
b2-agents-models = { $n } 个模型：{ $shown }
b2-agents-data-fields = 来自智能体的数据（{ $n } 个字段）
b2-agents-data-items = 来自智能体的数据（{ $n } 项）
b2-agents-confined-tab = 智能体 { $id }（受限）
b2-agents-no-acp = 在此计算机上未找到其他 ACP 程序。

b2-agents-default = 默认
b2-agents-mode-value = 模式：{ $value }
b2-agents-mode-of-agent = 智能体的模式
b2-agents-model-name = 模型：{ $name }
b2-agents-model-of-agent = 智能体的模型
b2-agents-model-header = 模型：{ $header } ⓘ
b2-agents-model-set-by = 模型：由 { $agent } 设定 ⓘ
b2-agents-model-not-chosen = 智能体使用的模型与所选模型不同
b2-agents-plan-model-set = { $agent } 无法使用其当前设置的模型：您在其提供商处的套餐不包含该模型。请在智能体自身的设置中选择套餐内的模型（参见“模型：由…设定”），然后重新启动智能体。
b2-agents-plan-model-named-set = { $agent } 无法使用模型 { $model }：您在其提供商处的套餐不包含该模型。请在智能体自身的设置中选择套餐内的模型（参见“模型：由…设定”），然后重新启动智能体。
b2-agents-plan-model-choose = { $agent } 无法使用其当前设置的模型：您在其提供商处的套餐不包含该模型。请在“模型”中选择套餐内的模型。
b2-agents-plan-model-named-choose = { $agent } 无法使用模型 { $model }：您在其提供商处的套餐不包含该模型。请在“模型”中选择套餐内的模型。
b2-agents-modes = 模式
b2-agents-models-list = 模型
b2-agents-close = 关闭
b2-agents-no-choice = { $agent } 不向 Ferris IDEA 提供模型选择；它使用自身设置中的模型。在那里所做的更改在下一个会话生效。
b2-agents-no-choice-at = { $agent } 不向 Ferris IDEA 提供模型选择；它使用自身设置中的模型（{ $place }）。在那里所做的更改在下一个会话生效。
b2-agents-reported-last = 它最近报告的是 { $model }。
b2-agents-open-settings = 打开 { $name } 设置
b2-agents-copy-path = 复制路径
