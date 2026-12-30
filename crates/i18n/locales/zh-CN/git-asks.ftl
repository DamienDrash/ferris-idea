### 可能丢失工作的 Git 操作：强制推送、重置、回滚、删除分支或储藏。
### needs native review

git-asks-push-title = 推送 { $branch } → { $remote }/{ $target }
git-asks-push-title-new = 推送 { $branch } → { $remote }/{ $target }（新建）
git-asks-push-title-upto = 推送 { $branch }（截至 { $commit }）→ { $remote }/{ $target }
git-asks-push-title-upto-new = 推送 { $branch }（截至 { $commit }）→ { $remote }/{ $target }（新建）
git-asks-push = 推送
git-asks-push-none = 没有要推送的提交（截至上次获取）
git-asks-push-target = 目标分支
git-asks-push-tags = 推送标签 (⌥T)
git-asks-push-force = 强制推送，仅当远程自上次获取后未更改时 (⌥F)
git-asks-push-forced = 强制推送
git-asks-push-force-off = 强制推送已在“设置 › Version Control”中关闭
git-asks-push-force-protected = { $branch } 是受保护的分支，绝不会被强制推送（设置 › Version Control）
git-asks-cancel = 取消

git-asks-update-title = 更新项目
git-asks-update-merge = 将传入的更改合并到当前分支 (⌥M)
git-asks-update-rebase = 将当前分支变基到传入的更改之上 (⌥R)
git-asks-update-reset =
    { $n ->
        [0] 将当前分支重置到其上游（没有会丢失的本地提交）(⌥E)
       *[other] 将当前分支重置到其上游，并放弃 { $n } 个本地提交 (⌥E)
    }
git-asks-update-note = 变基或重置前会储藏本地更改，之后再恢复。按 Enter 更新，按 Escape 取消。
git-asks-update = 更新

git-asks-rollback-choose = 回滚：勾选文件
git-asks-rollback-one = 回滚 { $file } 的更改？
git-asks-rollback-many =
    { $n ->
       *[other] 回滚 { $n } 个文件的更改？
    }
git-asks-rollback-files =
    { $n ->
       *[other] 回滚 { $n } 个文件
    }
git-asks-rollback-lost =
    { $n ->
       *[other] 将 { $n } 个文件回滚到上次提交？本地更改将丢失。
    }
git-asks-rollback-added = 删除已添加文件的本地副本
git-asks-rollback = 回滚
git-asks-rollback-more = { $files } 以及另外 { $n } 个
git-asks-rollback-unkept = 本地历史记录无法保留这些文件的文本，因此没有回滚任何内容。如果继续，这些文本将永久丢失：{ $files }
git-asks-rollback-anyway = 仍然回滚

git-asks-merged = 已将“{ $branch }”合并到“{ $into }”
git-asks-branch-keep = 保留“{ $branch }”
git-asks-branch-delete = 删除分支“{ $branch }”

git-asks-stash-changes = 储藏更改
git-asks-stash-untracked = 储藏更改，包括未跟踪的文件
git-asks-stash-none = 没有储藏
git-asks-stash-keys = 储藏 · Enter 应用，Shift+Enter 应用并删除，⌘D 显示更改，Delete 删除

git-asks-rebase-title = 交互式变基到 { $base }
git-asks-rebase-no-earlier = { $commit } 之前没有可供 { $action } 的提交
git-asks-rebase-no-message = 对 { $commit } 执行 reword 需要消息
git-asks-rebase-message = 新消息
git-asks-rebase-keys = P pick · R reword · S squash · F fixup · D drop · ⌥↑/⌥↓ 移动 · Tab 文件 · Enter 开始 · Escape 取消
git-asks-rebase-start = 开始变基
git-asks-rebase-reading = 正在读取提交…
git-asks-rebase-committer = 提交者：{ $name }
git-asks-rebase-diff-keys = { $path } — F7/⇧F7 下一处/上一处更改，Escape 关闭

git-asks-delete-branch = 删除
git-asks-abort-rebase = 中止变基
git-asks-abort-cherry-pick = 中止拣选
git-asks-abort-merge = 中止合并

git-asks-log-reset = 将当前分支重置到此处…
git-asks-log-reset-title = 将 { $branch } 重置到 { $commit }
git-asks-log-soft = Soft — 保留更改，且保持已暂存
git-asks-log-mixed = Mixed — 保留更改，但不暂存
git-asks-log-hard = Hard — 丢弃更改（先储藏）
git-asks-log-keep = Keep — 保留本地更改，如有冲突则拒绝
git-asks-log-drop = 丢弃提交
