### 欢迎窗口的 SSH 区域（SPEC-0282）。
### needs native review

d2-ssh-heading = 最近的 SSH 项目
d2-ssh-empty = 首次连接后，SSH 项目会显示在此处。“新建项目”用于连接主机。
d2-ssh-type-host = 请输入主机：SSH 配置中的别名、主机名或地址。
d2-ssh-bad-host = 主机 { $value } 无效：只能包含字母、数字、`.`、`_` 和 `-`，且不能以 `-` 开头。
d2-ssh-bad-user = 用户 { $value } 无效：只能包含字母、数字、`.`、`_` 和 `-`，且不能以 `-` 开头。
d2-ssh-bad-port = 端口 { $value } 无效：应为 1 到 65535 之间的数字。
d2-ssh-not-ssh = { $host } 不是 SSH 主机；请在项目窗口的“远程开发…”中打开
d2-ssh-absolute = 文件夹必须是主机上的绝对路径
d2-ssh-no-settings = 没有用于远程项目的设置文件夹
d2-ssh-list-failed = 无法写入列表：{ $why }
d2-ssh-busy = 正在打开远程项目；按 Escape 停止。
d2-ssh-opening = 正在打开 { $host } 上的 { $folder }：连接、检查后端、启动、打开会话…按 Escape 停止
d2-ssh-stopped = 已停止打开；在主机上启动的内容已结束。
d2-ssh-stopping = 正在停止；正在结束在主机上启动的内容…
d2-ssh-connecting = 正在连接 { $host }…
d2-ssh-open-first = 请先将该文件夹作为远程项目打开；其文件在项目窗口中打开
d2-ssh-search = 搜索 SSH 项目和主机
d2-ssh-new = 新建项目
d2-ssh-no-match = 没有匹配的 SSH 项目或主机。
d2-ssh-host-tag = 主机
d2-ssh-form-title = 新建项目：连接 SSH 主机
d2-ssh-field-host = 主机
d2-ssh-field-user = 用户
d2-ssh-field-port = 端口
d2-ssh-hint-host = 别名、主机名或地址
d2-ssh-hint-user = 留空：取自 SSH 配置
d2-ssh-hint-port = 留空：取自配置，否则为 22
d2-ssh-connects-as = 将以 ssh { $target } 连接，然后选择项目文件夹
d2-ssh-keys-hint = Tab 切换字段 · Enter 连接 · Escape 返回
d2-ssh-cancel = 取消
d2-ssh-connect = 连接
