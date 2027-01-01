### HTTP requests in the window: the Output lines and the approval of response handlers (SPEC-0046, SPEC-0096).
### protected: bundled texts only

d2-http-waiting = The response handler { $name } did not run: it runs only after you approve it for this project (Response tab).
d2-http-approved = Response handler { $name } approved for this project
d2-http-no-approvals = Scripts cannot be approved: no settings folder
d2-http-approval-not-saved = The approval was not saved: { $why }
d2-http-not-run = The response handler { $name } was not run: { $why }
d2-http-no-process = the script process cannot start
d2-http-cleared-cookies =
    { $n ->
        [one] Cleared { $n } HTTP cookie
       *[other] Cleared { $n } HTTP cookies
    }
d2-http-cleared-globals =
    { $n ->
        [one] { $n } script global
       *[other] { $n } script globals
    }
d2-http-cleared = { $cookies } and { $globals }
