### 测试结果树
### needs native review

e5-test-results = 测试结果
e5-test-ms = { $ms } 毫秒
e5-test-s = { $s } 秒
e5-test-s-ms = { $s } 秒 { $ms } 毫秒
e5-test-m = { $m } 分钟
e5-test-m-s = { $m } 分 { $s } 秒
e5-test-failed = 失败的测试：{ $n }
e5-test-passed = 通过的测试：{ $n }
e5-test-also-passed = 通过：{ $n }
e5-test-ignored = 忽略：{ $n }
e5-test-list = { $first }，{ $next }
e5-test-total =
    { $total ->
       *[other] { $parts }，共 { $total } 个测试
    }
e5-test-sort-name = 按字母顺序排序
e5-test-sort-duration = 按时长排序
e5-test-sort-run = 按运行顺序排序
e5-test-one-passed = 测试通过
e5-test-one-ignored = 测试已忽略
e5-test-one-failed = 测试失败
