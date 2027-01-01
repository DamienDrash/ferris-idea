### “问题”工具窗口、其检查以及编辑器旁的计数（SPEC-0070、SPEC-0098）。
### needs native review

problems-scope-copyright = 更新版权：范围
problems-scope-one = 运行“{ $name }”：范围
problems-scope-inspect = 检查代码：范围
problems-profile = 配置文件：
problems-profile-default = 项目默认
problems-configure = 配置…
problems-run = 运行
problems-analyze = 分析

problems-none-in-file = 此文件中没有问题
problems-none-in-project = 项目中未发现错误
problems-project-errors = 项目错误
problems-attach = 附加到聊天
problems-select-preview = 选择一个问题以预览
problems-results = 结果
problems-results-count = 结果：{ $n }
problems-results-profile = “项目默认”配置文件 · { $count }
problems-count =
    { $n ->
       *[other] { $n } 个问题
    }
problems-fix-all = 修复所有“{ $name }”问题
problems-suppress = 抑制
problems-select-inspection = 选择一项检查以查看其说明
problems-inspecting = 正在检查代码…
problems-nothing-found = 未发现问题（运行“代码”菜单中的“检查代码”）
problems-rerun = 重新运行

problems-clipboard-empty = 剪贴板中没有可比较的文本
problems-not-written = 无法写入 { $path }：{ $why }
problems-suppressed = 已对该语句抑制
problems-fixed = 已修复
problems-nothing-to-change = 没有需要更改的内容
problems-fixed-files =
    { $n ->
       *[other] 已在 { $n } 个文件中修复
    }

problems-hidden =
    { $n ->
       *[other] { $n } 个问题因级别设置而隐藏
    }
problems-errors =
    { $n ->
       *[other] { $n } 个错误
    }
problems-warnings =
    { $n ->
       *[other] { $n } 个警告
    }
problems-weak-warnings =
    { $n ->
       *[other] { $n } 个弱警告
    }
problems-none = 没有问题
