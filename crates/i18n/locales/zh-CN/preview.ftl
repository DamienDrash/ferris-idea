### 代码旁的预览（SPEC-0394）。
### needs native review

preview-area = 预览
preview-of = { $file } 的预览
preview-preparing = 正在准备预览…
preview-none = 此文件没有预览
preview-too-large = 文本大于 { $limit }。代码照常显示。
preview-too-slow = 读取文本用时过长。代码照常显示。
preview-empty = { $file } 是空的
preview-empty-detail = 您在代码中输入的内容会在这里显示为完成的文档。
preview-no-choice = 此文件没有预览：代码、拆分和预览适用于 Markdown、JSON、CSV 和 SVG。
preview-not-kept = 选择未保存：{ $why }
preview-setting = { $kind ->
    [markdown] Markdown 文件的视图
    [json] JSON 文件的视图
    [csv] CSV 文件的视图
   *[svg] SVG 文件的视图
}

preview-truth-none = 尚未显示任何内容
preview-truth-nothing = 没有显示文本的任何内容
preview-truth-typed = 显示您输入的内容，尚未保存
preview-truth-typed-short = 最新，未保存
preview-truth-saved = 显示当前文本，与已保存的相同
preview-truth-saved-short = 最新
preview-cut = 仅前 { $blocks } 个块
preview-links = { $count } 个链接

preview-divider = 代码和预览之间的分隔线
preview-divider-keys = 箭头键移动分隔线，Enter 使两半相等

preview-heading-level = { $level } 级
preview-task-done = 已完成
preview-task-open = 待办
preview-rule = 分隔线
preview-table = 表格，{ $count } 行
preview-block-cut = 仅显示开头部分。

preview-link-heading = 转到第 { $line } 行
preview-refused-long = 地址过长
preview-refused-invisible = 地址含有不可见字符
preview-refused-space = 地址含有空格或反斜杠
preview-refused-scheme = 仅打开网页和邮件地址
preview-refused-heading = 没有这个标题
preview-refused-file = 没有这个文件
preview-refused-outside = 它指向项目之外
preview-refused-other = 不打开此地址

preview-show-pictures = 显示图片
preview-pictures = { $count } 张图片
preview-picture-not-loaded = 未加载：{ $why }
preview-picture-web = 来自网络
preview-picture-not-here = 此处不绘制图片
preview-picture-elsewhere = 项目位于另一台计算机上
preview-picture-too-many = 此文档的图片占用内存过多
preview-picture-outside = 它不在项目内
preview-picture-unreadable = 无法读取文件
preview-picture-large = 文件大于 { $most } MiB
preview-picture-none = 它不是 PNG、JPEG、GIF、WebP 或 SVG 图片
preview-picture-pixels = { $width } x { $height } 像素超出预览可绘制的范围
preview-picture-damaged = 图片已损坏
preview-svg-line = 第 { $line } 行不是格式良好的 XML
preview-svg-none = 文件中没有图形
preview-svg-elements = 图形的组成部分过多
preview-svg-deep = 图形嵌套过深
preview-svg-work = 绘制此图形的工作量过大

preview-as-tree = 树
preview-as-table = 表格
preview-go-to-line = 转到第 { $line } 行
preview-put-comma = 补上逗号
preview-separator-comma = 以逗号分隔
preview-separator-semicolon = 以分号分隔
preview-separator-tab = 制表符
preview-separator-bar = 以竖线分隔
preview-header-row = 首行为表头
preview-json-value = 缺少一个值
preview-json-key = 缺少带引号的名称
preview-json-colon = 缺少冒号
preview-json-comma = 缺少逗号
preview-json-end = 缺少逗号或右括号
preview-json-open = 此处开始的内容没有结束
preview-json-escape = 此转义序列无效
preview-json-after = 值之后不应再有内容
preview-json-fault = 第 { $line } 行有错误
preview-json-nothing = 第 { $line } 行之前没有可显示的内容。
preview-json-many = 文本包含超过 { $most } 个值。代码仍照常显示。
preview-json-deep = 文本嵌套超过 { $most } 层。代码仍照常显示。
preview-json-again = 名称重复
preview-json-not-strict = 不是严格的 JSON
preview-json-value-column = 值
preview-no-table = 没有可作为表格的列表
preview-no-table-detail = 请在树中选择一个列表，然后选择“表格”。
preview-empty-data = 您在代码中输入的内容会显示在这里。
preview-column = 第 { $number } 列
preview-cell-missing = 未提供
preview-more-rows = 其余行未显示
preview-csv-open = 第 { $line } 行的引号没有结束
preview-truth-older = 早于当前文本，为出错之前的内容
preview-truth-older-short = 早于当前文本
preview-truth-part = 仅显示错误之前的内容
preview-truth-part-short = 仅一部分
preview-rows = { $count } 行
preview-more-columns = { $count } 列未显示
preview-csv-uneven = { $count } 个单元格，与表头不一致

preview-truth-disk = 显示磁盘上的文件
preview-fit = 适应
preview-own-size = 原始大小，100 %
preview-smaller = 缩小
preview-larger = 放大
preview-picture-first = 动画的第一帧
preview-svg-left-out = 省略了 { $count } 张外部图片
preview-svg-fault = 文本不是格式良好的 XML
preview-svg-nothing = 文本完整后即显示图形。
preview-only-picture = 图片没有可显示的文本。

show-as-name = 将此文件显示为：{ $view }
show-as-title = 将 { $file } 显示为
show-as-code = 代码
show-as-code-line = 仅显示所写的文本
show-as-split = 拆分
show-as-split-line = 同时显示文本和最终结果
show-as-preview = 预览
show-as-preview-line = 仅显示最终结果
show-as-off = 关闭预览
show-as-off-line = 移除此按钮及其快捷键。可在设置中恢复
previews-off = 预览已关闭：没有按钮、快捷键和菜单项。可在设置中重新开启。
previews-back = 预览已恢复原状。
previews-undo = 撤销

preview-json-names = {"{"}{ $count } 个名称{"}"}
preview-json-entries = [{ $count } 个条目]
