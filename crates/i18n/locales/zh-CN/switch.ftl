### 在另一台计算机上的项目中切换分支（SPEC-0068 行为 36）。
### needs native review

switch-running = 正在切换到 { $branch }…
switch-not-shown = 未显示：{ $file } 位于项目之外

switch-rebase-question = 未变基：{ $files } 在此处有更改，变基“{ $branch }”之前必须先将其搁置
switch-rebase-aside = 搁置我的更改，变基，再恢复

switch-act-question = 未执行 { $act ->
    [drop] 删除提交
   *[other] { $act }
}：{ $files } 在此处有更改，必须先将其搁置
switch-act-aside = 搁置我的更改，执行 { $act ->
    [drop] 删除提交
   *[other] { $act }
}，再恢复
