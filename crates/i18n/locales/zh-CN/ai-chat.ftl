### AI 聊天窗口（SPEC-0138、SPEC-0363、SPEC-0368）。
### needs native review

ai-chat-title = AI 聊天

ai-chat-attach = 附加
ai-chat-attach-tip = 附加上下文
ai-chat-attach-file = 当前文件
ai-chat-attach-selection = 所选内容
ai-chat-attach-problems = 问题
ai-chat-attach-terminal = 终端（上一条命令）
ai-chat-attach-diff = Git 差异
ai-chat-attach-files = 文件…
ai-chat-attach-symbol = 符号…
ai-chat-attach-commit = 提交…
ai-chat-attach-structure = 项目结构
ai-chat-attachment-remove = 移除附件

ai-chat-conversation = 对话
ai-chat-you = 您
ai-chat-assistant = 助手
ai-chat-regenerate = 重新生成
ai-chat-copied = 已复制
ai-chat-copy-answer = 复制回答
ai-chat-copied-answer = 已复制回答
ai-chat-answer-previous = 上一个回答
ai-chat-answer-next = 下一个回答
ai-chat-newest = 最新 ↓
ai-chat-ask-heading = 就您的代码提问。
ai-chat-rule = 分隔线
ai-chat-table-size = { $columns } 列，{ $rows } 行

ai-chat-code-text = 文本
ai-chat-code-more = 行未显示完；请横向滚动
ai-chat-code-shown = 已显示 { $shown } / { $total } px
ai-chat-code-insert = 在光标处插入
ai-chat-code-replace = 替换所选内容
ai-chat-code-terminal = 插入终端
ai-chat-code-apply-ask = 应用…

ai-chat-model-none = 未设置
ai-chat-model-off = 已关闭
ai-chat-model-plan = Claude · 您的订阅
ai-chat-model-key = { $model } · API 密钥
ai-chat-model-local = { $model } · 本地
ai-chat-model-off-why = AI 功能已在“设置 › Tools › AI Assistant”中关闭。
ai-chat-model-through = 通过 { $name }
ai-chat-model-through-plan = 通过 Claude Code，使用您的 Claude 订阅
ai-chat-model-through-version = 通过 Claude Code { $version }，使用您的 Claude 订阅
ai-chat-model-through-named = 通过 Claude Code，使用您的 Claude 订阅（{ $plan }）
ai-chat-model-through-both = 通过 Claude Code { $version }，使用您的 Claude 订阅（{ $plan }）
ai-chat-model-signed-out = Claude Code 未登录。

ai-chat-choose = 请选择聊天使用的服务。
ai-chat-off = AI 功能已关闭。
ai-chat-open-settings = 打开 AI 设置
ai-chat-sign-in = 登录 Claude Code 即可使用您的 Claude 订阅聊天。
ai-chat-ended = 此会话已结束。重新启动后可继续。
ai-chat-restart = 重新启动会话
ai-chat-choose-model = 请在下方的“模型”中选择其他模型。

ai-chat-send = 发送
ai-chat-queue = 排队
ai-chat-question = 问题
ai-chat-question-hint = 提问…
ai-chat-keys-send = ↩ 发送 · ⇧↩ 换行
ai-chat-keys-queue = ↩ 加入队列 · ⇧↩ 换行
ai-chat-message = 给智能体的消息
ai-chat-message-answer = 给智能体的消息：它正在等待您的回答
ai-chat-message-hint = 给 { $name } 发消息…
ai-chat-answer-hint = 回答 { $name }…
ai-chat-add-file = + 文件
ai-chat-add-file-name = 附加打开的文件
ai-chat-add-selection = + 所选内容
ai-chat-add-selection-name = 附加所选内容
ai-chat-context-remove = 移除 { $label }
ai-chat-terminal-line = 请在 Claude Code 的终端中输入
ai-chat-show-terminal = 显示终端

ai-chat-answering = { $name } 正在回答 · { $secs } 秒
ai-chat-stop = 停止
ai-chat-stop-key = 停止 { $key }
ai-chat-menu-log = 智能体日志
ai-chat-menu-close = 关闭会话
ai-chat-menu-inbox = 打开收件箱

ai-chat-thought = 思考了 { $secs } 秒
ai-chat-start = 启动详情
ai-chat-plan = 计划 · 已完成 { $done } / { $all }
ai-chat-less = 收起
ai-chat-full = 显示全文
ai-chat-full-lines =
    { $n ->
       *[other] 显示全文（还有 { $n } 行）
    }
ai-chat-text-full = 全文
ai-chat-text-summary = 摘要
ai-chat-tool-done = 已完成
ai-chat-tool-failed = 失败
ai-chat-tool-running = 运行中
ai-chat-seconds = { $secs } 秒

ai-chat-turn-done =
    { $n ->
       *[other] 第 { $turn } 轮已完成 · { $time } · 更改了 { $n } 个文件
    }
ai-chat-turn-undone =
    { $n ->
       *[other] 第 { $turn } 轮已撤销 · 恢复了 { $n } 个文件
    }
ai-chat-turn-added = 已添加
ai-chat-turn-modified = 已修改
ai-chat-turn-deleted = 已删除
ai-chat-turn-by-command = 由命令更改
ai-chat-turn-review = 查看更改
ai-chat-turn-undo = 撤销第 { $turn } 轮

ai-chat-queue-item = 第 { $at } 条，共 { $n } 条：{ $text }
ai-chat-queue-chips =
    { $n ->
       *[other] { $n } 个附件
    }
ai-chat-queue-added = 已加入队列，位置 { $at } / { $n }
ai-chat-queue-moved = 已移动到位置 { $at } / { $n }
ai-chat-queue-back = 已放回位置 { $at } / { $n }
ai-chat-queue-removed = 已从队列中移除；⌘Z 可放回
ai-chat-queue-resume = 继续
ai-chat-queue-resume-name = 继续队列
ai-chat-queue-pause = 暂停
ai-chat-queue-pause-name = 暂停队列
ai-chat-queue-list = 排队的消息，{ $n } 条
ai-chat-queue-edit = 编辑
ai-chat-queue-edit-name = 编辑排队的消息 { $at }
ai-chat-queue-remove-name = 移除排队的消息 { $at }
ai-chat-queue-drag = 拖动以重新排序：{ $name }
ai-chat-queue-menu = 排队的消息
ai-chat-queue-top = 移到最前
ai-chat-queue-bottom = 移到最后

ai-chat-usage = 用量与限额
ai-chat-usage-thousands = ,
ai-chat-usage-decimal = .
ai-chat-usage-turn = 第 { $turn } 轮
ai-chat-usage-in = 输入 { $n } 个 token
ai-chat-usage-in-cache = 输入 { $n } 个 token（{ $cached } 个来自缓存）
ai-chat-usage-out = 输出 { $n } 个
ai-chat-usage-out-only = 输出 { $n } 个 token
ai-chat-usage-no-tokens = 未报告 token 数
ai-chat-usage-cost = 按 API 价格约 ${ $cost }
ai-chat-usage-no-cost = 未报告费用
ai-chat-usage-none = 第 { $turn } 轮：{ $name } 未报告用量。
ai-chat-usage-estimate = 仅为估算。您的订阅不按 token 计费。
ai-chat-usage-no-limits = { $name } 尚未报告您订阅的限额。
ai-chat-usage-extra = 正在使用额外用量
ai-chat-usage-as-of = 截至 { $time }
ai-chat-limit = 限额
ai-chat-limit-week = 每周限额
ai-chat-limit-hours = 5 小时限额
ai-chat-limit-named = { $name } 限额
ai-chat-limit-is = { $limit }：{ $state }
ai-chat-limit-within = 未超限额
ai-chat-limit-close = 接近限额
ai-chat-limit-reached = 已达限额
ai-chat-limit-unknown = 未报告状态
ai-chat-limit-used = 已用 { $n }%
ai-chat-limit-resets = { $when } 重置
ai-chat-when = { $month }{ $day }日（{ $weekday }）{ $time }
ai-chat-weekday =
    { $n ->
        [0] 周四
        [1] 周五
        [2] 周六
        [3] 周日
        [4] 周一
        [5] 周二
       *[6] 周三
    }
ai-chat-month =
    { $n ->
        [0] 1月
        [1] 2月
        [2] 3月
        [3] 4月
        [4] 5月
        [5] 6月
        [6] 7月
        [7] 8月
        [8] 9月
        [9] 10月
        [10] 11月
       *[11] 12月
    }
ai-chat-tab-local = 本地
ai-chat-queue-stopped = 停止后已暂停
ai-chat-queue-ended = 已暂停：{ $name } 已结束
ai-chat-queue-ended-chat = 已暂停：助手已结束
ai-chat-queue-failed = 已暂停：未发送：{ $why }
ai-chat-queue-waits = 正在等待您回答 { $name }
ai-chat-queue-waits-chat = 正在等待您回答助手
ai-chat-queue-order = 已排队（{ $n }） · 按此顺序发送
ai-chat-queue-why-hidden = 显示聊天后才能发送
ai-chat-queue-why-unknown = 问题无法发送
ai-chat-queue-by-you = 由您添加
ai-chat-queue-by = 由 { $name } 添加
