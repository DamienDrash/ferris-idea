### HTTP requests in the window: the Output lines and the approval of response handlers (SPEC-0046, SPEC-0096).

d2-http-decoded-from = , { $size } decoded from { $codings }
d2-http-then = then
d2-http-status = { $method } { $url } → { $status } { $reason }{ $class } · { $millis } ms · { $size } bytes{ $decoded }
d2-http-client-error = client error
d2-http-server-error = server error
d2-http-binary = ({ $size } bytes of binary data)
d2-http-not-decoded = ({ $size } bytes, content coding { $coding }, not decoded)
d2-http-cut = (cut after { $size } decoded bytes: { $limit })
d2-http-damaged = (the coded body is damaged, { $why }: { $size } bytes were decoded before that place)
d2-http-handler-summary =
    { $n ->
        [one] Response handler { $name }: { $n } test, { $failed } failed · { $millis } ms
       *[other] Response handler { $name }: { $n } tests, { $failed } failed · { $millis } ms
    }
d2-http-log = log: { $line }
d2-http-globals-set = globals set: { $names }
d2-http-stopped = stopped: { $why }
d2-http-unresolved = Unresolved variables: { $names }
d2-http-not-sent = Not sent: { $why }
d2-http-no-request = No request in this file
d2-http-all-requests = All requests · { $n }
