### Refused layout actions and the kind of place a chooser names (SPEC-0369 behaviour 14).
### needs native review
f2-goto-what = { $kind ->
        [type] 类型声明
        [impl] 实现
       *[decl] 声明
    }
f2-layout-empty = 布局名称不能为空
f2-layout-long = 布局名称最多 { $max } 个字符
f2-layout-separator = 布局名称不能包含 / 或 \
f2-layout-control = 布局名称不能包含换行符或其他控制字符
f2-layout-reserved = “Default”是默认布局的名称
f2-layout-taken = 名为“{ $name }”的布局已存在
f2-layout-unknown = 没有名为“{ $name }”的布局
f2-layout-default = 默认布局无法更改；请用新名称保存当前布局
f2-layout-selected = 布局“{ $name }”处于选中状态；删除前请选择其他布局
f2-layout-full = 最多保留 { $max } 个布局；请先删除一个
f2-layout-newer = 已保存的布局由更新版本的 Ferris IDEA 写入（格式 { $found }；此版本最高读取 { $read }）；将使用默认布局，文件保持不变
f2-layout-broken = 无法读取已保存的布局（{ $why }）；将使用默认布局
