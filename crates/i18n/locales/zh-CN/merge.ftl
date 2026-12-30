### 合并视图（SPEC-0101）。
### needs native review

merge-title = 合并冲突
merge-result = 结果

merge-yours-branch = 您的（{ $branch }）
merge-yours-rebased = 您的（变基中）
merge-yours-head = 您的（HEAD）
merge-theirs = 对方的
merge-theirs-rebase = 对方的（变基目标）

merge-resolve-simple = 解决简单冲突
merge-accept-left = 接受左侧
merge-accept-right = 接受右侧
merge-take-left = 采用区域 { $n } 的左侧
merge-take-right = 采用区域 { $n } 的右侧
merge-ignore-left = 忽略区域 { $n } 的左侧
merge-ignore-right = 忽略区域 { $n } 的右侧

merge-no-simple = 没有简单冲突
merge-simple-resolved =
    { $n ->
       *[other] 已解决 { $n } 个简单冲突
    }
merge-no-next = 后面没有更改了
merge-no-previous = 前面没有更改了
merge-still-open =
    { $n ->
       *[other] 还有 { $n } 个冲突未解决
    }
merge-take-first = 请先采用一侧或编辑结果
merge-all-resolved = 所有冲突均已解决
merge-open-of = { $all } 个冲突中还有 { $open } 个未解决
merge-changes =
    { $n ->
       *[other] { $n } 处更改
    }
merge-changes-ignored =
    { $n ->
       *[other] { $n } 处更改（已忽略 { $ignored } 处）
    }

merge-ask-close =
    { $n ->
       *[other] { $n } 个文件中的选择或编辑尚未应用。关闭并放弃它们？
    }
merge-ask-close-yes = 放弃并关闭 (D)
merge-ask-markers = 结果中仍有冲突标记（<<<<<<<、=======、>>>>>>>）。仍要按原样应用吗？
merge-ask-markers-yes = 仍然应用 (A)
merge-ask-no = 继续解决
