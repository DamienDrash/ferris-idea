### 工作台的较小视图
### needs native review

e4-bookmark-mnemonic-taken = 助记符 { $mnemonic } 已从 { $file }:{ $line } 处的书签移走
e4-bundle-title = 资源包“{ $name }”
e4-bundle-new-key = 新键：输入后按 Enter
e4-bundle-key-exists = `{ $key }` 已存在
e4-bundle-missing = 缺失
e4-bundle-keys = Enter 保存 · ⌘N 新建键 · Delete 删除键 · Esc 关闭
e4-token-no-handle = `{ $handle }` 不是保险库句柄（vlt_…）
e4-token-tab = 登录令牌（私密）
e4-clip-title-copy = 将 { $name } 复制到 { $folder }
e4-clip-title-move = 将 { $name } 移动到 { $folder }
e4-preview-javadoc = 预览：QuickJavaDoc
e4-preview-toggle = 按 { $key } 切换预览
e4-search-for = 搜索：{ $query }
e4-nothing-matches = 没有匹配项
e4-planning = 正在规划…
e4-before = 之前
e4-after = 之后
e4-rename-code-usage = 代码用法
e4-rename-comment = 注释或字符串
e4-rename-text = 文本
e4-rename-title = 将“{ $old }”重命名为“{ $new }”
e4-rename-keys = 空格键纳入或排除 · Enter 重命名（Do Refactor）· Esc 取消

e4-clip-copied-one = 已复制 { $name }：粘贴到文件夹即复制
e4-clip-cut-one = 已剪切 { $name }：粘贴到文件夹即移动
e4-clip-copied-many =
    { $n ->
       *[other] 已复制 { $n } 项：粘贴到文件夹即复制
    }
e4-clip-cut-many =
    { $n ->
       *[other] 已剪切 { $n } 项：粘贴到文件夹即移动
    }
e4-clip-pasted-copy =
    { $n ->
       *[other] 已将 { $n } 项复制到 { $folder }
    }
e4-clip-pasted-move =
    { $n ->
       *[other] 已将 { $n } 项移动到 { $folder }
    }
e4-rename-file-usages =
    { $n ->
       *[other] { $n } 处用法，{ $reason }
    }
e4-rename-summary = 将重命名 { $files } 个文件中的 { $usages } 处代码用法；注释、字符串和文本文件中的 { $texts } 处匹配包含 { $chosen } 处
e4-rename-summary-outside = 将重命名 { $files } 个文件中的 { $usages } 处代码用法；注释、字符串和文本文件中的 { $texts } 处匹配包含 { $chosen } 处；项目自身源码之外的 { $outsidetotal } 个文件包含 { $outside } 个
e4-searching-usages = 正在搜索 { $symbol } 的用法… { $seconds } 秒
e4-find-window = 查找
e4-usages-of = { $symbol } 的用法（{ $count }）
e4-window-minimize = 最小化
e4-window-maximize = 最大化
e4-window-restore = 还原
e4-window-close = 关闭
e4-settings-not-saved = 设置未保存：{ $why }
e4-compare-branch = 与分支比较
e4-rolled-back = 已回滚 { $what }
e4-copied-head = 已复制 { $what } 的 HEAD 文本
e4-not-in-repo = 该文件不在 Git 仓库中
e4-no-committed = 该文件没有已提交的版本
e4-committed-one = 已将 { $name } 的 1 处更改提交为 { $commit }
e4-no-changes = 此文件没有更改
e4-no-change-after = 光标之后没有更改
e4-no-change-before = 光标之前没有更改
e4-open-file-first = 请先打开一个文件
e4-path-not-in-repo = { $path } 不在 Git 仓库中
e4-not-tracked = Git 未跟踪 { $path }
e4-no-branches = 没有可比较的分支
e4-bar-rollback = ↶ 回滚
e4-bar-diff = 显示差异
e4-bar-copy = 复制
e4-bar-of = 第 { $index } 个，共 { $total } 个
e4-bar-commit = 提交
e4-device-started = { $who } 启动了 { $name }
e4-device-cannot-show = 无法显示 { $title }：{ $why }
e4-device-reconnecting = 正在重新连接
e4-device-terminal = 终端（{ $who }）
e4-device-terminal-opened = { $who } 打开了一个终端
e4-goto-no-file = 无法打开 { $place }：文件不存在。
e4-goto-looking =
    正在查找{ $kind ->
        [type] 类型声明
        [impl] 实现
       *[decl] 声明
    }…
e4-goto-no-answer = 语言服务器没有应答：{ $why }
e4-goto-library = 来自 { $archive } 的库源码：只读，不做检查，构建不使用
e4-goto-not-downloaded =
    { $kind ->
        [type] 类型声明
        [impl] 实现
       *[decl] 声明
    }位于库类 { $class } 中；尚未下载其源码（构建工具窗口中的 Download Sources）
e4-goto-none =
    找不到可转到的{ $kind ->
        [type] 类型声明
        [impl] 实现
       *[decl] 声明
    }。
e4-no-notifications = 没有通知
e4-notifications = 通知
e4-editor-no-file = 编辑器中没有文件
e4-not-renamed = 未重命名：保留“{ $old }”。要继续使用“{ $new }”，请再次重命名。
e4-cloned = 已克隆 { $name }
e4-file-not-there = { $file } 不存在
e4-search-everywhere = 随处搜索
e4-settings-menu = 设置
e4-more-actions = 更多操作
