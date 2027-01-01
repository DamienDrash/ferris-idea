### protected: bundled texts only
### needs native review

## $name is the name the person gave the language, $base the bundled language's own name
own-lang-mark = { $name } · 您的
own-lang-menu = 正在使用您的语言“{ $name }”：切换到{ $base }
own-lang-left = 窗口已恢复为{ $base }。您的语言“{ $name }”已保留，可在“设置 › 外观 › 语言”中选择
own-lang-left-unsaved = 窗口在您关闭之前使用{ $base }，但无法保存此更改：{ $why }
own-lang-not-used = 未使用您的语言“{ $name }”：{ $why }
own-lang-started-bundled = 已使用 --bundled-language 启动：下次启动前不会读取您自己的语言
own-lang-key-taken = { $keys } 始终用于返回 Ferris IDEA 自带的语言，不能分配给其他操作

## Why it is not used: the folder and the file
own-lang-store-link = 其文件或文件夹的位置是一个链接
own-lang-store-rights = 其文件或文件夹属于其他用户，或其他用户可以读取或更改
own-lang-store-too-large = 文件大于 2 MiB
own-lang-store-changed = 它在 Ferris IDEA 之外被更改
own-lang-store-too-many = 已有 { $max } 种自己的语言
own-lang-store-missing = 其文件不存在
own-lang-store-io = 无法读取或写入文件：{ $why }

## What is wrong in the file
own-lang-file-utf8 = 第 { $line } 行：文件不是 UTF-8
own-lang-file-character = 第 { $line } 行：不允许字符 { $code }，因为它不可见
own-lang-file-deep = 第 { $line } 行：括号嵌套过深
own-lang-file-syntax = 第 { $line } 行：这不是 Fluent
own-lang-file-many = 文件中的文本超过 { $max } 条
own-lang-file-twice = 第 { $line } 行：{ $id } 出现两次
own-lang-file-slow = 检查文件用时过长

## What is wrong with the lines it begins with
own-lang-head-none = 第一行不是“### ferris-idea: language”
own-lang-head-missing = 文件开头缺少“{ $key }”行
own-lang-head-twice = 文件开头的“{ $key }”行出现两次
own-lang-head-format = 此版本不支持格式“{ $value }”
own-lang-head-tag = “{ $value }”不是语言标记
own-lang-head-name = 名称必须有 1 到 { $max } 个可见字符
own-lang-question = 此问题始终以 Ferris IDEA 自己的文字显示。
