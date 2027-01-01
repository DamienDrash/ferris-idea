### 有关主机的询问：信任其项目、比较数字、开放数据库端口、在主机上删除和覆盖（SPEC-0121、SPEC-0281、SPEC-0282）。
### needs native review

remote-asks-trust-off = { $host } 上的 { $name } 未受信任：其中的任何内容都不会在主机上运行 — 运行配置和 Git 钩子会被跳过，语言服务器以安全配置运行
remote-asks-trust = 信任 { $host } 上的 { $folder }？其运行配置、Git 钩子和构建脚本可能会在主机上运行代码
remote-asks-trust-yes = 信任项目
remote-asks-trust-no = 保持安全模式
remote-asks-trusted = 该项目在 { $host } 上已受信任
remote-asks-trust-failed = 无法信任 { $host } 上的项目：{ $why }

remote-asks-pair = 与 { $address } 配对？
remote-asks-digits = 请将这些数字与主机显示的数字进行比较：{ $digits }
remote-asks-key = 主机密钥 { $fingerprint }。仅当两者都一致时才确认。
remote-asks-digits-match = 数字一致
remote-asks-cancel = 取消
remote-asks-declined = 配对已被拒绝；未保存任何内容

remote-asks-database = 端口 { $port } 看起来是数据库：转发的端口可被此计算机的每个用户访问
remote-asks-forward = 仍然转发

remote-asks-traffic = 主机与 { $address } 之间的流量不受 Ferris IDEA 保护。
remote-asks-delve = 无法附加：主机上的 Go 程序须作为无界面 Delve 服务器，通过主机回环地址上的 host:port 附加；其他 Go 程序请用“调试”启动
remote-asks-delve-loopback = 无法附加：Delve 服务器的端口不受保护，因此只能在主机回环地址上附加，不能附加到 { $host }

remote-asks-delete = 删除 { $name }？Enter 删除，Esc 保留
remote-asks-delete-folder = 删除 { $name }/ 及其中的 { $n } 个条目？Enter 删除，Esc 保留
remote-asks-remove-host = 从 Ferris IDEA 的主机列表中移除 { $name }？Enter 移除，Esc 保留

remote-asks-changed = { $name } 自您打开后已在主机上更改
remote-asks-lines = { $n } 行
remote-asks-deleted = 您的副本：自打开后更改了 { $lines }。主机已删除该文件。
remote-asks-deleted-write = “覆盖”会将您的副本重新写入主机。
remote-asks-both = 您的副本：更改了 { $yours }。主机上：自您打开后更改了 { $theirs }。
remote-asks-merge-clean = “合并”会采用双方的更改；没有冲突。
remote-asks-merge-conflicts = “合并”会采用双方的更改；有 { $n } 处冲突，需要您选择。
remote-asks-no-text = 该文件不是文本：可以比较，但不能合并。
remote-asks-overwrite-loses = “覆盖”会丢弃主机上的更改：{ $lines }。
remote-asks-merge = 合并…
remote-asks-compare = 比较
remote-asks-overwrite = 覆盖主机版本

remote-asks-copies = Ferris IDEA 上次关闭时有 { $n } 个文件含未保存的更改：{ $files }
remote-asks-restore = 恢复 { $n } 个未保存的文件
remote-asks-discard = 丢弃副本
remote-asks-later = 稍后决定
remote-asks-discarded = 恢复副本已被丢弃
