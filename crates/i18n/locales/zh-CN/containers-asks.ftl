### 移除容器、镜像、网络和卷，Compose down 以及缩减（SPEC-0119、SPEC-0242）。
### needs native review

containers-asks-remove = 再按一次 Delete 以移除 { $name }
containers-asks-remove-image = 再按一次 Delete 以移除镜像 { $name }
containers-asks-remove-network = 再按一次 Delete 以移除网络 { $name }
containers-asks-remove-volume = 再按一次 Delete 以移除卷 { $name }
containers-asks-prune-containers = 清理 { $n } 个容器：{ $names } — 再按一次 Delete 即可移除
containers-asks-prune-images = 清理 { $n } 个镜像：{ $names } — 再按一次 Delete 即可移除
containers-asks-prune-networks = 清理 { $n } 个网络：{ $names } — 再按一次 Delete 即可移除
containers-asks-prune-volumes = 清理 { $n } 个卷：{ $names } — 再按一次 Delete 即可移除

containers-asks-debug = 再按一次 g 以向 { $pod } 添加调试容器（它会一直留在 Pod 中，直到 Pod 被删除）
containers-asks-scale = 将 { $service } 从 { $now } 扩缩到 { $n } 会移除 { $names } — 再按一次 Enter
containers-asks-replace = { $path } 已存在 — 再按一次 Enter 以替换它

containers-asks-do-remove = 移除…（按两次 Delete）
containers-asks-do-prune = 清理…（按两次 Delete）
containers-asks-do-debug = 调试容器…（按两次 g）
containers-asks-do-up = Compose up (u)
containers-asks-do-down = Compose down (d)
