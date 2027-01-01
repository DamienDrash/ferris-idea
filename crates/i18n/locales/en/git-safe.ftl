### Questions about losing text and letting Git use a secret (SPEC-0231, SPEC-0281, SPEC-0353).
### protected: bundled texts only

git-vault-question =
    { $op ->
        [push] Use the vault entry “{ $name }” for Push?
        [fetch] Use the vault entry “{ $name }” for Fetch?
        [update] Use the vault entry “{ $name }” for Update?
        [reset-upstream] Use the vault entry “{ $name }” for Reset?
        [clone] Use the vault entry “{ $name }” for Clone?
       *[other] Use the vault entry “{ $name }” for Git?
    }
git-vault-detail =
    { $op ->
        [push] Ferris IDEA gives its value to this one Git command for { $destination } only: a password once through its credential helper, an SSH key through a private agent that signs once. Key files your SSH settings name for the host may be tried after it. Your own credential helpers and SSH agent are not asked during this command. Deny runs Push without it.
        [fetch] Ferris IDEA gives its value to this one Git command for { $destination } only: a password once through its credential helper, an SSH key through a private agent that signs once. Key files your SSH settings name for the host may be tried after it. Your own credential helpers and SSH agent are not asked during this command. Deny runs Fetch without it.
        [update] Ferris IDEA gives its value to this one Git command for { $destination } only: a password once through its credential helper, an SSH key through a private agent that signs once. Key files your SSH settings name for the host may be tried after it. Your own credential helpers and SSH agent are not asked during this command. Deny runs Update without it.
        [reset-upstream] Ferris IDEA gives its value to this one Git command for { $destination } only: a password once through its credential helper, an SSH key through a private agent that signs once. Key files your SSH settings name for the host may be tried after it. Your own credential helpers and SSH agent are not asked during this command. Deny runs Reset without it.
        [clone] Ferris IDEA gives its value to this one Git command for { $destination } only: a password once through its credential helper, an SSH key through a private agent that signs once. Key files your SSH settings name for the host may be tried after it. Your own credential helpers and SSH agent are not asked during this command. Deny runs Clone without it.
       *[other] Ferris IDEA gives its value to this one Git command for { $destination } only: a password once through its credential helper, an SSH key through a private agent that signs once. Key files your SSH settings name for the host may be tried after it. Your own credential helpers and SSH agent are not asked during this command. Deny runs Git without it.
    }
git-vault-deny = Deny
git-vault-once = Allow Once
git-vault-session = Allow for This Session
git-switch-cancel = Cancel
git-switch-aside = Put my changes aside, switch, bring them back
git-switch-both = Show both versions
git-switch-question =
    { $count ->
        [one] Not switched: { $files } has changes here and another version on '{ $branch }'
       *[other] Not switched: { $files } have changes here and another version on '{ $branch }'
    }
git-db-keeps-title = The database keeps the change
git-safe-configurations = Safe mode: this project is not trusted, so its configurations are read-only and nothing starts (Trust Project… in the banner).
git-safe-trusted-already = The project is not in safe mode: it is trusted already
git-unsafe-ask-already = Unsafe changes already ask before running
git-unsafe-ask-again = Unsafe changes ask again before running
git-run-not-kept = Started once; could not keep the permission: { $why }
git-run-asks-again = { $name } will ask again before it starts
git-run-not-revoked = Could not revoke: { $why }
git-plugin-starts = Plugins cannot start programs. Ferris IDEA starts exactly this, without a shell:
git-plugin-press-yourself = Keys sent by a program do not decide this: press the key yourself
git-plugin-run-keys = ↑↓ or Tab choose · Enter confirms · Escape cancels
git-plugin-grants = Grants are kept per plugin and host; revoke them in Settings › Plugins.
git-plugin-cancel = Cancel
git-plugin-allow = Allow and connect
git-plugin-network-keys = Tab or ←→ choose · Enter confirms · Escape cancels
