### HTTP заявки в прозореца: редовете в Изход и одобряването на обработчици на отговори (SPEC-0046, SPEC-0096).
### needs native review

d2-http-decoded-from = , { $size } декодирани от { $codings }
d2-http-then = после
d2-http-status = { $method } { $url } → { $status } { $reason }{ $class } · { $millis } мс · { $size } байта{ $decoded }
d2-http-client-error = грешка на клиента
d2-http-server-error = грешка на сървъра
d2-http-binary = ({ $size } байта двоични данни)
d2-http-not-decoded = ({ $size } байта, кодиране { $coding }, недекодирани)
d2-http-cut = (отрязано след { $size } декодирани байта: { $limit })
d2-http-damaged = (кодираното съдържание е повредено, { $why }: преди това място са декодирани { $size } байта)
d2-http-handler-summary =
    { $n ->
        [one] Обработчик { $name }: { $n } тест, { $failed } неуспешни · { $millis } мс
       *[other] Обработчик { $name }: { $n } теста, { $failed } неуспешни · { $millis } мс
    }
d2-http-log = журнал: { $line }
d2-http-globals-set = зададени глобални: { $names }
d2-http-stopped = спрян: { $why }
d2-http-unresolved = Неразрешени променливи: { $names }
d2-http-not-sent = Не е изпратено: { $why }
d2-http-no-request = В този файл няма заявка
d2-http-all-requests = Всички заявки · { $n }
