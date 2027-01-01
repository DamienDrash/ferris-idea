### 连接使用较弱的 SSL 模式时放弃了什么（SPEC-0016 行为 16）。
### needs native review

conn-asks-ssl-disable = SSL disable：没有 TLS：包括密码在内的流量以明文通过网络，途中的任何人都可以读取和更改。verify-full 会检查证书和主机名。
conn-asks-ssl-prefer = SSL prefer：不验证服务器的证书，并且在这台计算机上连接可能是明文：中间人可以读取和更改流量。verify-full 会检查证书和主机名。
conn-asks-ssl-require = SSL require：不验证服务器的证书：中间人可以读取和更改流量。verify-full 会检查证书和主机名。
conn-asks-ssl-verify-ca = SSL verify-ca：不检查服务器的主机名：任何持有受信任机构所发证书的服务器都可以冒充这台服务器。verify-full 会检查证书和主机名。
conn-asks-ssl-stronger = 使用 verify-full
conn-asks-saved-weaker = 已保存连接 `{ $name }`。{ $warning }
conn-asks-not-checked-disable = 未检查：没有 TLS：包括密码在内的流量以明文通过网络，途中的任何人都可以读取和更改
conn-asks-not-checked-prefer = 未检查：不验证服务器的证书，并且在这台计算机上连接可能是明文：中间人可以读取和更改流量
conn-asks-not-checked-require = 未检查：不验证服务器的证书：中间人可以读取和更改流量
conn-asks-not-checked-verify-ca = 未检查：不检查服务器的主机名：任何持有受信任机构所发证书的服务器都可以冒充这台服务器
conn-asks-startup-untrusted = 未运行启动脚本：项目不受信任
conn-asks-remove-again = 再次按 Delete 键以移除连接 `{ $connection }`，或在其菜单中再次选择“删除…”
