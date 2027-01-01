### 撤销文件操作前的询问，以及删除时保留的内容
### needs native review

e4-ask-undo-one =
    { $kind ->
        [new-folder] 要撤销新建文件夹 "{ $name }" 吗？
        [new-file] 要撤销新建文件 "{ $name }" 吗？
        [rename] 要撤销重命名 "{ $name }" 吗？
        [move] 要撤销移动 "{ $name }" 吗？
        [copy] 要撤销复制 "{ $name }" 吗？
       *[other] 要撤销删除 "{ $name }" 吗？
    }
e4-ask-undo-to =
    { $kind ->
        [new-folder] 要撤销将 "{ $old }" 新建文件夹 为 "{ $name }" 的操作吗？
        [new-file] 要撤销将 "{ $old }" 新建文件 为 "{ $name }" 的操作吗？
        [rename] 要撤销将 "{ $old }" 重命名 为 "{ $name }" 的操作吗？
        [move] 要撤销将 "{ $old }" 移动 为 "{ $name }" 的操作吗？
        [copy] 要撤销将 "{ $old }" 复制 为 "{ $name }" 的操作吗？
       *[other] 要撤销将 "{ $old }" 删除 为 "{ $name }" 的操作吗？
    }
e4-ask-undo-many =
    { $kind ->
        [new-folder] 要撤销对 { $n } 项的新建文件夹吗？
        [new-file] 要撤销对 { $n } 项的新建文件吗？
        [rename] 要撤销对 { $n } 项的重命名吗？
        [move] 要撤销对 { $n } 项的移动吗？
        [copy] 要撤销对 { $n } 项的复制吗？
       *[other] 要撤销对 { $n } 项的删除吗？
    }
e4-ask-redo-one =
    { $kind ->
        [new-folder] 要重做新建文件夹 "{ $name }" 吗？
        [new-file] 要重做新建文件 "{ $name }" 吗？
        [rename] 要重做重命名 "{ $name }" 吗？
        [move] 要重做移动 "{ $name }" 吗？
        [copy] 要重做复制 "{ $name }" 吗？
       *[other] 要重做删除 "{ $name }" 吗？
    }
e4-ask-redo-to =
    { $kind ->
        [new-folder] 要重做将 "{ $old }" 新建文件夹 为 "{ $name }" 的操作吗？
        [new-file] 要重做将 "{ $old }" 新建文件 为 "{ $name }" 的操作吗？
        [rename] 要重做将 "{ $old }" 重命名 为 "{ $name }" 的操作吗？
        [move] 要重做将 "{ $old }" 移动 为 "{ $name }" 的操作吗？
        [copy] 要重做将 "{ $old }" 复制 为 "{ $name }" 的操作吗？
       *[other] 要重做将 "{ $old }" 删除 为 "{ $name }" 的操作吗？
    }
e4-ask-redo-many =
    { $kind ->
        [new-folder] 要重做对 { $n } 项的新建文件夹吗？
        [new-file] 要重做对 { $n } 项的新建文件吗？
        [rename] 要重做对 { $n } 项的重命名吗？
        [move] 要重做对 { $n } 项的移动吗？
        [copy] 要重做对 { $n } 项的复制吗？
       *[other] 要重做对 { $n } 项的删除吗？
    }
e4-does-create-undo =
    { $form ->
        [folder] 该文件夹将从项目中移除。
        [file] 该文件将从项目中移除，其标签页关闭。
       *[other] 它们将从项目中移除。
    }
e4-does-copy-undo =
    { $form ->
        [folder] 该文件夹将从项目中移除。
        [file] 该文件将从项目中移除。
       *[other] 它们将从项目中移除。
    }
e4-does-put-back =
    { $form ->
        [folder] 该文件夹将按原样放回。
        [file] 该文件将按原样放回。
       *[other] 它们将按原样放回。
    }
e4-does-rename-undo =
    { $form ->
        [folder] 该文件夹将恢复原名。
        [file] 该文件将恢复原名。
       *[other] 它们将恢复原名。
    }
e4-does-rename-redo =
    { $form ->
        [folder] 该文件夹将再次使用新名称。
        [file] 该文件将再次使用新名称。
       *[other] 它们将再次使用新名称。
    }
e4-does-move-undo =
    { $form ->
        [folder] 该文件夹将回到原位置。
        [file] 该文件将回到原位置。
       *[other] 它们将回到原位置。
    }
e4-does-move-redo =
    { $form ->
        [folder] 该文件夹将再次移动。
        [file] 该文件将再次移动。
       *[other] 它们将再次移动。
    }
e4-does-delete-undo =
    { $form ->
        [folder] 该文件夹连同内容将放回原位置。
        [file] 该文件连同内容将放回原位置。
       *[other] 它们连同内容将放回原位置。
    }
e4-does-delete-redo =
    { $form ->
        [folder] 该文件夹将再次删除，并保留以便撤销。
        [file] 该文件将再次删除，并保留以便撤销。
       *[other] 它们将再次删除，并保留以便撤销。
    }
e4-and-more = 另有 { $n } 项
