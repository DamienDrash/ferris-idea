### Git 日志：筛选器、列表、详细信息、提交菜单（SPEC-0086）。
### needs native review

git-log-filter-text = 文本或哈希值
git-log-filter-branch = 分支
git-log-filter-user = 用户
git-log-filter-date = 日期
git-log-filter-paths = 路径
git-log-filter-set = { $filter }：{ $choice }
git-log-filter-by-branch = 按分支筛选
git-log-filter-by-user = 按用户筛选
git-log-filter-by-date = 按日期筛选
git-log-filter-by-paths = 按路径筛选
git-log-filter-change = 点击可更改；× 移除此筛选器
git-log-filter-many-paths = { $n } 个路径
git-log-filter-all = 全部
git-log-filter-day = 最近 24 小时
git-log-filter-week = 最近 7 天
git-log-filter-month = 最近 30 天
git-log-filter-year = 最近 365 天
git-log-filter-add-path = 添加 { $path }
git-log-filter-remove-path = 移除 { $path }
git-log-filter-clear = 清除
git-log-filter-type-path = 输入路径，按 Enter 添加
git-log-filter-narrow = 键入以缩小范围

git-log-loading = 正在加载…
git-log-filtering = 正在筛选…
git-log-bad-regex = 正则表达式无效：{ $error }
git-log-none-match = 没有符合筛选条件的提交
git-log-none = 没有提交
git-log-today = 今天 { $clock }
git-log-yesterday = 昨天 { $clock }

git-log-select = 选择一个提交以查看其更改和详细信息
git-log-written = { $commit } { $author } <{ $email }>，{ $date }
git-log-committed-by = 提交者：{ $name }
git-log-parents = 父提交：{ $parents }

git-log-new-branch-from = 从 { $start } 新建分支
git-log-filter-branches = 筛选分支
git-log-current = HEAD（当前分支）

git-log-do-copy-revision = 复制修订号
git-log-do-copy-patch = 复制为补丁
git-log-do-cherry-pick = 拣选
git-log-do-checkout = 签出修订版本
git-log-do-show-repository = 显示此修订版本的仓库
git-log-do-compare-local = 与本地版本比较
git-log-do-show-diff = 显示差异
git-log-do-revert = 还原提交（revert）
git-log-do-undo = 撤消提交
git-log-do-edit-message = 编辑提交消息…
git-log-do-fixup = Fixup…
git-log-do-squash = 压缩到此提交…
git-log-do-rebase-from-here = 从此处开始交互式变基…
git-log-do-push-up-to = 推送到此处为止…
git-log-do-new-branch = 新建分支…
git-log-do-new-tag = 新建标签…
git-log-do-go-to-child = 转到子提交
git-log-do-go-to-parent = 转到父提交
git-log-branch = 分支“{ $branch }”
git-log-checkout = 签出
git-log-checkout-at = 在 { $commit } 处签出
git-log-revision = 修订版本“{ $commit }”

git-log-why-not-on-branch = 该提交不在当前分支上
git-log-why-pushed = 该提交已推送；改写它会更改已发布的历史记录
git-log-why-merges-after = 分支上其后有合并提交；交互式变基只保留线性历史记录
git-log-why-merge = 这是一个合并提交
git-log-why-root = 第一个提交没有父提交
git-log-why-already-there = 该提交已在当前分支上
git-log-why-no-branch-to-reset = HEAD 处于分离状态：没有可重置的分支
git-log-why-already-here = 当前分支已指向此提交
git-log-why-only-latest = 只能撤消当前分支的最新提交
git-log-why-pushed-revert = 该提交已推送；请改为还原（revert）
git-log-why-no-branch-to-push = HEAD 处于分离状态：没有可推送的分支
git-log-why-pushed-already = 该提交已推送
git-log-why-no-child = 列表中没有它的子提交

git-log-rename = 重命名 { $branch }
git-log-new-branch-at = 在 { $commit } 处新建分支
git-log-new-tag-at = 在 { $commit } 处新建标签
git-log-branch-name = 分支名称
git-log-tag-name = 标签名称
git-log-name-keys = Enter 创建 · Escape 返回
git-log-bad-branch = “{ $name }”不是有效的分支名称
git-log-bad-tag = “{ $name }”不是有效的标签名称
git-log-branch-exists = 分支 { $name } 已存在
git-log-tag-exists = 标签 { $name } 已存在

## 屏幕阅读器读出的内容
git-log-commits = 提交
git-log-files = 更改的文件
git-log-details = 提交详情
git-log-remove-this = 移除：{ $filter }
git-log-file-added = 已添加
git-log-file-deleted = 已删除
git-log-file-modified = 已修改
git-log-file-renamed = 已重命名
git-log-file-type = 类型已更改
git-log-file-conflict = 有冲突
