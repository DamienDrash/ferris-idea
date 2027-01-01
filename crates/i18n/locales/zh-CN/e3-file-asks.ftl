### 可能丢失文本的重新加载或转换之前的提问
### needs native review

e3-ask-reload-same = “重新加载”会按 { $to } 重新读取文件；文本保持不变。
e3-ask-reload-changes = “重新加载”会按 { $to } 重新读取文件的字节：编辑器中的文本会改变，文件不变。
e3-ask-reload-not = 无法重新加载：{ $why }。
e3-ask-convert-lossy = “转换”会以 { $to } 写入文本并丢失字符：{ $why }。
e3-ask-convert-same = “转换”保留文本；文件的字节保持不变。
e3-ask-convert = “转换”会将编辑器中的文本以 { $to } 写入文件。
e3-ask-reload = 重新加载
e3-ask-convert-button = 转换
e3-ask-cancel = 取消
e3-ask-encoding = 将 { $name } 的编码更改为 { $to }？
e3-ask-reload-unsaved = 按 { $to } 重新加载 { $name } 并丢失未保存的更改？
e3-ask-reload-unsaved-detail = 编辑器中的文本将被磁盘上的文件替换。文件不会更改。
e3-ask-reload-discard = 重新加载并放弃更改
e3-ask-lossy = 将 { $name } 转换为 { $to } 并丢失字符？
e3-ask-lossy-detail = { $why }。每个都会写成 ?，在编辑器中也变为 ?。
e3-ask-convert-anyway = 仍要转换
e3-ask-lost =
    { $n ->
       *[other] 有 { $n } 个字符无法用 { $to } 写入（第一个是 '{ $first }'，{ $code }）
    }
