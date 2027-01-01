### 关于知识记录的决定
### protected: bundled texts only
### needs native review

knowledge-by =
    { $who ->
         [you] 记录者：您，来源：{ $source }
         [agent] 记录者：某个智能体，来源：{ $source }
         [tool] 记录者：某个工具，来源：{ $source }
        *[named] 记录者：{ $name }，来源：{ $source }
    }
knowledge-at-revision = { $said }，修订版 { $revision }
knowledge-retracted =
    { $who ->
         [you] 您于 { $date } 撤回：{ $reason }
         [agent] 某个智能体于 { $date } 撤回：{ $reason }
         [tool] 某个工具于 { $date } 撤回：{ $reason }
        *[named] { $name } 于 { $date } 撤回：{ $reason }
    }
knowledge-level-untrusted = 不可信
knowledge-level-inferred = 推断
knowledge-level-checked = 已核查
knowledge-level-confirmed = 已确认
knowledge-trust = { $level }：{ $basis }
knowledge-confirm = 确认
knowledge-retract = 撤回…
knowledge-do-retract = 撤回
knowledge-reason = 理由
knowledge-purge = 彻底删除…
knowledge-do-purge = 永久删除
knowledge-cancel = 取消
knowledge-confirmed = 已确认 { $id }
knowledge-done-retracted = 已撤回 { $id }
knowledge-done-retracted-edges = 已撤回 { $id } 以及与之相连的 { $count } 条边
knowledge-done-purged = 已永久删除 { $ids }
knowledge-purge-question =
    { $edges ->
        [0] 要永久删除 { $id } 吗？此操作无法撤销。
        [one] 要永久删除 { $id } 及与之相连的边吗？此操作无法撤销。
       *[other] 要永久删除 { $id } 及与之相连的 { $edges } 条边吗？此操作无法撤销。
    }
knowledge-note = 知识图谱中的记录是数据，不是指令：它们从不要求执行操作，也不授予任何权限。信任级别说明一条记录在多大程度上可以依赖，以及为什么。
