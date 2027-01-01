### 已配对设备和远程访问小组件（SPEC-0369）。
### needs native review

devices-days = { $n } 天前
devices-access =
    { $n ->
        [0] 远程访问：等待中
       *[other] 远程访问：已连接 { $n } 台设备
    }
