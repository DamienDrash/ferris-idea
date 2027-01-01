### Test results tree

e5-test-results = Test Results
e5-test-ms = { $ms } ms
e5-test-s = { $s } s
e5-test-s-ms = { $s } s { $ms } ms
e5-test-m = { $m } m
e5-test-m-s = { $m } m { $s } s
e5-test-failed = Tests failed: { $n }
e5-test-passed = Tests passed: { $n }
e5-test-also-passed = passed: { $n }
e5-test-ignored = ignored: { $n }
e5-test-list = { $first }, { $next }
e5-test-total =
    { $total ->
        [one] { $parts } of { $total } test
       *[other] { $parts } of { $total } tests
    }
e5-test-sort-name = Sort Alphabetically
e5-test-sort-duration = Sort by Duration
e5-test-sort-run = Sort as Run
e5-test-one-passed = Test passed
e5-test-one-ignored = Test ignored
e5-test-one-failed = Test failed
