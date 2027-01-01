### 窗口中的 HTTP 请求：输出行和响应处理脚本的批准（SPEC-0046、SPEC-0096）。
### needs native review

d2-http-decoded-from = ，由 { $codings } 解码出 { $size }
d2-http-then = 然后
d2-http-status = { $method } { $url } → { $status } { $reason }{ $class } · { $millis } 毫秒 · { $size } 字节{ $decoded }
d2-http-client-error = 客户端错误
d2-http-server-error = 服务器错误
d2-http-binary = （{ $size } 字节二进制数据）
d2-http-not-decoded = （{ $size } 字节，内容编码 { $coding }，未解码）
d2-http-cut = （解码 { $size } 字节后截断：{ $limit }）
d2-http-damaged = （编码的内容已损坏，{ $why }：在该位置之前解码了 { $size } 字节）
d2-http-handler-summary = 响应处理脚本 { $name }：{ $n } 个测试，{ $failed } 个失败 · { $millis } 毫秒
d2-http-log = 日志：{ $line }
d2-http-globals-set = 已设置全局变量：{ $names }
d2-http-stopped = 已停止：{ $why }
d2-http-unresolved = 未解析的变量：{ $names }
d2-http-not-sent = 未发送：{ $why }
d2-http-no-request = 此文件中没有请求
d2-http-all-requests = 全部请求 · { $n }
