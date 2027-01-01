### 状态栏中的更改列表
### needs native review

git-list-none-selected = 请先选择一个更改列表或其中的文件
git-list-none-to-delete = 请先选择要删除的更改列表
git-list-nothing-to-move = 未选择可移动的内容
git-list-no-remote = 远程项目中尚不支持更改列表
git-list-last-stays = 保留最后一个更改列表
git-list-already-active = “{ $list }”是活动更改列表
git-list-created = 已创建更改列表“{ $list }”
git-list-created-active = 已创建更改列表“{ $list }”并设为活动
git-list-renamed = 更改列表“{ $old }”已重命名为“{ $new }”
git-list-renamed-active = 更改列表“{ $old }”已重命名为“{ $new }”并设为活动
git-list-active-now = “{ $list }”现在是活动更改列表
git-list-unchanged = 更改列表“{ $list }”未更改
git-list-deleted = 已删除更改列表“{ $list }”
git-list-deleted-moved =
    { $n ->
       *[other] 已删除更改列表“{ $list }”；{ $n } 个文件已移至“{ $to }”
    }
git-list-replaced = 更改列表“{ $list }”已替换为“{ $other }”：项目至少保留一个更改列表
git-list-nothing-moved = 未移动任何内容：文件已在“{ $to }”中
git-list-moved =
    { $n ->
       *[other] { $n } 个文件已移至“{ $to }”
    }
git-list-moved-new =
    { $n ->
       *[other] { $n } 个文件已移至新的更改列表“{ $to }”
    }
git-list-why-not-a-file = 它不是常规文件或无法读取
git-list-why-too-large = 它大于 { $max } MiB
git-list-why-broken = 其内容不是更改列表的清单
git-list-why-version = 其格式版本为 { $version }，此 Ferris IDEA 读取版本 { $reads }
git-list-unread-kept = 未读取更改列表（{ $file }）：{ $why }。文件保持原样，更改列表无法修改
git-list-unread-replaced = 未读取更改列表（{ $file }）：{ $why }。下一次修改更改列表时将替换该文件
git-list-kept = 无法修改更改列表：{ $file } 保持原样，{ $why }
git-list-not-saved = 更改列表未保存（{ $file }）：{ $why }
