### AI 聊天：发送什么、哪些操作会先询问（SPEC-0138、SPEC-0313、SPEC-0363）。
### needs native review

ai-chat-asks-nothing-sent = 关闭期间，不会向 AI 服务发送任何内容。
ai-chat-asks-offered = 打开的文件会显示在对话下方；只有您点击它时才会发送。“+”可附加文件、符号、所选内容、问题、终端输出、提交、Git 差异或项目结构；@ 用于选择文件。
ai-chat-asks-context-on = 将随下一个问题发送；点击可不发送
ai-chat-asks-context-off = 不会发送；点击可随下一个问题发送
ai-chat-asks-sharing = 正在共享：{ $tabs } — 其上一条命令有变化时，会随每个问题发送
ai-chat-asks-terminal = 将命令输入终端；只有您按 Enter 键后才会运行

ai-chat-asks-apply-to = 应用到 { $file }
ai-chat-asks-apply-same = { $file } 中已有这段代码
ai-chat-asks-apply-changes =
    { $added ->
       *[other] 对 { $file } 的更改：添加 { $added } 行，删除 { $deleted } 行 — 在您应用之前不会有任何更改
    }
ai-chat-asks-apply = 应用更改
ai-chat-asks-cancel = 取消

ai-chat-asks-link = 打开链接
ai-chat-asks-link-open = 在浏览器中打开此地址？
ai-chat-asks-link-refused = 聊天中只能打开 http 和 https 地址。
ai-chat-asks-open = 打开

ai-chat-asks-no-questions = 不询问
ai-chat-asks-keychain = 可读取您的登录钥匙串
ai-chat-asks-reason = “不允许”的理由
ai-chat-asks-token = 登录令牌…
