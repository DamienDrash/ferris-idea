### Added
- `ferris-idea serve --add-person <name>` and `--enrol <person id>` give a server its first people: the owner of the state folder gets a one-time code, valid for an hour, with which the person registers a passkey; `--people` lists them (SPEC-0385) (#PR)
- `ferris-idea serve --passkeys <person id>` lists a person's passkeys, `--remove-passkey <person id> <passkey>` removes the one of a lost device and `--remove-person <person id>` a person; a running server ends their sessions within a second (SPEC-0385) (#PR)
