### Names and descriptions of the inspections (SPEC-0315)
### needs native review

inspection-language-java = Java
inspection-language-kotlin = Kotlin
inspection-language-javascript = JavaScript 和 TypeScript
inspection-language-python = Python
inspection-language-properties = Properties
inspection-language-prose = 自然语言
inspection-language-general = 常规
inspection-disable-rule = 禁用规则 '{ $name }'
inspection-reported = 报告示例：
inspection-fixed = 快速修复后：
inspection-line-removed = 快速修复后，该行被删除。
inspection-declaration-removed = 快速修复后，该声明被删除。
inspection-statement-deleted = 快速修复后，该语句被删除。

inspection-name-java-empty-catch = 空的 'catch' 块
inspection-about-java-empty-catch = 报告完全没有内容（连注释都没有）的 'catch' 块。捕获后直接丢弃的异常会掩盖故障，使缺陷难以查找。请处理它、记录它，或在注释中说明为什么可以忽略。

inspection-name-kotlin-empty-catch = 空的 'catch' 块
inspection-about-kotlin-empty-catch = 报告完全没有内容（连注释都没有）的 'catch' 块。悄悄吞掉异常会掩盖故障。请处理它、记录它，或在注释中说明为什么可以放心忽略。

inspection-name-python-bare-except = 异常子句过于宽泛
inspection-about-python-bare-except = 报告未指定异常类型的 'except:' 子句。这样的子句也会捕获 SystemExit 和 KeyboardInterrupt，程序可能因此无法停止。请写明预期的异常，至少写 'Exception'。

inspection-name-python-shadows-name = 名称遮蔽了外层作用域的名称
inspection-about-python-shadows-name = 报告函数的参数或局部变量与模块或外层函数的变量、函数、类或导入同名的情况。在函数内部无法再读取外层名称，读者可能把两者混淆；以后删除局部名称时，代码会悄悄改用外层名称。请重命名其中一个。以下划线开头的名称、'self'、'cls' 以及用 'global' 或 'nonlocal' 声明的名称不会报告。

inspection-name-python-method-could-be-static = 方法未使用 'self'
inspection-about-python-method-could-be-static = 报告从不使用 'self' 的类方法。这样的方法不依赖实例：它可以是 '@staticmethod' 或模块级函数，读者一看便知它不涉及任何状态。带装饰器的方法、'__len__' 等特殊方法、占位实现（'pass'、'...'、文档字符串、'raise NotImplementedError'）、带基类或元类的类的方法以及测试类（'Test...'）的方法不会报告，因为它们可能必须接收实例。快速修复 'Make method static' 会添加 '@staticmethod' 并删除 'self'；通过实例发起的调用仍然有效。

inspection-name-python-unused-import = 未使用的导入
inspection-about-python-unused-import = 查找 Python 模块导入中，文件里没有任何地方读取其名称的导入，'__all__'、字符串注解和 '# type:' 注释中也没有。pyright 会将该导入标记为未访问；本检查为该位置提供快速修复：'Remove unused import' 删除该名称，若没有剩余名称则删除整条语句，规则与不使用 ruff 的优化导入相同（代码块中的导入或带注释的导入保留），'Optimize imports' 运行优化导入。默认不显示任何内容，只提供修复；包的 '__init__.py' 以及含有 'import *'、'globals()' 或 'exec' 的文件除外。

inspection-name-python-unused-variable = 局部变量从未被读取
inspection-about-python-unused-variable = 查找函数中的 'name = expression'，其中函数从未读取该名称，嵌套函数中没有读取，也没有通过 '+=' 读取。'Remove assignment target' 将表达式保留为语句，因此其中的调用仍会执行；'Remove statement' 仅用于不会产生任何作用的值（字面量、由字面量组成的容器、lambda），它删除该行，或在原本为空的代码块中保留 'pass'。以 '_' 开头的名称、参数、'global' 和 'nonlocal' 名称以及使用 'locals()' 的函数除外。默认不显示任何内容，只提供修复。

inspection-name-python-unresolved-name = 名称未定义
inspection-about-python-unresolved-name = 查找函数读取但任何作用域都未定义的名称：函数本身、外层函数或类、模块（包括后面的部分）以及 Python 内置名称中都没有。'Import' 会为项目中每个在顶层定义该名称的模块以及每个提供它的标准库模块添加 'from module import name'，对标准库模块则可添加 'import name'。当函数参数都是普通名称时，'Create parameter' 会将它追加到参数列表；调用方不会被修改，因此不传该参数的调用会失败。如果存在默认值、'*'、'/'、'*args' 或 '**kwargs'，则不创建参数，因为调用方的实参位置会错位。默认不显示任何内容，只提供修复；该名称由 pyright 报告。

inspection-name-js-coercing-equality = 相等运算符可能引发类型转换
inspection-about-js-coercing-equality = 报告 JavaScript 和 TypeScript 中的 '==' 和 '!='，与 null 或 undefined 的比较除外。这两个运算符会在比较前转换操作数，因此 '0 == ""' 为 true；严格运算符 '===' 和 '!==' 比较时不做转换。

inspection-name-any-conflict-marker = 合并冲突标记
inspection-about-any-conflict-marker = 报告合并未能完成时 Git 在文件中留下的标记行。带标记的文件通常无法编译，并且仍同时包含改动行的两个版本；请解决冲突并删除标记。仅检查含有起始标记行的文件，因此 Markdown 的标题下划线不会报告。

inspection-name-java-unused-import = 未使用的导入
inspection-about-java-unused-import = 报告名称在文件中任何地方（包括 Javadoc 链接）都未使用的单类型导入或静态导入。未使用的导入使文件杂乱，并可能掩盖类真正依赖的类型。通配符导入不处理。

inspection-name-java-unused-local = 未使用的局部变量
inspection-about-java-unused-local = 报告在其代码块中之后从未读取过值的局部变量。它要么是遗留代码，要么说明代码本想使用它。仅当删除声明不会连带移除任何有副作用的内容时，快速修复才会删除它。

inspection-name-java-unused-private = 未使用的私有成员
inspection-about-java-unused-private = 报告文件中没有任何地方使用的私有字段或方法。私有成员无法从其他文件访问，因此这样的成员是死代码。带注解的成员和序列化方法视为已使用。

inspection-name-java-unused-parameter = 未使用的形参
inspection-about-java-unused-parameter = 报告私有方法或构造函数中方法体从未提及的形参。调用方传入的值会被丢弃，这通常表示遗漏了某处使用。没有快速修复，因为删除形参会改变所有调用。

inspection-name-java-boolean-literal-comparison = 与布尔字面量比较
inspection-about-java-boolean-literal-comparison = 报告布尔表达式与 'true' 或 'false' 的比较。这种比较毫无意义，可读性也不如直接使用表达式本身或其取反。

inspection-name-java-size-zero = 大小与零比较
inspection-about-java-size-zero = 报告接收者在文件中声明为 String、集合或映射类型时，将 'size()' 或 'length()' 与零比较。'isEmpty()' 更直接地表达同一含义，且绝不会更慢。

inspection-name-java-self-assignment = 变量赋值给自身
inspection-about-java-self-assignment = 报告赋值给自身的变量或字段。该语句没有任何效果，通常本意是另一个值，例如同名的形参。

inspection-name-java-empty-if = 主体为空的 'if' 语句
inspection-about-java-empty-if = 报告主体只有一个分号的 'if' 语句。分号结束了该语句，因此无论条件如何，后面的代码块都会执行。

inspection-name-java-constant-condition = 常量条件
inspection-about-java-constant-condition = 报告 'if (true)'、'if (false)' 和 'while (false)'。永远不变的条件使某个分支成为死代码或总是执行，常见于调试之后；用作无限循环的 'while (true)' 没有问题。

inspection-name-java-duplicate-condition = 'if' 链中的重复条件
inspection-about-java-duplicate-condition = 报告在一条 'if' 与 'else if' 链中出现两次的条件。第二个分支永远不会执行，因此其中一个条件很可能有误。

inspection-name-java-print-stack-trace = 调用 printStackTrace()
inspection-about-java-print-stack-trace = 报告不带实参的 'printStackTrace()'。堆栈跟踪会写到标准错误而不是应用的日志，很容易丢失；请改为记录异常。

inspection-name-java-boxing-constructor = 已弃用的装箱构造函数
inspection-about-java-boxing-constructor = 报告 'new Integer(...)' 以及其他七种装箱类型的构造函数。它们自 Java 9 起已弃用，并且总是创建新对象，而 'valueOf' 可以复用缓存的对象。

inspection-name-java-empty-block = 空的 'finally' 或 'synchronized' 块
inspection-about-java-empty-block = 报告没有注释的空 'finally' 块或空 'synchronized' 块。空的 'finally' 什么也不做，空的 'synchronized' 块很少是有意为之。

inspection-name-java-equals-hash-code = equals() 与 hashCode() 未配对
inspection-about-java-equals-hash-code = 报告声明了 'equals(Object)' 却没有 'hashCode()' 的类，或者反过来。相等的对象必须具有相等的哈希码，否则哈希映射和哈希集合会丢失或重复它们。

inspection-name-java-string-equality = 用 '==' 比较字符串
inspection-about-java-string-equality = 报告字符串之间的 '==' 或 '!='。这两个运算符比较对象标识，因此字符相同的两个字符串仍可能不相等；请用 'equals' 比较内容。

inspection-name-java-boxed-equality = 用 '==' 比较装箱值
inspection-about-java-boxed-equality = 报告同一类型的两个装箱值之间的 '==' 或 '!='，例如两个 Integer 变量。这两个运算符比较引用，只对缓存的小数值碰巧有效。

inspection-name-java-ignored-result = 忽略了方法调用的结果
inspection-about-java-ignored-result = 报告对不可变值的调用中结果被丢弃的情况，例如 's.trim();'。值本身不会改变，因此该调用没有任何效果。

inspection-name-java-equals-incompatible = 不相关类型之间的 equals()
inspection-about-java-equals-incompatible = 报告两个永远不可能相等的值类型之间的 'equals()'，例如 String 和 Integer。结果总是 false，几乎可以肯定是错误。

inspection-name-java-array-to-string = 按引用打印数组
inspection-about-java-array-to-string = 报告直接打印、拼接或转换为字符串的数组。得到的是类型和哈希码，而不是元素；'Arrays.toString' 显示内容。

inspection-name-java-array-equals = 用 equals() 比较数组
inspection-about-java-array-equals = 报告在数组上调用的 'equals()'。数组继承按标识比较，因此元素相同的两个数组并不相等；'Arrays.equals' 比较内容。

inspection-name-java-integer-division = 浮点上下文中的整数除法
inspection-about-java-integer-division = 报告两个整数相除且结果用作浮点值的情况。小数部分在转换前就被截断，因此 'double d = 1 / 2' 的结果是 0。

inspection-name-java-redundant-cast = 冗余的类型转换
inspection-about-java-redundant-cast = 报告将变量强制转换为它在文件中声明的同一类型。该转换不改变任何东西，只会增加干扰。

inspection-name-java-field-may-be-final = 字段可以为 'final'
inspection-about-java-field-may-be-final = 报告带初始值且在文件其他位置从未被赋值的私有字段。声明为 final 可以表明它不会改变，并让编译器保证这一点。

inspection-name-java-null-dereference = 对 null 值解引用
inspection-about-java-null-dereference = 报告在仍为 null 的局部变量上调用方法或访问字段：它用 null（或可能为 null 的条件表达式）初始化，之前没有任何地方对它赋值或检查。该调用在运行时抛出 NullPointerException。

inspection-name-kotlin-ignored-result = 忽略了方法调用的结果
inspection-about-kotlin-ignored-result = 报告对不可变值的调用中结果被丢弃的情况，例如把 's.trim()' 当作语句。值不会改变，因此该调用没有任何效果。

inspection-name-kotlin-identity-equality = 对值进行标识比较
inspection-about-kotlin-identity-equality = 报告字符串或数字等值之间的 '===' 或 '!=='。标识比较说明两个引用是否指向同一对象，而不是值是否相等；请使用 '==' 和 '!='。

inspection-name-kotlin-array-equality = 用 '==' 比较数组
inspection-about-kotlin-array-equality = 报告数组之间的 '==' 或 'equals()'。数组按标识比较，因此元素相同的两个数组并不相等；'contentEquals' 比较元素。

inspection-name-kotlin-array-to-string = 按引用打印数组
inspection-about-kotlin-array-to-string = 报告被打印、放入字符串模板或用 'toString()' 转换的数组。显示的是类型和哈希码，而不是元素；'contentToString()' 显示内容。

inspection-name-kotlin-equals-incompatible = 不相关类型之间的 equals()
inspection-about-kotlin-equals-incompatible = 报告两个永远不可能相等的值类型之间的 'equals()'，例如 String 和 Int。结果总是 false。

inspection-name-kotlin-integer-division = 整数除法后转换为浮点数
inspection-about-kotlin-integer-division = 报告结果随后转换为浮点数的整数除法。转换发生时小数部分已经丢失；请先转换其中一个操作数。

inspection-name-kotlin-unused-private = 未使用的私有声明
inspection-about-kotlin-unused-private = 报告名称在文件其他位置从未出现的私有类、函数或属性。私有声明无法从其他文件访问，因此这样的声明是死代码。带注解的声明、带注解的类中的声明、重写、运算符和 'main' 不会报告。

inspection-name-kotlin-unused-declaration = 未使用的声明
inspection-about-kotlin-unused-declaration = 报告项目中没有任何地方使用的非私有 Kotlin 类、对象、函数和属性，统计范围是全项目引用索引中的 Java 和 Kotlin 文件；通过 Java getter 和 setter 使用的属性也算已使用。main 函数等入口点、带注解的声明、重写、运算符函数和数据类的属性视为已使用；请删除未使用的代码，或用 @Suppress("unused") 保留。

inspection-name-kotlin-unused-parameter = 未使用的形参
inspection-about-kotlin-unused-parameter = 报告私有函数中函数体从未提及的形参。调用方传入的值会被丢弃，这通常表示遗漏了某处使用。作为引用（'::name'）传递的函数保留其形参。

inspection-name-grazie-repeated-word = 重复的单词
inspection-about-grazie-repeated-word = 报告注释、Markdown 或文本文件中连续写了两次的同一单词。这种重复几乎总是输入错误。

inspection-name-grazie-article = 元音或辅音前的冠词
inspection-about-grazie-article = 报告以元音开头的单词前的 'a'，或辅音前的 'an'。冠词用错读起来像输入错误。

inspection-name-grazie-typo = 拼写错误
inspection-about-grazie-typo = 报告注释、Markdown 和文本文件中词典里没有的单词，并给出建议。项目词典中的单词和代码中使用的名称不会报告；可以通过快速修复将单词保存到项目词典。

inspection-name-grazie-other-variant = 另一种英语变体的拼写
inspection-about-grazie-other-variant = 报告注释、Markdown 和文本文件中按另一种英语变体（而不是所选词典的变体）拼写的单词，例如在选择 English (United Kingdom) 时出现的美式拼写。快速修复改为所选的拼写。仅当两个内置英语词典中只选择了一个时适用。

inspection-name-grazie-mixed-spelling = 英语拼写混用
inspection-about-grazie-mixed-spelling = 报告同一文件中一个单词的两种拼写里较少使用的那一种，例如 'organize' 使用更多时的 'organise'。快速修复改为另一种拼写，使全文一致。

inspection-name-properties-duplicate-key = 重复的属性键
inspection-about-properties-duplicate-key = 报告在 .properties 文件中出现多次的键。加载文件时只使用最后一个值，因此前面的值会悄悄丢失。

inspection-name-properties-missing-in-bundle = 资源包的其他文件中缺少属性
inspection-about-properties-missing-in-bundle = 报告同一资源包的其他文件中缺少的键，例如 Messages.properties 中有而 Messages_de.properties 中没有的键。该区域设置的用户会看到后备文本。

inspection-name-properties-trailing-spaces = 属性值末尾有空格
inspection-about-properties-trailing-spaces = 报告属性值末尾的空格。它们会成为值的一部分，这很少是有意的，而且在多数编辑器中不可见。

inspection-name-java-anonymous-to-lambda = 匿名类可以改为 lambda
inspection-about-java-anonymous-to-lambda = 报告函数式接口（Runnable、Comparator、java.util.function 的接口，或同一文件中只有一个抽象方法的接口）的匿名类，其唯一成员就是该方法且不使用 this 或 super。lambda 用更少的代码表达同样的意思。快速修复直接给出最短形式：单条语句用表达式 lambda，语句允许时用方法引用。

inspection-name-java-statement-lambda = 语句 lambda 可以改为表达式 lambda
inspection-about-java-statement-lambda = 报告代码块只含一条 return 语句或表达式语句且没有注释的 lambda。单独的表达式更短，读起来就是一个值。当 Runnable 与 Callable 重载可能区分两种形式时（例如 submit）不报告。

inspection-name-java-lambda-to-method-ref = lambda 可以改为方法引用
inspection-about-java-lambda-to-method-ref = 报告仅按顺序把形参传给一个方法或构造函数的 lambda，因此可以用方法引用代替。接收者必须是普通名称、this、super 或带声明类型的第一个形参；接收者中含有调用时不处理，因为方法引用只会对它求值一次。提示信息会写出该引用。

inspection-name-java-unused-declaration = 未使用的声明
inspection-about-java-unused-declaration = 报告项目中没有任何地方使用的非私有类、方法和字段。这是一项全局检查：它在“检查代码”中基于全项目引用索引运行，而不是在键入时运行。main 方法等入口点、带注解的成员、测试类以及可能实现库方法的方法视为已使用；请删除未使用的代码，或用 @SuppressWarnings("unused") 保留。
