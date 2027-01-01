### 工单：Scrum、甘特图和艾森豪威尔面板
### needs native review

tickets-plan-name = 名称
tickets-plan-start = 开始
tickets-plan-end = 结束
tickets-plan-goal = 目标
tickets-plan-not-date = `{ $field }` 应为 YYYY-MM-DD 格式的日期，而不是 `{ $text }`
tickets-plan-into = 安排到 { $name }
tickets-plan-from = 来自 { $name }
tickets-plan-unestimated-count = { $points }，{ $count } 个未估算
tickets-plan-group-todo = 待办
tickets-plan-group-progress = 进行中
tickets-plan-group-done = 已完成
tickets-plan-backlog = 待办列表
tickets-plan-backlog-head = 待办列表  { $rest }
tickets-plan-new = 新建迭代
tickets-plan-edit = 编辑迭代
tickets-plan-ended = 已结束
tickets-plan-days-left = 还剩 { $count } 天
tickets-plan-burndown-day = { $day }：剩余 { $remaining }，完成 { $done }，范围 { $scope }，理想 { $ideal }
tickets-plan-burnup-day = { $day }：完成 { $done }，范围 { $scope }
tickets-plan-burndown = 燃尽图
tickets-plan-burnup = 燃起图
tickets-plan-unestimated = 未估算，按 0 计：{ $keys }
tickets-plan-unverified = { $count } 个因状态未经验证而未计入
tickets-plan-no-iteration = 尚无迭代：“新建迭代”可安排一个。
tickets-plan-no-data = 数据不足
tickets-plan-mean =
    { $unit ->
        [hours] { $mean } 小时，最近三次的平均值
       *[points] { $mean } 点，最近三次的平均值
    }
tickets-plan-velocity-row = { $iteration }：结束于 { $end }，完成 { $done }
tickets-plan-velocity-mean = 速度 { $mean }
tickets-plan-velocity = 速度：{ $mean }
tickets-plan-iteration = 迭代
tickets-plan-milestone = { $key } { $title }，里程碑日期 { $date }
tickets-plan-bar = { $key } { $title }，从 { $from } 到 { $to }
tickets-plan-late = 延迟 { $count } 天
tickets-plan-slack = 浮动时间 { $count } 天
tickets-plan-after = 在 { $keys } 之后
tickets-plan-no-path = 没有关键路径
tickets-plan-path = 关键路径：{ $path }
tickets-plan-finish = 完成日期 { $date }
tickets-plan-cycle = 未排期，存在循环依赖：{ $path }
tickets-plan-gantt = 甘特图
tickets-plan-due = 截止 { $date }
tickets-plan-matrix-rule = 重要：优先级为高或紧急关键。紧急：已标记为紧急，或在 { $count } 天内到期。
tickets-plan-eisenhower = 艾森豪威尔矩阵
tickets-plan-edit-title = 编辑迭代
tickets-plan-new-title = 新建迭代
tickets-plan-save = 保存
tickets-plan-cancel = 取消
tickets-plan-do-now = 立即处理
tickets-plan-plan = 安排计划
tickets-plan-hand-off = 委派他人
tickets-plan-later = 稍后处理
