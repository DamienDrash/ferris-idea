### 提交工具窗口中的变更列表（SPEC-0335）。
### needs native review

changelists-new = 新建变更列表…
changelists-edit = 编辑变更列表…
changelists-set-active = 设为活动变更列表
changelists-delete = 删除变更列表
changelists-move = 移至其他变更列表…

changelists-ask-new = 新建变更列表
changelists-ask-edit = 编辑变更列表“{ $list }”
changelists-ask-delete =
    { $n ->
       *[other] 删除变更列表“{ $list }”？其中的 { $n } 个文件将移至活动变更列表。
    }
changelists-ask-delete-active-empty = 删除活动变更列表“{ $list }”？请选择要设为活动的变更列表：
changelists-ask-delete-active =
    { $n ->
       *[other] 删除活动变更列表“{ $list }”？请选择接收其 { $n } 个文件的变更列表；它将成为活动列表：
    }
changelists-ask-move =
    { $n ->
       *[other] 将 { $n } 个文件移至变更列表：
    }
changelists-create = 创建
changelists-move-files = 移动
changelists-is-new = 新
changelists-make-active = 设为活动
changelists-files =
    { $n ->
       *[other] { $n } 个文件
    }

changelists-name-blank = 变更列表需要名称
changelists-name-long = 变更列表的名称最多 { $max } 个字符
changelists-name-control = 变更列表的名称不能包含控制字符
changelists-name-taken = 名为“{ $list }”的变更列表已存在
changelists-unknown = 没有名为“{ $list }”的变更列表
changelists-too-many = 一个项目最多有 { $max } 个变更列表
changelists-needs-active = 删除活动变更列表时，需要指定新的活动列表
changelists-same-list = 要删除的变更列表不能成为活动列表
