### 所有项目和任务的概览（SPEC-0392）。
### needs native review

overview-title = 概览
overview-this-computer = 此计算机
overview-button-waiting = 概览，{ $count } 个任务在等您
overview-without-window = { $count } 个智能体没有窗口
overview-close = 关闭概览
overview-merge-first = 请先完成或关闭合并，再打开概览。

overview-list = 项目和任务
overview-empty = 没有打开的项目，也没有正在工作的智能体。
overview-reading = 正在读取…
overview-footer = 打开项目或任务不会停止其他智能体。≈ 是智能体自己的估算。

overview-waiting = { $count } 个等待中
overview-running = { $count } 个运行中
overview-finished = { $count } 个已完成但未查看
overview-interrupted = { $count } 个已中断

overview-go-to-project = 转到项目
overview-open-project = 打开项目
overview-this-window = 此窗口
overview-safe-mode = 安全模式
overview-fold = 隐藏 { $project } 的任务
overview-unfold = 显示 { $project } 的任务

overview-no-title = 没有首条消息的任务
overview-own-copy = 独立工作副本：{ $name }
overview-agent-says = { $agent }：“{ $words }”

overview-state-needs-approval = 需要批准
overview-state-needs-input = 需要回答
overview-state-sign-in = 需要登录
overview-state-error = 错误
overview-state-no-sign-of-life = 没有动静
overview-state-interrupted = 已中断
overview-state-finished = 已完成，未查看
overview-state-working = 工作中
overview-state-ready = 就绪
overview-state-done = 已完成
overview-state-stopped = 已停止

overview-safe-mode-not-read = 安全模式：未读取
overview-not-read = 尚未读取
overview-no-changes = 没有更改
overview-files = { $count } 个文件
overview-commits = { $count } 个提交
overview-without-lines = { $count } 个文件没有行数
overview-since-turn = 从第 { $turn } 轮起已知
overview-changes-incomplete = 并非所有文件都已比较

overview-checks-not-run = 未运行
overview-checks-passed = 已通过
overview-checks-for-this-state = { $time }，针对当前状态
overview-checks-failed = 失败：{ $gate }
overview-checks-out-of-date = 已过期
overview-checks-changed-since = { $time } 之后有更改

overview-group-by = 分组依据
overview-group-by-name = 分组依据：{ $what }
overview-group-project = 项目
overview-group-state = 状态
overview-group-computer = 计算机
overview-group-agent = 智能体
overview-filter = 筛选
overview-filter-name = 按任务、智能体、项目、计算机和状态中的词筛选
overview-filter-none = 没有项目或任务包含所有这些词。
overview-tasks = { $count } 个任务

agents-show-running = 显示正在运行的智能体
agents-stop-no-folder = 未找到设置文件夹，因此无法停止智能体
agents-stopped-all = 已停止所有智能体：在您恢复之前，不会启动任何智能体，也不会执行智能体要做的任何更改
agents-resumed = 已恢复智能体
agents-stop-failed = 无法更改紧急停止：{ $error }
agents-window-title = Ferris IDEA，{ $count } 个智能体正在运行

overview-stop = 停止
overview-stopping = 正在停止…
overview-stop-failed = 无法停止智能体：{ $error }
overview-stop-still-runs = 它仍在运行；其会话会说明剩下哪个进程

agents-notice-waits = 正在等待您的答复。
agents-notice-failed = 已失败。
agents-notice-finished = 已完成。
