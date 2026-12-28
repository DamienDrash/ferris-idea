### 保存时覆盖其他程序写入的文本（SPEC-0026 行为 7 至 9）。
### needs native review

save-asks-file = 未保存：其他程序更改了 { $file }。您的文本仍在此处
save-asks-host = 未保存：{ $file } 在此期间已在 { $host } 上被更改。您的文本仍在此处
save-asks-gone = 未保存：{ $file } 已不在其文件夹中。您的文本仍在此处
save-asks-by-itself = { $more ->
    [0] 未自动保存：其他程序更改了 { $file }。您的文本仍在此处
   *[other] 未自动保存：被其他程序更改的 { $file } 以及另外 { $more } 个文件。您的文本仍在此处
}
save-asks-unread = 未保存：{ $file } 已更改，但无法读取其另一版本：{ $why }
save-asks-noted = 其他程序也更改了此文件：保存前会先询问
save-asks-compare = 比较
save-asks-overwrite = 覆盖
save-asks-write = 重新写入
save-asks-load = 加载另一版本
save-asks-cancel = 取消
save-asks-decide = 决定…
save-asks-loaded = { $file } 现在显示另一版本。撤销可恢复您的文本
save-asks-overwritten = { $file } 已保存并覆盖另一版本
save-asks-theirs = 另一版本
save-asks-mine = 您的文本
