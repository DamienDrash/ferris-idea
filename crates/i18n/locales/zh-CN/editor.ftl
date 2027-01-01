### 编辑器向辅助工具说明自身的内容（SPEC-0319 行为 45f）。
### needs native review

editor-untitled = 新文件
editor-held-back = 此文件可能包含密钥或密码，因此不会向辅助工具提供其文本。若要让它们在文件关闭之前读取文本，请在“查找操作”中选择“向屏幕阅读器显示文本…”
editor-released = 此文件可能包含密钥或密码。在它关闭或再次隐藏之前，屏幕阅读器可以读取它
editor-hide-again = 再次隐藏
editor-show-to-readers = 向屏幕阅读器显示文本…
editor-hide-from-readers = 对屏幕阅读器隐藏文本
editor-nothing-held-back = 此文件的文本并未对屏幕阅读器隐藏，或者该文件不在此计算机上

# What a screen reader says of the marks left of the text.
gutter-said-run = 运行或调试，第 { $line } 行
gutter-said-breakpoint = 断点，第 { $line } 行：移除
gutter-said-fold = 折叠，第 { $line } 行
gutter-said-unfold = 展开，第 { $line } 行
gutter-said-bookmark = 书签，第 { $line } 行
gutter-said-mark = { $what }，第 { $line } 行
gutter-said-run-failed = 运行或调试，第 { $line } 行：上次运行失败

# Behind the line of a test whose last run failed; $reason is what the test runner said.
test-failed-here = 失败
test-failed-because = 失败：{ $reason }
