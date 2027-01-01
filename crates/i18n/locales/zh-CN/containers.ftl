### 容器工具窗口（SPEC-0119）：列表、菜单、字段。
### needs native review

containers-docker-reading = Docker — 正在读取…
containers-kubernetes-reading = Kubernetes — 正在读取…
containers-reading = 正在读取…
containers-warning = 警告：{ $warning }
containers-containers = 容器 ({ $n })
containers-images = 镜像 ({ $n })
containers-networks = 网络 ({ $n })
containers-volumes = 卷 ({ $n })
containers-forwards = 端口转发 ({ $n })
containers-namespace-empty = 此命名空间中没有工作负载或服务
containers-kube-workloads = 工作负载
containers-kube-network = 网络
containers-kube-configuration = 配置
containers-kube-storage = 存储
containers-kube-crds = 自定义资源
containers-kube-events = 事件
containers-kube-count = { $section } ({ $n })

containers-network = 网络 { $name }
containers-built-in = 内置
containers-no-containers = 没有容器
containers-count =
    { $n ->
       *[other] { $n } 个容器
    }
containers-volume = 卷 { $name } { $driver }
containers-volume-used = 卷 { $name } { $driver }，使用者：{ $containers }
containers-group = Compose：{ $name }（{ $folder }，只读）
containers-group-elsewhere = 其他文件夹
containers-engine = 引擎 { $name } { $address }
containers-forward-ended = 已结束：{ $why }
containers-not-created = 未创建
containers-some-running = { $running }/{ $all } 正在运行
containers-age-minutes = { $n } 分钟
containers-age-hours = { $n } 小时
containers-age-days =
    { $n ->
       *[other] { $n } 天
    }
containers-age-years =
    { $n ->
       *[other] { $n } 年
    }

containers-keys = Enter 日志 · i 详细信息 · t 进程 · b 文件 · z 暂停 · y YAML · k 描述 · ← → 折叠 · ⇧F10 菜单 · Tab 窗格 · p 拉取 · e Shell · o 打开 · f 转发 · s 启动 · x 停止 · r 重启 · 按两次 Delete 移除或清理 · u/d/+ Compose · c 上下文 · n 命名空间 · F5 刷新
containers-pane-keys-logs = Tab 在此使用按键 · ↑ 暂停 · End 跟随 · / 搜索 · ⌥C ⌥W ⌥X ⌥L · Enter 下一个匹配项 · p 以前的运行
containers-pane-keys-details = Tab 在此使用按键 · / 搜索 · ⌥C ⌥W ⌥X ⌥L · j 检查 JSON · o 打开端口
containers-pane-keys = Tab 在此使用按键 · / 搜索 · ⌥C ⌥W ⌥X ⌥L · Enter 下一个匹配项
containers-logs = 日志
containers-details = 详细信息
containers-pull-name = 拉取镜像
containers-pull = 拉取镜像：
containers-pull-keys = Enter 拉取 · Esc 取消
containers-scale = 将 { $service } 扩缩到：
containers-scale-keys = Enter 扩缩 · Esc 取消
containers-save = 将日志保存到：
containers-save-keys = Enter 保存 · Esc 取消

containers-do-logs = 日志 (Enter)
containers-do-details = 详细信息 (i)
containers-do-processes = 进程 (t)
containers-do-files = 文件 (b)
containers-do-shell = Shell (e)
containers-do-start = 启动 (s)
containers-do-stop = 停止 (x)
containers-do-restart = 重启 (r)
containers-do-pause = 暂停 (z)
containers-do-unpause = 取消暂停 (z)
containers-do-browser = 在浏览器中打开 (o)
containers-do-source = 跳转到源 (F4)
containers-do-copy-name = 复制名称
containers-do-copy-id = 复制 ID
containers-do-pull = 拉取镜像… (p)
containers-do-unfold = 展开 (→)
containers-do-fold = 收起 (←)
containers-do-scale = 扩缩… (+)
containers-do-yaml = 查看 YAML (y)
containers-do-describe = 描述 (k)
containers-do-forward = 转发端口 (f)
containers-title-logs-service = 日志：服务 { $name }
containers-title-logs = 日志：{ $name }
containers-title-details = 详细信息：{ $name }
containers-title-image = 镜像：{ $name }
containers-title-files = 文件：{ $name }
containers-title-pull = 拉取：{ $name }
containers-title-network = 网络：{ $name }
containers-title-volume = 卷：{ $name }
containers-title-processes = 进程：{ $name }
containers-title-file = 文件：{ $name }
containers-title-describe = 描述：{ $name }

containers-pane-following = 正在跟随
containers-pane-paused = 已暂停（End 跟随）
containers-pane-stopped = 未运行
containers-pane-search = 搜索：{ $text }
containers-pane-matches = 搜索：{ $text } — { $n } 个匹配项
containers-pane-only-matching = 仅匹配的行

containers-pane-size = 大小 { $size } MB
containers-pane-platform = 平台 { $platform }
containers-pane-created = 创建于 { $time }
containers-pane-started = 启动于 { $time }
containers-pane-masked = （已隐藏）
containers-pane-not-published = { $port }（未发布）
containers-pane-tags = 标签 ({ $n })
containers-pane-digests = 摘要 ({ $n })
containers-pane-used-by = 使用者 ({ $n })
containers-pane-environment = 环境 ({ $n })
containers-pane-ports = 端口 ({ $n })
containers-pane-mounts = 挂载 ({ $n })
containers-pane-labels = 标签 (label) ({ $n })
containers-pane-networks = 网络 ({ $n })

containers-updates-paused = 实时更新已暂停：{ $why }；{ $seconds } 秒后重新连接
containers-no-engine = 没有其他 Docker 引擎
containers-engine-chosen = Docker 引擎：{ $name }（{ $address }）
containers-not-running = { $name } 未在运行：请先启动 (s)
containers-no-docker = 没有 Docker 守护进程
containers-no-docker-found = 未找到 Docker 守护进程（Docker Desktop、Colima、OrbStack、Rancher Desktop、Podman、Lima、Docker 上下文或 DOCKER_HOST）
containers-no-kubectl = 未安装 kubectl
containers-no-contexts = kubeconfig 中没有上下文
containers-exec = 执行：{ $name }
containers-debug = 调试：{ $name }
containers-opened = 已打开 { $url }
containers-forwarding = 正在转发 { $kind } { $name } 的端口 { $port }…
containers-forwarded = 正在将 { $target } 转发到 { $url }
containers-forward-failed = 端口转发失败：{ $why }
containers-forward-stopped = 端口转发已停止
containers-no-compose = 没有 Compose 命令行工具：请安装带 compose 插件的 Docker CLI，或 docker-compose
containers-compose-up = Compose up { $name }
containers-compose-down = Compose down { $name }
containers-compose-scale = Compose scale { $name }
containers-compose-failed = { $what } 失败：{ $why }
containers-no-service = 没有服务 { $name }
containers-service-empty = { $name } 没有容器：按 u 启动
containers-pulling = 正在拉取 { $name }…
containers-pulled = 已拉取 { $name }
containers-pull-failed = 拉取 { $name } 失败：{ $why }
containers-failed = 失败：{ $why }
containers-image-removed = 已移除镜像 { $name }
containers-network-removed = 已移除网络 { $name }
containers-volume-removed = 已移除卷 { $name }
containers-not-removed = 未移除：{ $why }
containers-pruned-containers = 已清理 { $n } 个容器
containers-pruned-images = 已清理 { $n } 个镜像
containers-pruned-networks = 已清理 { $n } 个网络
containers-pruned-volumes = 已清理 { $n } 个卷
containers-pruned-not = { $done }；未移除：{ $list }
containers-kube-context = Kubernetes 上下文：{ $name }
containers-kube-namespace = Kubernetes 命名空间：{ $name }
containers-no-logs = { $kind } 没有日志
containers-did-start = { $name } 已启动
containers-did-stop = { $name } 已停止
containers-did-restart = { $name } 已重启
containers-did-remove = { $name } 已移除
containers-did-pause = { $name } 已暂停
containers-did-unpause = { $name } 已恢复运行
containers-file-binary = { $file } 是二进制文件（{ $bytes } 字节）
containers-file-cut = 已截断：显示 { $bytes } 字节中的前 { $shown } 字节
containers-service-not-in-file = Compose 文件中没有服务 { $name }
containers-copied = 已复制 { $text }
containers-inspect = Inspect JSON：

containers-no-image-name = { $text } 不是镜像引用（repository[:tag] 或 repository@digest）
containers-compose-only-project = Compose up 和 down 仅适用于项目文件夹的 Compose 项目；s 和 x 可启动和停止这些容器
containers-no-tcp-port = { $name } 未发布 TCP 端口
containers-no-port = { $kind } { $name } 没有可转发的端口
containers-network-built-in = { $name } 是内置网络，无法移除
containers-network-used = { $name } 已连接容器：{ $list }
containers-volume-in-use = { $name } 正被 { $list } 使用
containers-debug-pod = 调试容器须进入 Pod：请选择一个 Pod
containers-scale-only-project = 仅可缩放项目文件夹的 Compose 项目
containers-jump-only-project = 仅可跳转到项目文件夹中服务的源代码
containers-scale-range = 0 到 20 之间的数字
containers-log-saved = 日志已保存到 { $file }
containers-log-not-saved = 日志未保存：{ $file }：{ $why }
