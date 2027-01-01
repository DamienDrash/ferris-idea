### 状态栏中的获取、推送、更新和重置
### needs native review

git-why-credentials = 远程仓库需要凭据；请设置 SSH 密钥或凭据助手
git-why-timeout = 远程仓库未及时响应
git-why-failed = git 执行失败
git-why-refused = git 拒绝执行
git-why-rebase-stopped = 变基已停止
git-rejected = { $ref } 被拒绝（{ $why }）
git-rejected-stale = { $ref } 被拒绝（{ $why }）：上次获取后有人向它推送过；请先获取并查看对方的提交，再重新推送
git-rejected-behind = { $ref } 被拒绝（{ $why }）：远程仓库有该分支缺少的提交；请先更新项目，再推送
git-rejected-tag = { $ref } 被拒绝（{ $why }）：远程仓库有一个同名但不同的标签
git-ref-tag = 标签 { $name }
git-warning = { $report }。警告：{ $notice }
git-reset-failed = 重置失败：{ $why }
git-reset-nothing = 重置：未执行任何操作
git-reset-to = 已重置到 { $upstream }
git-reset-to-gave-up =
    { $n ->
       *[other] 已重置到 { $upstream }；放弃了 { $n } 个本地提交：{ $ids }
    }
git-reset-to-kept = 已重置到 { $upstream }；本地更改保留在贮藏中，它们在 { $files } 中有冲突
git-reset-to-both =
    { $n ->
       *[other] 已重置到 { $upstream }；放弃了 { $n } 个本地提交：{ $ids }；本地更改保留在贮藏中，它们在 { $files } 中有冲突
    }
git-fetch-failed = 获取失败：{ $why }
git-fetch-current = 获取：所有内容均为最新
git-fetch-done =
    { $n ->
       *[other] 已获取 { $n } 个引用
    }
git-update-failed = 更新失败：{ $why }
git-update-nothing = 更新：未从 { $upstream } 合并任何内容
git-update-local = 更新已停止：{ $files } 中的本地更改会被覆盖
git-update-conflict = 更新已停止：{ $files } 与 { $upstream } 冲突 — 请用“解决冲突…”解决
git-update-current = 更新：已是最新
git-update-done =
    { $n ->
       *[other] 已从 { $upstream } 更新：{ $n } 个文件有更改
    }
git-update-rebased =
    { $n ->
       *[other] 已通过变基从 { $upstream } 更新：重新应用了 { $n } 个提交
    }
git-update-rebase-conflict = 更新已停止：变基到 { $upstream } 时 { $files } 有冲突 — 解决后执行 Git.Continue 或 Git.Abort
git-push-failed = 推送失败：{ $why }
git-push-done =
    { $n ->
       *[other] 已推送 { $n } 个提交
    }
