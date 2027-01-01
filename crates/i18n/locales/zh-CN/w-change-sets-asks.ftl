### 关于变更集的决定
### protected: bundled texts only
### needs native review

change-sets-status =
    { $status ->
         [pending] 待处理
         [applied] 已应用
         [rejected] 已拒绝
         [undone] 已撤销
        *[other] { $status }
    }
change-sets-count =
    { $status ->
         [pending] 待处理 { $count } 个
         [applied] 已应用 { $count } 个
         [rejected] 已拒绝 { $count } 个
         [undone] 已撤销 { $count } 个
        *[other] { $count } { $status }
    }
change-sets-new-file = 新文件
change-sets-file-deleted = 已删除
change-sets-no-files = 没有文件
change-sets-dropped = 接受会应用已勾选的代码块；未勾选的代码块会被丢弃
change-sets-stale-base = 在提出此修改之后已发生变化：拒绝接受该修改
change-sets-stale-written = 在变更集写入之后已发生变化：拒绝撤销
change-sets-rejected = 已拒绝
change-sets-accept-check = 接受
change-sets-reject = 拒绝
change-sets-accept-file = 接受文件
change-sets-reject-file = 拒绝文件
change-sets-undo-file = 撤销文件
change-sets-accept-all = 全部接受
change-sets-reject-all = 全部拒绝
change-sets-undo = 撤销
change-sets-withheld = 内容未显示：此类名称的文件通常包含机密
change-sets-done-applied = 已应用 { $count } 个文件
change-sets-done-undone = 已撤销 { $count } 个文件
change-sets-done-rejected = 已拒绝 { $count } 个文件
change-sets-done-hunk = 已拒绝 1 个代码块
change-sets-hybrid = 混合模式
change-sets-hybrid-line = 智能体的写入在此等待您审查
change-sets-hybrid-since = 智能体的写入在此等待您审查 · 自 { $when } 起开启，开启者：{ $by }
change-sets-hybrid-unreadable = 没有设置文件夹：无法读取混合模式
change-sets-hybrid-counts-on = 视为开启：{ $why }
change-sets-allow-runs = 允许运行
change-sets-allow-runs-line = 智能体仍可启动程序、测试和终端
change-sets-hybrid-now-on = 混合模式已开启
change-sets-hybrid-now-off = 混合模式已关闭
change-sets-runs-again = 智能体可以再次启动程序
change-sets-runs-no-more = 智能体不得再启动程序
