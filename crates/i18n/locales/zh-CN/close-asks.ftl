### 项目窗口关闭时，正在工作的智能体如何处理（SPEC-0393 行为 5）。
### needs native review

close-agents-one = 智能体仍在 { $project } 中工作
close-agents-many = 智能体仍在 { $n } 个项目中工作
close-agents-kept = 没有窗口时它们也可以继续工作。它们的请求会等待你答复；在此期间不会允许任何操作。
close-agents-keep = 让智能体继续运行
close-agents-stop = 停止智能体并关闭
close-agents-cancel = 取消

quit-agents = 仍有 { $count } 个智能体在工作。退出会停止它们。
quit-agents-stop = 停止智能体并退出

close-agents-from-now-on = 以后都这样处理
close-agents-four-hours = 每个智能体运行 4 小时后停止
close-agents-no-limit = 无法设置时间限制，因此没有关闭任何窗口
close-agents-no-folder = 没有设置文件夹
close-agents-on-host = 另一台计算机上仍有智能体在工作
close-agents-end = 随窗口一起结束：
