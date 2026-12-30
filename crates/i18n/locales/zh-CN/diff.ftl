### 差异查看器：标题栏、两侧的名称和设置（SPEC-0084）。
### needs native review

diff-previous = 上一处差异
diff-next = 下一处差异
diff-count = 差异数
diff-none = 没有差异
diff-some =
    { $n ->
       *[other] { $n } 处差异
    }
diff-side-by-side = 并排
diff-unified = 统一
diff-keys = F7 / ⇧F7 下一处 / 上一处 · U 视图 · Esc 关闭
diff-back = 返回请求

diff-working-copy = 工作副本
diff-current = 当前
diff-before = { $time } 之前
diff-stash-base = 基准
diff-stash = 储藏
diff-stash-title =
    { $n ->
       *[other] { $stash }：{ $message } — { $n } 个文件
    }
diff-clipboard = 剪贴板
diff-selection = { $name }（选定内容）
diff-versus = { $left } 与 { $right }
diff-with-worktree = { $revision } 与工作树之间的差异

diff-turn-of-file = { $path } — 第 { $turn } 轮
diff-turn =
    { $n ->
       *[other] 第 { $turn } 轮 — { $n } 个文件
    }
diff-turn-before = 第 { $turn } 轮之前
diff-turn-after = 第 { $turn } 轮之后
diff-turn-by = 由 { $name } 在第 { $turn } 轮更改
diff-turn-no-text = （二进制或未记录）

diff-settings = 差异设置
diff-settings-side-by-side = 并排查看器
diff-settings-unified = 统一查看器
