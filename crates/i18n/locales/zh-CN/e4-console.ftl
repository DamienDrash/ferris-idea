### Ferris IDEA 写入调试控制台的行
### needs native review

e4-console-client-side = 调试适配器无法计算断点条件、命中次数或日志消息；Ferris IDEA 在每次命中时计算。这样会更慢：每次执行到此类行时程序都会短暂停止。
e4-console-kotlin-nested = kotlin-debug-adapter 未接受 { $file } 中用于 `{ $class }` 内部类的断点；它们只在 `{ $class }` 本身及已载入的内部类的代码中停住。
e4-console-unbound = { $file }:{ $line } 处的断点无法让程序停住：{ $why }。
e4-console-condition = 无法计算 { $place } 处的条件 `{ $condition }`：{ $why }。已在该处停住。
