### 状态栏中的 Git 操作
### needs native review

git-files-more = { $shown } 另有 { $count } 个
git-note-restored = 已从智能检出贮藏中恢复本地更改
git-note-waits-rebase = 本地更改已搁置在贮藏“{ $stash }”中，直到变基完成
git-note-waits-merge = 本地更改已搁置在贮藏“{ $stash }”中，直到合并完成
git-note-kept = 本地更改保留在贮藏“{ $stash }”中：存在冲突
git-note-saved = 已先保存本地更改：{ $files }
git-checked-out-in = 已检出 { $branch }
git-host-continue = { $report }；请在主机上的终端中继续
git-checked-out = 已检出 { $branch }
git-checked-out-unsaved = 已检出 { $branch }；未保存的文本一并带过来了：{ $files }
git-checkout-failed = 检出失败：{ $why }
git-both-here = 两个版本：此处和“{ $branch }”
git-switch-unsaved = 未切换：无法保存 { $files }
git-created-tag = 已在 { $short } 处创建标签 { $name }
git-created-branch = 已在 { $short } 处创建分支 { $name }
git-new-tag-failed = 新建标签失败：{ $why }
git-new-branch-failed = 新建分支失败：{ $why }
git-commit-choose = 请为“{ $message }”选择文件并提交
git-fixup-failed = Fixup… 失败：{ $why }
git-squash-failed = 压缩到… 失败：{ $why }
git-copied-revision = 已复制修订号 { $short }
git-copied-patch = 已将 { $short } 复制为补丁
git-patch-failed = 复制为补丁失败：{ $why }
git-no-file-changed = { $short } 未更改任何文件
git-show-diff-failed = 显示差异失败：{ $why }
git-files-at = { $short } 处的文件
git-rebase-empty = 交互式变基：基点之后没有提交
git-vault-unused = 未使用保险库：{ $why }
git-vault-outcome = { $report } · 保险库：{ $outcome }
git-favourite = 已将 { $name } 标记为收藏
git-unfavourite = 已取消收藏 { $name }
git-favourite-failed = 无法保存收藏：{ $why }
git-copied-branch = 已复制分支名称 { $branch }
git-no-branch = HEAD 不在任何分支上
git-no-update-yet = 本次会话尚未更新
git-open-file-first = 请先打开仓库中的文件
git-added = 已将 { $path } 添加到 Git
git-add-failed = 添加失败：{ $why }
git-rollback-failed = 回滚失败：{ $why }
git-rollback-nothing = 没有可回滚的更改
git-rolled-back =
    { $n ->
       *[other] 已回滚 { $n } 个文件
    }
git-deleted-by-update = { $path } 已被更新删除
git-why-error = git 报告了错误
git-why-no-answer = 没有返回结果
git-why-credentials-host = 远程仓库需要凭据；请在 { $host } 上设置 SSH 密钥或凭据助手
