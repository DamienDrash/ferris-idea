### Gekoppelte Geräte und das Widget für den Fernzugriff (SPEC-0369).
### needs native review

devices-days =
    vor { $n ->
        [one] { $n } Tag
       *[other] { $n } Tagen
    }
devices-access =
    { $n ->
        [0] Fernzugriff: wartet
        [one] Fernzugriff: { $n } Gerät verbunden
       *[other] Fernzugriff: { $n } Geräte verbunden
    }
