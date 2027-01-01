### 状态栏中的 Git 操作
### needs native review

git-op-running =
    { $op ->
        [stash] 贮藏…
        [stash-pop] 弹出贮藏…
        [stash-apply] 应用贮藏…
        [stash-drop] 删除贮藏…
        [continue] 继续…
        [abort] 中止…
        [skip] 跳过…
        [irebase] 交互式变基…
        [fetch] 获取…
        [push] 推送…
        [update] 更新…
        [reset-upstream] 重置…
        [undo] 撤销提交 { $name }…
        [new-tag] 在 { $name } 处新建标签…
        [new-branch] 在 { $name } 处新建分支…
        [rename] 将 { $name } 重命名为 { $other }…
        [delete-branch] 删除分支 { $name }…
        [rebase-onto] 变基到 { $name }…
        [smart-rebase-onto] 智能变基到 { $name }…
        [rebase] 将 { $name } 变基到 { $other }…
        [smart-rebase] 智能将 { $name } 变基到 { $other }…
        [merge] 合并 { $name }…
        [smart-merge] 智能合并 { $name }…
        [cherry-pick] 拣选 { $name }…
        [smart-cherry-pick] 智能拣选 { $name }…
        [revert] 还原 { $name }…
        [smart-revert] 智能还原 { $name }…
        [reset] 重置 ({ $name }) 到 { $other }…
        [smart-reset] 智能重置 ({ $name }) 到 { $other }…
        [drop] 丢弃 { $name }…
        [smart-drop] 智能丢弃 { $name }…
        [checkout] 检出 { $name }…
        [smart-checkout] 智能检出 { $name }…
       *[other] { $name }…
    }
git-op-done =
    { $op ->
        [stash] 贮藏完成{ $notes }
        [stash-pop] 弹出贮藏完成{ $notes }
        [stash-apply] 应用贮藏完成{ $notes }
        [stash-drop] 删除贮藏完成{ $notes }
        [continue] 继续完成{ $notes }
        [abort] 中止完成{ $notes }
        [skip] 跳过完成{ $notes }
        [irebase] 交互式变基完成{ $notes }
        [fetch] 获取完成{ $notes }
        [push] 推送完成{ $notes }
        [update] 更新完成{ $notes }
        [reset-upstream] 重置完成{ $notes }
        [undo] 撤销提交 { $name }完成{ $notes }
        [new-tag] 在 { $name } 处新建标签完成{ $notes }
        [new-branch] 在 { $name } 处新建分支完成{ $notes }
        [rename] 将 { $name } 重命名为 { $other }完成{ $notes }
        [delete-branch] 删除分支 { $name }完成{ $notes }
        [rebase-onto] 变基到 { $name }完成{ $notes }
        [smart-rebase-onto] 智能变基到 { $name }完成{ $notes }
        [rebase] 将 { $name } 变基到 { $other }完成{ $notes }
        [smart-rebase] 智能将 { $name } 变基到 { $other }完成{ $notes }
        [merge] 合并 { $name }完成{ $notes }
        [smart-merge] 智能合并 { $name }完成{ $notes }
        [cherry-pick] 拣选 { $name }完成{ $notes }
        [smart-cherry-pick] 智能拣选 { $name }完成{ $notes }
        [revert] 还原 { $name }完成{ $notes }
        [smart-revert] 智能还原 { $name }完成{ $notes }
        [reset] 重置 ({ $name }) 到 { $other }完成{ $notes }
        [smart-reset] 智能重置 ({ $name }) 到 { $other }完成{ $notes }
        [drop] 丢弃 { $name }完成{ $notes }
        [smart-drop] 智能丢弃 { $name }完成{ $notes }
        [checkout] 检出 { $name }完成{ $notes }
        [smart-checkout] 智能检出 { $name }完成{ $notes }
       *[other] { $name }完成{ $notes }
    }
git-op-failed =
    { $op ->
        [stash] 贮藏失败：{ $why }
        [stash-pop] 弹出贮藏失败：{ $why }
        [stash-apply] 应用贮藏失败：{ $why }
        [stash-drop] 删除贮藏失败：{ $why }
        [continue] 继续失败：{ $why }
        [abort] 中止失败：{ $why }
        [skip] 跳过失败：{ $why }
        [irebase] 交互式变基失败：{ $why }
        [fetch] 获取失败：{ $why }
        [push] 推送失败：{ $why }
        [update] 更新失败：{ $why }
        [reset-upstream] 重置失败：{ $why }
        [undo] 撤销提交 { $name }失败：{ $why }
        [new-tag] 在 { $name } 处新建标签失败：{ $why }
        [new-branch] 在 { $name } 处新建分支失败：{ $why }
        [rename] 将 { $name } 重命名为 { $other }失败：{ $why }
        [delete-branch] 删除分支 { $name }失败：{ $why }
        [rebase-onto] 变基到 { $name }失败：{ $why }
        [smart-rebase-onto] 智能变基到 { $name }失败：{ $why }
        [rebase] 将 { $name } 变基到 { $other }失败：{ $why }
        [smart-rebase] 智能将 { $name } 变基到 { $other }失败：{ $why }
        [merge] 合并 { $name }失败：{ $why }
        [smart-merge] 智能合并 { $name }失败：{ $why }
        [cherry-pick] 拣选 { $name }失败：{ $why }
        [smart-cherry-pick] 智能拣选 { $name }失败：{ $why }
        [revert] 还原 { $name }失败：{ $why }
        [smart-revert] 智能还原 { $name }失败：{ $why }
        [reset] 重置 ({ $name }) 到 { $other }失败：{ $why }
        [smart-reset] 智能重置 ({ $name }) 到 { $other }失败：{ $why }
        [drop] 丢弃 { $name }失败：{ $why }
        [smart-drop] 智能丢弃 { $name }失败：{ $why }
        [checkout] 检出 { $name }失败：{ $why }
        [smart-checkout] 智能检出 { $name }失败：{ $why }
       *[other] { $name }失败：{ $why }
    }
git-op-stopped =
    { $op ->
        [stash] 贮藏已停止：{ $files } 中有冲突{ $notes }
        [stash-pop] 弹出贮藏已停止：{ $files } 中有冲突{ $notes }
        [stash-apply] 应用贮藏已停止：{ $files } 中有冲突{ $notes }
        [stash-drop] 删除贮藏已停止：{ $files } 中有冲突{ $notes }
        [continue] 继续已停止：{ $files } 中有冲突{ $notes }
        [abort] 中止已停止：{ $files } 中有冲突{ $notes }
        [skip] 跳过已停止：{ $files } 中有冲突{ $notes }
        [irebase] 交互式变基已停止：{ $files } 中有冲突{ $notes }
        [fetch] 获取已停止：{ $files } 中有冲突{ $notes }
        [push] 推送已停止：{ $files } 中有冲突{ $notes }
        [update] 更新已停止：{ $files } 中有冲突{ $notes }
        [reset-upstream] 重置已停止：{ $files } 中有冲突{ $notes }
        [undo] 撤销提交 { $name }已停止：{ $files } 中有冲突{ $notes }
        [new-tag] 在 { $name } 处新建标签已停止：{ $files } 中有冲突{ $notes }
        [new-branch] 在 { $name } 处新建分支已停止：{ $files } 中有冲突{ $notes }
        [rename] 将 { $name } 重命名为 { $other }已停止：{ $files } 中有冲突{ $notes }
        [delete-branch] 删除分支 { $name }已停止：{ $files } 中有冲突{ $notes }
        [rebase-onto] 变基到 { $name }已停止：{ $files } 中有冲突{ $notes }
        [smart-rebase-onto] 智能变基到 { $name }已停止：{ $files } 中有冲突{ $notes }
        [rebase] 将 { $name } 变基到 { $other }已停止：{ $files } 中有冲突{ $notes }
        [smart-rebase] 智能将 { $name } 变基到 { $other }已停止：{ $files } 中有冲突{ $notes }
        [merge] 合并 { $name }已停止：{ $files } 中有冲突{ $notes }
        [smart-merge] 智能合并 { $name }已停止：{ $files } 中有冲突{ $notes }
        [cherry-pick] 拣选 { $name }已停止：{ $files } 中有冲突{ $notes }
        [smart-cherry-pick] 智能拣选 { $name }已停止：{ $files } 中有冲突{ $notes }
        [revert] 还原 { $name }已停止：{ $files } 中有冲突{ $notes }
        [smart-revert] 智能还原 { $name }已停止：{ $files } 中有冲突{ $notes }
        [reset] 重置 ({ $name }) 到 { $other }已停止：{ $files } 中有冲突{ $notes }
        [smart-reset] 智能重置 ({ $name }) 到 { $other }已停止：{ $files } 中有冲突{ $notes }
        [drop] 丢弃 { $name }已停止：{ $files } 中有冲突{ $notes }
        [smart-drop] 智能丢弃 { $name }已停止：{ $files } 中有冲突{ $notes }
        [checkout] 检出 { $name }已停止：{ $files } 中有冲突{ $notes }
        [smart-checkout] 智能检出 { $name }已停止：{ $files } 中有冲突{ $notes }
       *[other] { $name }已停止：{ $files } 中有冲突{ $notes }
    }
git-op-stopped-go =
    { $op ->
        [plain-rebase] 变基已停止：{ $files } 中有冲突 — 请解决并暂存，然后执行 Git: 继续（或 Git: 中止）{ $notes }
       *[plain-merge] 合并已停止：{ $files } 中有冲突 — 请解决并暂存，然后执行 Git: 继续（或 Git: 中止）{ $notes }
        [plain-cherry-pick] 拣选已停止：{ $files } 中有冲突 — 请解决并暂存，然后执行 Git: 继续（或 Git: 中止）{ $notes }
    }
git-op-unsaved =
    { $op ->
        [rebase-onto] 变基到 { $name }失败：无法保存 { $files }
        [rebase] 将 { $name } 变基到 { $other }失败：无法保存 { $files }
        [merge] 合并 { $name }失败：无法保存 { $files }
        [cherry-pick] 拣选 { $name }失败：无法保存 { $files }
        [revert] 还原 { $name }失败：无法保存 { $files }
        [reset] 重置 ({ $name }) 到 { $other }失败：无法保存 { $files }
        [drop] 丢弃 { $name }失败：无法保存 { $files }
       *[other] { $name }失败：无法保存 { $files }
    }
