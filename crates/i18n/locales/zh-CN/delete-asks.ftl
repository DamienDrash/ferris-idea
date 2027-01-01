### 删除文件前的询问（SPEC-0275 行为 6 和 25）。
### needs native review

delete-asks-title = 删除
delete-asks-cancel = 取消
delete-asks-kept = 已删除的文件会保留在本地历史记录中。
delete-asks-file = 删除文件“{ $name }”？
delete-asks-empty-folder = 删除空文件夹“{ $name }”？
delete-asks-folder = 删除文件夹“{ $name }”以及其中的 { $files } 个文件和 { $dirs } 个文件夹？
delete-asks-items = 删除 { $n } 个项目：{ $files } 个文件和 { $dirs } 个文件夹？
delete-asks-anyway = 仍然删除
delete-asks-usages =
    { $n ->
       *[other] 安全删除 { $name }：{ $n } 处用法
    }
delete-asks-occurrences =
    { $n ->
       *[other] 安全删除 { $name }：{ $n } 处文本匹配项
    }
delete-asks-mentions =
    { $n ->
       *[other] 安全删除 { $name }：{ $n } 处提及
    }
