### 项目房间：链接、角色、成员、共享终端和调试会话（SPEC-0323）。
### needs native review

d2-join-ago-moments = 不到一分钟前
d2-join-ago-minutes = { $n } 分钟前
d2-join-ago-hours = { $n } 小时前
d2-join-ago-days = { $n } 天前
d2-join-paired-host = 已配对的主机
d2-join-row-host = 主机
d2-join-row-project = 项目
d2-join-row-room = 房间
d2-join-row-key = 主机密钥
d2-join-row-role = 角色
d2-join-row-link = 链接
d2-join-row-pasted = 已粘贴
d2-join-done = 已以{ $role }身份加入 { $host } 上 { $folder } 的房间{ $less }
d2-join-joined = 已加入
d2-join-no-settings = 没有用于远程项目的设置文件夹
d2-join-cannot-open = 无法打开窗口：{ $why }
d2-join-title = 通过链接加入项目
d2-join-paste = 粘贴
d2-join-clear = 清除
d2-join-check-again = 重新检查
d2-join-working = 处理中…
d2-join-join = 加入
d2-join-cancel = 取消

d2-room-asking = 正在向主机查询房间…
d2-room-none = 尚无房间。通过房间，其他人可以与你同时处理相同的文件。
d2-room-name = 房间 { $name }
d2-room-never-ends = 永不过期
d2-room-ends-moments = 不到一分钟后过期
d2-room-ends-minutes = { $n } 分钟后过期
d2-room-ends-hours = { $n } 小时后过期
d2-room-ends-days = { $n } 天后过期
d2-room-connected = 已连接
d2-room-reconnecting-line = 正在重新连接 — 你的编辑会暂存，连接恢复后发送
d2-room-offline-line = 离线 — 你的编辑会暂存，直到重新连接
d2-room-you-in = 你在房间中
d2-room-nobody = 没有其他人
d2-room-and-more = 另有 { $n } 人
d2-room-with = 与 { $names }
d2-room-click-share = 点击共享
d2-room-widget = 房间 · { $count }
d2-room-widget-title = 项目房间 { $name }
d2-room-you = 你
d2-room-away = 离开
d2-room-not-here = 不在

d2-follow-following = 正在跟随 { $name }。输入或移动光标即可停止。
d2-follow-stopped = 已停止跟随 { $name }
d2-follow-left = { $name } 已离开房间；已停止跟随
d2-follow-unknown = 房间中没有参与者 { $name }
d2-follow-self = 窗口不能跟随自己
d2-news-started = { $who } 启动了 { $name }
d2-news-finished = { $who } 的 { $name } 已结束
d2-news-failed = { $who } 的 { $name } 失败
d2-avatar-away = 离开
d2-avatar-follows-you = 正在跟随你
d2-avatar-click-stop = 点击停止跟随
d2-avatar-click-follow = 点击跟随
d2-avatar-more = 另有 { $n } 人

d2-comment-resolved = 已解决
d2-comment-reply = 回复
d2-comment-reopen = 重新打开
d2-comment-resolve = 解决
d2-comment-new-on-line = 第 { $line } 行的新评论
d2-comment-comment = 评论
d2-comment-reply-to = 回复 { $name }
d2-comment-title = 评论
d2-comment-close = 关闭
d2-comment-cannot = 评论需要项目房间，并在其中具有评论者或更高角色
d2-comment-count =
    { $n ->
    [one] { $n } 条评论
   *[other] { $n } 条评论
    }
d2-comment-one-resolved = { $count } · 已解决
d2-comment-all-resolved = { $count } · 全部已解决
d2-comment-empty = 请先写评论
d2-comment-too-long = 评论最多 16384 字节
d2-comment-just-now = 刚刚
d2-comment-add = 添加评论

d2-history-needs-room = 房间历史需要项目房间（文件 › 共享项目…）
d2-history-outside = 房间之外
d2-history-edited = 编辑了 { $what }
d2-history-created = 创建了 { $what }
d2-history-created-folder = 创建了文件夹 { $what }
d2-history-renamed = 将 { $from } 重命名为 { $to }
d2-history-deleted = 删除了 { $what }
d2-history-changed-outside = 在房间之外更改了 { $what }
d2-history-version = 版本“{ $name }”
d2-history-and-more = { $shown } 等另外 { $n } 项
d2-history-changes = （{ $n } 处更改）
d2-history-marks = 版本“{ $name }”标记此时间点。“还原此版本”会将之后更改过的每个文件恢复到此时的状态。
d2-history-same = { $file } 前后内容相同
d2-history-empty = 此房间中尚无任何更改
d2-history-loading = 正在加载…
d2-history-version-badge = 版本
d2-history-of = { $project } 的房间历史
d2-history-close = 关闭

d2-debug-of = { $name } 的 { $adapter }
d2-debug-stopped = { $name } 已停止共享一个调试会话
d2-debug-stopped-this = { $name } 已停止共享此会话
d2-debug-watch-ended = 观看已结束：{ $why }
d2-debug-no-thread = 没有可观看的线程：{ $why }
d2-debug-refused = 调试器拒绝了该操作
d2-debug-watching = 正在观看 { $title }
d2-debug-open-of = 打开 { $name } 的调试会话
d2-debug-open = 打开
d2-debug-cannot-share = 无法共享：{ $why }
d2-debug-stop-own = 请先停止你自己的调试会话，然后再观看
d2-debug-cannot-watch = 无法观看：{ $why }
d2-term-gone = { $name } 不再共享终端
d2-term-no-room = 此窗口不在任何房间中；请先共享项目
d2-term-starting = 此终端仍在启动
d2-term-not-shared = 已停止共享
d2-term-ended = 已结束
d2-term-reconnecting = 正在重新连接
d2-term-tab = 终端（{ $name }）
d2-term-back-editor = 返回编辑器
d2-term-back-terminal = 返回终端
d2-term-yours-alone = 此终端仅供你使用；新建的终端可以共享
d2-term-open-of = 打开 { $name } 的终端
d2-term-open = 打开
d2-undo-undone = 已撤销：{ $name }（{ $n } 个文件）

d2-undo-redone = 已重做：{ $name }（{ $n } 个文件）
d2-undo-cannot-undo = 无法撤销 { $name }：{ $why }
d2-undo-cannot-redo = 无法重做 { $name }：{ $why }
