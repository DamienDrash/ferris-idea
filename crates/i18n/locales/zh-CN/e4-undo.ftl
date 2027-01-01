### 文件操作：名称、撤销被拒绝的原因，以及编码
### needs native review

e4-step-one =
    { $kind ->
        [new-folder] 新建文件夹 { $name }
        [new-file] 新建文件 { $name }
        [rename] 重命名 { $name }
        [move] 移动 { $name }
        [copy] 复制 { $name }
       *[other] 删除 { $name }
    }
e4-step-many =
    { $kind ->
        [new-folder] 新建文件夹 { $n } 项
        [new-file] 新建文件 { $n } 项
        [rename] 重命名 { $n } 项
        [move] 移动 { $n } 项
        [copy] 复制 { $n } 项
       *[other] 删除 { $n } 项
    }
e4-step-rename = 将 { $old } 重命名为 { $name }
e4-step-move = 将 { $name } 移动到 { $dir }
e4-step-move-root = 将 { $name } 移动到项目文件夹
e4-undo-changed = { $path } 在操作之后已更改；未做任何改动
e4-undo-exists = { $path } 已存在；未做任何改动
e4-undo-gone = { $path } 已不存在；未做任何改动
e4-undo-store-changed = { $path } 的保留副本在撤销存储中已被更改；未做任何改动
e4-undo-store-gone = 撤销存储中已没有 { $path } 的保留副本
e4-undo-no-store = 撤销存储（{ $dir }）不是项目内的文件夹
e4-enc-marked = 其字节以 { $charset } 的字节顺序标记开头
e4-enc-needs-mark = { $charset } 需要字节顺序标记，而该文件没有
e4-enc-not-valid = 其字节不是有效的 { $charset }
e4-enc-no-mark = { $charset } 没有字节顺序标记
e4-enc-always-mark = { $charset } 始终带有字节顺序标记
e4-enc-has-mark = 该文件已有字节顺序标记
e4-enc-lacks-mark = 该文件没有字节顺序标记
