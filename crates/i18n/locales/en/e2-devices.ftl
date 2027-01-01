### Paired devices and the remote access widget (SPEC-0369).

devices-days =
    { $n ->
        [one] { $n } day
       *[other] { $n } days
    } ago
devices-access =
    { $n ->
        [0] Remote access: waiting
        [one] Remote access: { $n } device connected
       *[other] Remote access: { $n } devices connected
    }
