### 设置 › 外观与行为 › 外观 (SPEC-0131, SPEC-0337, SPEC-0369)。
### needs native review

settings-appearance-theme = 主题
settings-appearance-sync-with-os = 与操作系统同步
settings-appearance-sync-themes = 深色：{ $dark } · 浅色：{ $light }
settings-appearance-compact-mode = 紧凑模式
settings-appearance-compact-mode-hint = 按主题的紧凑值降低行高和工具栏高度
settings-appearance-startup-animation = 启动动画
settings-appearance-startup-animation-hint = 在 { -product } 启动期间显示；开启“减弱动态效果”时徽标保持静止
settings-appearance-button-names = 按钮名称
settings-appearance-button-names-hint = 侧栏图标下方显示名称和快捷键，保存、运行、调试和停止旁边显示文字
settings-appearance-sync-note = 与操作系统同步时，所选主题会成为其类别（深色或浅色）的主题
settings-appearance-editor-scheme = 编辑器配色方案
settings-appearance-editor-scheme-hint = ←/→ 或 Enter 选择；编辑器、控制台和差异视图随之改变，窗口保持主题
settings-appearance-scheme-same-as-theme = 与主题相同

settings-appearance-language = 语言
settings-appearance-language-hint = ←/→ 或 Enter 选择；已翻译的文字立即切换
settings-appearance-language-scope = 目前只有部分界面可以翻译，例如欢迎窗口以及有关信任和保存的询问，其余均为英文
settings-appearance-language-system = 跟随系统（{ $name }）
settings-appearance-language-share = { $name } · 已翻译待译文字的 { $share }%
settings-appearance-language-review = { $name } · 已翻译待译文字的 { $share }%，待审校
settings-appearance-language-override = 环境变量 FERRIS_IDEA_LANG 设置为 { $value }，将代替此设置生效

## The frame of the dialog (SPEC-0388 behaviours 1, 1a).

settings-title = 设置
settings-search = 搜索设置
settings-revert = 还原更改
settings-reset-page = 重置页面…
settings-close = 关闭
dialog-close-first = 请先关闭对话框

## Buttons of the dialogs that had none before (SPEC-0275 behaviour 28e).

dialog-attach = 附加
dialog-do-refactor = 执行重构
dialog-stash = 储藏

## Settings › Appearance & Behavior › Keymap (SPEC-0105 behaviours 4, 18, 19). $keys is a shortcut, $action an action's name.

settings-keymap-change = 更改…
settings-keymap-restore = 恢复
settings-keymap-recording = 请按下快捷键（Escape 取消）
settings-keymap-press = 请按键…
settings-keymap-added = 已将 { $keys } 添加到 { $action }
settings-keymap-added-shared = 已将 { $keys } 添加到 { $action }；{ $others } 也在使用
settings-keymap-taken = ；macOS 自己占用它（{ $what }），因此不会送达
settings-keymap-restored = { $action }：已恢复自带快捷键
settings-keymap-removed = { $action }：已移除快捷键
settings-keymap-help = “更改…”或 Enter 添加快捷键 · “移除”或 Delete 全部移除 · “恢复”或 Shift+Delete 恢复自带快捷键 · ←/→ 移到按钮

## Settings › Editor › Code Style and numbers with − and + (SPEC-0150 behaviour 2).

settings-decrease = 减小{ $field }
settings-increase = 增大{ $field }
settings-style-columns = 列
settings-style-spaces = 空格
settings-style-tabs = 制表符
settings-style-width = { $language } 的缩进
settings-style-tab-width = 制表符 { $n }
settings-style-help = − 和 + 或左右方向键更改数字，空格键或 Enter 在制表符与空格之间切换。.editorconfig 对其文件优先；Reformat Code 和 Tab 使用这些值。

## A text or number typed into a field and not saved yet (SPEC-0388 behaviour 17). $field is the label.

settings-unsaved = ● 未应用
settings-unsaved-name = { $field }未应用

# Closing while AI fields are not applied (SPEC-0138 v11 behaviour 13h).
settings-close-ask = 尚未应用：{ $fields }。仍要关闭吗？
settings-close-stay = 继续编辑
settings-close-discard = 放弃
settings-close-apply = 应用并关闭
