### AI Chat 窗口的请求栏（SPEC-0363）。
### protected: bundled texts only
### needs native review

ai-dock-key-pointer-only = 允许需要点击。在此设置下，按键不能批准。
ai-dock-key-from-program = 程序发送的按键不能批准。请按键盘上的空格键或点击。
ai-dock-key-not-enter = 回车键不能批准。请按两次空格键或点击。
ai-dock-key-too-soon = 允许尚未激活：请稍等片刻，然后按空格键。
ai-dock-hint-pointer = 只有您能批准：点击以允许。
ai-dock-hint-space = 只有您能批准：点击，或按两次空格键。
ai-dock-hint-system = 只有您能批准：点击，或按空格键并在系统验证中确认。
ai-dock-platform-windows = Windows 不会告诉 Ferris IDEA 按键来自键盘还是其他程序；Ferris IDEA 自带 UI 驱动发送的按键会被拒绝。
ai-dock-platform-wayland = 在 Wayland 上，Ferris IDEA 无法区分键盘按键和其他程序发送的按键（在 X11 上可以）；Ferris IDEA 自带 UI 驱动发送的按键会被拒绝。
ai-dock-press-again-note = 请在 2 秒内再按一次空格键以允许。

ai-dock-check-confirm = 请在系统对话框中确认…
ai-dock-check-changed = 请求在此期间已更改；未允许任何操作。
ai-dock-check-refused = 未通过系统验证；未允许任何操作。
ai-dock-check-cancelled = 系统验证已取消；未允许任何操作。
ai-dock-check-failed = 无法运行系统验证：{ $why }
ai-dock-allow-inactive = “允许一次”尚未激活：请求刚刚更改。请再次点击。
ai-dock-button-inactive = 此按钮尚未激活：请求栏刚刚更改。请再次点击。
ai-dock-opened = 已在浏览器中打开。
ai-dock-copied-command = 已复制命令
ai-dock-copied-link = 链接已复制。

ai-dock-type-answer = 请在下方的消息框中输入您的回答。
ai-dock-asks-you = { $name } 在问您
ai-dock-show-terminal = 显示终端
ai-dock-terminal-waits = Claude Code 正在其终端中等待您的回答
ai-dock-pager = 第 { $at } 个，共 { $n } 个
ai-dock-previous = 上一个请求
ai-dock-next = 下一个请求
ai-dock-details = 详细信息
ai-dock-hide-details = 隐藏详细信息

ai-dock-wants-command = { $name } 想要运行命令
ai-dock-wants-delete = { $name } 想要删除一个文件
ai-dock-wants-move = { $name } 想要移动一个文件
ai-dock-wants-edit = { $name } 想要编辑 { $files } 个文件
ai-dock-wants-read = { $name } 想要读取一个文件
ai-dock-wants-fetch = { $name } 想要从网络获取内容
ai-dock-wants-search = { $name } 想要搜索
ai-dock-wants-approval = { $name } 请求您批准
ai-dock-calls-it = { $name } 称其为：{ $title }
ai-dock-refused-similar = 您在本轮中拒绝过类似的请求。
ai-dock-in-folder = 位置：{ $folder }
ai-dock-in-project = 位置：{ $folder }（项目文件夹）
ai-dock-copy-command = 复制命令
ai-dock-line-added = 第 { $n } 行，新增：{ $text }
ai-dock-line-removed = 第 { $n } 行，删除：{ $text }
ai-dock-line-unchanged = 第 { $n } 行，未更改：{ $text }
ai-dock-more-lines = 还有 { $more } 行

ai-dock-scope-command = “允许一次”只把这条命令执行一次。下一条命令会再次询问。
ai-dock-scope-edit = “允许一次”仅适用于这次编辑。下次会再次询问。
ai-dock-scope-request = “允许一次”仅适用于这次请求。下次会再次询问。
ai-dock-may-not-ask-again = { $name } 可能不会再就此询问。
ai-dock-standing = { $name } 还提供长期批准；Ferris IDEA 每次都会询问。
ai-dock-agent-label = { $name } 的标签：{ $label }

ai-dock-dont-allow = 不允许
ai-dock-dont-allow-why = 不允许并说明原因…
ai-dock-allow-once = 允许一次
ai-dock-press-again-allow = 再按空格键以允许
ai-dock-allow-spoken-pointer = 允许一次——只有您能批准；请点击
ai-dock-allow-spoken-space = 允许一次——只有您能批准；点击，或按两次空格键
ai-dock-allow-spoken-system = 允许一次——只有您能批准；点击，或按空格键并确认
ai-dock-not-yet-active = 尚未激活
ai-dock-tell-why = 告诉 { $name } 原因（可选）
ai-dock-send-refusal = 不允许并发送
ai-dock-cancel = 取消

ai-dock-presence-run = Ferris IDEA：允许 { $name } 运行一次 { $command }
ai-dock-presence-edit = Ferris IDEA：允许 { $name } 编辑一次 { $path }
ai-dock-presence-edit-files = Ferris IDEA：允许 { $name } 编辑一次 { $files } 个文件
ai-dock-presence-other = Ferris IDEA：允许 { $name } 执行一次 { $title }
ai-dock-presence-open = Ferris IDEA：为 { $name } 打开 { $host }
ai-dock-presence-sign-in = Ferris IDEA：使用 { $method } 登录 { $name }

ai-dock-keychain = { $name } 可以读取您的登录钥匙串。
ai-dock-signing-in = 正在使用 { $method } 登录… 请在 { $name } 打开的位置完成。
ai-dock-wants-open = { $name } 想要打开：{ $host }
ai-dock-press-again-open = 再按空格键以打开
ai-dock-open-browser = 在浏览器中打开
ai-dock-open-spoken = 在浏览器中打开 { $host }
ai-dock-copy-link = 复制链接
ai-dock-cancel-sign-in = 取消登录
ai-dock-needs-sign-in = { $name } 需要您登录
ai-dock-sign-in-failed = 使用 { $method } 登录失败：{ $why }。
ai-dock-choose-how = 请选择方式。{ $name } 会打开自己的登录界面；Ferris IDEA 不会看到您的密码或密钥。
ai-dock-retry = 重试：{ $method }
ai-dock-sign-in = 登录：{ $method }
ai-dock-press-again-sign-in = 再按空格键以登录
ai-dock-more-ways = 更多方式（{ $n }）
