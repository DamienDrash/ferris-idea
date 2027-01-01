### 启动智能体及其权限（SPEC-0348、SPEC-0357、SPEC-0363）。
### needs native review

ai-sessions-asks-approval =
    { $what ->
        [command] { $name } 正在等待您批准运行命令
        [file] { $name } 正在等待您批准更改文件
       *[other] { $name } 正在等待您的批准
    }
ai-sessions-asks-cancel = 取消
ai-sessions-asks-close = 关闭

ai-sessions-asks-one-prompt = 运行一个提示词
ai-sessions-asks-once = 运行一次 { $name }
ai-sessions-asks-once-how = { $words }。它不经询问即可工作，使用自己的 worktree，且不能使用 Ferris IDEA 的工具。
ai-sessions-asks-prompt = 提示词
ai-sessions-asks-run = 运行

ai-sessions-asks-confined-row = 在受限终端中启动
ai-sessions-asks-confined-popup = 在受限终端中启动
ai-sessions-asks-confined = 在受限终端中启动 { $name }
ai-sessions-asks-confined-how = { $words }。它使用自己的 worktree，且不能使用 Ferris IDEA 的工具。此窗口显示其终端，但不会向其中输入内容。
ai-sessions-asks-start = 启动
ai-sessions-asks-read-only = 其受限终端的只读视图
ai-sessions-asks-screen = 受限终端

ai-sessions-asks-continue = 在新的终端标签页中继续此 Claude Code 会话？
ai-sessions-asks-continue-yes = 继续
ai-sessions-asks-claude = Claude Code 在此项目的终端标签页中运行，使用您自己的 Claude Code 登录。
ai-sessions-dismiss = 忽略
ai-sessions-dismiss-name = 忽略错误
ai-sessions-in-window = 在此窗口中 · 您的 Claude 订阅
