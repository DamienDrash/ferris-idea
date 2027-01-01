### 在文件中查找和替换
### needs native review

e4-find-in = 范围
e4-find-project = 项目
e4-find-directory = 目录
e4-find-open-files = 打开的文件
e4-find-folder-hint = 相对于项目的文件夹
e4-find-libraries = 库和忽略的文件
e4-find-title-replace = 在文件中替换
e4-find-title = 在文件中查找
e4-find-label = 查找
e4-find-hint = 要在项目所有文件中查找的文本
e4-find-case = 区分大小写
e4-find-words = 单词
e4-find-regex = 正则表达式
e4-find-mask-hint = 文件，例如 *.cpp
e4-find-replace = 替换
e4-find-replace-all = 全部替换
e4-find-replacement-hint = 替换文本
e4-find-replace-note = “替换”更改所选匹配项，“全部替换”更改所有匹配项。打开的文件在编辑器中更改（未保存，可用 ⌘Z 撤销），关闭的文件直接写入磁盘。
e4-find-type = 输入要查找的内容；匹配项按文件分组显示在此处。Tab 在字段间移动，↑↓ 和 Enter 打开匹配项。
e4-find-no-matches = 项目中没有匹配项
e4-find-matches = { $matches }{ $plus } 处匹配
e4-find-summary =
    { $files ->
        [one] { $files } 个文件中有 { $found }
       *[other] { $files } 个文件中有 { $found }
    }
e4-find-left =
    { $n ->
        [one] { $n } 个文件
       *[other] { $n } 个文件
    }未更改：不是项目自身的源码
e4-find-left-why =
    { $n ->
        [one] { $n } 个文件
       *[other] { $n } 个文件
    }未更改：不是项目自身的源码（{ $why }）
e4-own-outside = 位于项目文件夹之外
e4-own-link = 位于符号链接之后
e4-own-vcs = 版本控制数据
e4-own-ide = IDE 数据
e4-own-venv = 位于虚拟环境中
e4-own-deps = 位于已安装的依赖中
e4-own-build = 构建输出
e4-own-excluded = 位于项目排除的文件夹中
e4-own-ignored = 被 .gitignore 忽略
