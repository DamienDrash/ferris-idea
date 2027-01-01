### 注解、提交历史、数据库结果与传输
### needs native review

git-run-not-started = 未启动：{ $name }
git-run-no-settings = 没有设置文件夹
git-bad-regex = 正则表达式无效：{ $why }
git-blame-not-committed = 未提交
git-blame-no-editor = 请打开文件以进行注解
git-blame-uncommitted = 尚未提交
git-blame-changed = 此行自上次提交后已更改。
git-blame-click = 点击可在 Git 日志中显示该提交
git-blame-no-repository = 无法注解：{ $file } 不在 Git 仓库中
git-blame-untracked = 无法注解：{ $file } 未被 Git 跟踪
git-blame-no-version = 无法注解：{ $file } 尚无已提交的版本
git-blame-failed = 无法注解 { $file }：{ $why }
git-history-empty = 此项目的历史记录中还没有提交信息
git-history-no-remote = 远程项目中尚不支持提交信息历史
git-history-unread = 未读取提交信息历史（{ $file }）：{ $why }。下一次提交时将从空白开始
git-history-not-saved = 提交信息未添加到历史记录（{ $file }）：{ $why }
git-db-copy-failed-at = 复制在第 { $n } 条语句处失败：{ $why }（{ $statement }）
git-db-copy-failed = 复制失败：{ $why }
git-db-copied = 表已复制
git-db-copied-rows =
    { $n ->
       *[other] 表已复制：{ $n } 行
    }
git-db-plan =
    { $n ->
       *[other] { $first } 的执行计划：{ $n } 个步骤
    }
git-db-plan-failed = { $first } 的执行计划：{ $why }
git-db-compared = 已比较 `{ $source }` 与 `{ $target }`：{ $differences } 处差异，{ $statements } 条语句
git-db-compared-left = 已比较 `{ $source }` 与 `{ $target }`：{ $differences } 处差异，{ $statements } 条语句，省略了 { $left } 条破坏性语句
git-db-next-transaction = 无法开始下一个事务：{ $why }
git-db-committed =
    { $n ->
       *[other] 已提交 { $n } 处更改
    }
git-db-change-failed = 第 { $n } 处更改失败，未做任何更改：{ $why }
git-db-nothing-changed = 未做任何更改：{ $why }
git-db-exported = 已将 `{ $name }` 导出到 { $path }
git-db-exported-with = 已将 `{ $name }` 导出到 { $path }，附带 { $file }
git-db-exported-left = 已将 `{ $name }` 导出到 { $path }；省略了：{ $left }
git-db-exported-both = 已将 `{ $name }` 导出到 { $path }，附带 { $file }；省略了：{ $left }
