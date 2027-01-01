### 性能分析器工具窗口、附加到进程以及行旁的耗时（SPEC-0120）。
### needs native review

profiler-title = 性能分析器
profiler-tab-call-tree = 调用树
profiler-tab-hot-spots = 热点
profiler-tab-flame = 火焰图
profiler-tab-timeline = 时间线
profiler-tab-events = 事件
profiler-tab-types = 事件类型
profiler-ms = { $ms } ms
profiler-lane = { $thread }  { $from }–{ $to }  CPU { $cpu }  等待 { $waited }
profiler-event-type = 类型  { $name }
profiler-stack = 堆栈
profiler-peak = JVM 最高 { $jvm } · 整机 { $machine }
profiler-no-cpu = 未记录 CPU 负载
profiler-thread = 线程 { $name }
profiler-busy = 正在分析 { $name }…
profiler-none = 尚无分析结果：请选择运行配置并选择分析
profiler-samples = { $count } 个样本
profiler-measured = 测得 { $amount }
profiler-held = 占用 { $amount }
profiler-of-allocations = · 内存分配
profiler-of-total-time = · 总时间
profiler-dropped =
    { $n ->
       *[other] · 另有 { $n } 个事件未保留
    }
profiler-self = 自身 { $time }
profiler-total = 总计 { $time }
profiler-gc-pauses =
    { $n ->
       *[other] GC  { $span } 内暂停 { $n } 次
    }
profiler-attach-head = 附加到运行中的进程：键入其命令或 PID 的一部分
profiler-filter = 过滤：{ $filter }
profiler-cpu-time = CPU 时间
profiler-total-time = 总时间
profiler-allocations = 内存分配
profiler-help-picker = 键入以过滤 · Enter 附加 (CPU) · ⌥Enter 堆快照 · Escape 关闭
profiler-help-hot-memory = 按函数自身分配的字节排列 · Enter 源码 · Tab 下一视图 · F5 重新分析
profiler-help-flame-memory = 宽度 = 占用字节的比例，顶层调用在下 · 双击打开源码
profiler-help-tree = ↑↓ 选择 · → 展开 · ← 折叠 · Enter 源码 · P 仅项目代码 · Tab 下一视图 · F5 重新分析
profiler-help-hot = 按函数自身耗时排列 · Enter 源码 · P 仅项目代码 · Tab 下一视图 · F5 重新分析
profiler-help-flame = 宽度 = 占运行的比例，顶层调用在下 · 单击选择，双击打开源码
profiler-help-timeline = 运行期间的线程：存活、运行、等待；上方为 CPU 和 GC · ↑↓ 选择 · Enter 显示其调用 · = − 缩放 · ←→ 移动 · 0 全部 · T CPU/总时间
profiler-help-types = 按类别列出记录中的所有事件类型及数量 · Enter 列出其事件和属性
profiler-help-events = 按开始时间排列事件，属性在下方 · ↑↓ 选择 · Enter 源码 · 5 这些事件 · 6 所有事件类型
profiler-properties = 事件属性
profiler-only-project = 仅项目代码
profiler-close-profile = 关闭分析结果
profiler-end-limit = · 到达时间上限时结束
profiler-end-unknown = · 退出码未知
profiler-end-code = · 退出码 { $code }
profiler-end-signal = · 被信号终止

profiler-not-in-workspace = { $file } 不在工作区中
profiler-cannot-list = 无法列出进程：{ $error }
profiler-already = 已在记录分析结果
profiler-process = 进程 { $pid }
profiler-attached-title = { $name }（已附加）
profiler-attached = 已附加到 { $pid }
profiler-attach-failed = 附加到 { $pid } 失败：{ $error }
profiler-done = 已分析 { $name }：{ $ms } ms
profiler-failed = 分析 { $name } 失败：{ $error }
profiler-not-in-profile = { $name } 不在所显示的分析结果中
profiler-line = 第 { $line } 行：占运行的 { $share }（{ $total }），自身 { $own_share }（{ $own }），位于 { $where }
