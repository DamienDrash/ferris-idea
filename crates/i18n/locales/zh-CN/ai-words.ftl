### AI 会话的状态（SPEC-0363）。
### needs native review

ai-words-working = 工作中
ai-words-silent = 没有动静
ai-words-approval = 需要批准
ai-words-input = 需要回答
ai-words-sign-in = 需要登录
ai-words-error = 错误
ai-words-ready = 就绪
ai-words-done = 已完成
ai-words-stopped = 已停止
ai-words-group-needs-you = 需要您
ai-words-group-running = 运行中
ai-words-group-idle = 聊天和空闲会话
ai-words-group-earlier = 早先的 Claude Code 会话

ai-words-seconds = { $n } 秒
ai-words-minutes = { $n } 分钟

ai-words-is-working = { $name } 正在工作
ai-words-is-answering = { $name } 正在回答
ai-words-is-starting = { $name } 正在启动
ai-words-is-signing-in = { $name } 正在登录
ai-words-is-asking = { $name } 正在向您提问
ai-words-silent-for = { $name } 已有 { $age } 没有发送任何内容
ai-words-silent-since = { $name } 自 { $time } 起没有发送任何内容
ai-words-answer-terminal = { $name } 正在其终端中等待您的回答
ai-words-wait-terminal = { $name } 正在其终端中等待您
ai-words-asks = { $name } 向您提出了问题
ai-words-needs-sign-in = { $name } 需要您登录
ai-words-exit-code = { $name } 意外停止（退出代码 { $code }）
ai-words-signal = { $name } 被信号终止
ai-words-limit = { $name } 因 { $limit } 停止
ai-words-refused = { $name } 拒绝继续
ai-words-has-error = { $name } 出现错误
ai-words-ready-question = { $name } 已准备好回答您的下一个问题
ai-words-ready-first = { $name } 已准备好接收您的第一条消息
ai-words-ready-next = { $name } 已准备好接收您的下一条消息
ai-words-earlier = { $name } 已在早先的运行中完成此会话
ai-words-turn-done = { $name } 已完成第 { $turn } 轮
ai-words-ended = { $name } 已结束
ai-words-you-stopped = 您停止了 { $name }

ai-words-step-on =
    { $kind ->
        [read] { $name } 正在读取 { $target }
        [edit] { $name } 正在编辑 { $target }
        [delete] { $name } 正在删除 { $target }
        [move] { $name } 正在移动 { $target }
        [search] { $name } 正在搜索 { $target }
        [execute] { $name } 正在运行 { $target }
        [fetch] { $name } 正在获取 { $target }
        [think] { $name } 正在思考
       *[other] { $name } 正在使用工具：{ $target }
    }
ai-words-step =
    { $kind ->
        [read] { $name } 正在读取
        [edit] { $name } 正在编辑
        [delete] { $name } 正在删除
        [move] { $name } 正在移动
        [search] { $name } 正在搜索
        [execute] { $name } 正在运行
        [fetch] { $name } 正在获取
        [think] { $name } 正在思考
       *[other] { $name } 正在使用工具
    }
ai-words-did-on =
    { $kind ->
        [read] 已读取 { $target }
        [edit] 已编辑 { $target }
        [delete] 已删除 { $target }
        [move] 已移动 { $target }
        [search] 已搜索 { $target }
        [execute] 已运行 { $target }
        [fetch] 已获取 { $target }
        [think] 已思考
       *[other] { $target }
    }
ai-words-did =
    { $kind ->
        [read] 已读取
        [edit] 已编辑
        [delete] 已删除
        [move] 已移动
        [search] 已搜索
        [execute] 已运行
        [fetch] 已获取
        [think] 已思考
       *[other] 已使用工具
    }
ai-words-does-on =
    { $kind ->
        [read] 正在读取 { $target }
        [edit] 正在编辑 { $target }
        [delete] 正在删除 { $target }
        [move] 正在移动 { $target }
        [search] 正在搜索 { $target }
        [execute] 正在运行 { $target }
        [fetch] 正在获取 { $target }
        [think] 正在思考
       *[other] { $target }
    }
ai-words-does =
    { $kind ->
        [read] 正在读取
        [edit] 正在编辑
        [delete] 正在删除
        [move] 正在移动
        [search] 正在搜索
        [execute] 正在运行
        [fetch] 正在获取
        [think] 正在思考
       *[other] 已使用工具
    }
ai-words-could-not-on =
    { $kind ->
        [read] 无法读取 { $target }
        [edit] 无法编辑 { $target }
        [delete] 无法删除 { $target }
        [move] 无法移动 { $target }
        [search] 无法搜索 { $target }
        [execute] 无法运行 { $target }
        [fetch] 无法获取 { $target }
        [think] 无法思考
       *[other] { $target }
    }
ai-words-could-not =
    { $kind ->
        [read] 无法读取
        [edit] 无法编辑
        [delete] 无法删除
        [move] 无法移动
        [search] 无法搜索
        [execute] 无法运行
        [fetch] 无法获取
        [think] 无法思考
       *[other] 已使用工具
    }
ai-words-asked = 向您提出了问题
