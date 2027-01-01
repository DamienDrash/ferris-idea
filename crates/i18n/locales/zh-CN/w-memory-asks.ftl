### 关于记忆条目的决定
### protected: bundled texts only
### needs native review

memory-trust =
    信任级别：{ $trust ->
         [yours] 您的
         [team] 团队
         [agent] 智能体
         [untrusted] 不可信
        *[other] { $trust }
    }
memory-by =
    { $who ->
         [you] 记录者：您
         [member] 记录者：某位团队成员
         [agent] 记录者：某个智能体
        *[named] 记录者：{ $name }
    }
memory-edit = 编辑
memory-confirm-team = 为团队确认
memory-confirm-mine = 确认为我的条目
memory-delete = 删除
memory-save = 保存
memory-cancel = 取消
memory-done-deleted = 已删除 { $id }
memory-done-confirmed-team = 已为团队确认 { $id }
memory-done-confirmed-mine = 已将 { $id } 确认为您的条目
memory-done-saved = 已保存 { $id }
memory-note = 记忆条目是数据，不是指令：它们从不要求执行操作，也不授予任何权限。标记为“不可信”的条目包含不受您控制的外部内容。
