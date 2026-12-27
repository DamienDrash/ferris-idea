# Upgrading Ferris IDEA

> **Draft for 2.0.** Version 2.0 is **Planned** and there is no beta yet. This page collects what is
> already decided. Do not use it to upgrade a real installation. Lines marked *open* are filled in
> before the release. The plan is [ADR-0046](adr/0046-version-2-0.md).

## From 1.x to 2.0 in short

- 2.0 removes no interface that [STABILITY.md](STABILITY.md) lists as stable.
- Upgrade the desktop or server first, phones second.
- Make a backup first. For a server, that includes its keys.
- There is no required version in between: the last 1.x version leads directly to 2.0.

## Before you upgrade

1. Update to the last 1.x version and start it once.
2. Read "Changed" and "Security" of the 2.0 release notes (*open*).
3. Save and commit your work, then quit Ferris IDEA on every window.
4. Copy your settings folder. It is `$FERRIS_IDEA_CONFIG_DIR` if you set it, else
   `$XDG_CONFIG_HOME/ferris-idea`, else `~/.config/ferris-idea`. The copy can contain agent rights and
   host names; keep it readable only for you.
5. Check the download as [SECURITY.md](../SECURITY.md#verifying-a-download) describes.

Passwords and keys are in the system keychain and are not part of the folder. They stay where they are.

## Desktop

| What | What happens in 2.0 | What you do |
|---|---|---|
| Settings | Planned: 2.0 reads your 1.x settings and keeps a complete copy before its first change | nothing |
| Agent rights and trusted projects | keep their form | nothing |
| Project files in `.ferris-idea/` | keep their format, so a team can mix 1.x and 2.0 | nothing |
| Local history | stays readable | nothing |
| MCP clients and scripts | tool names, arguments and rights stay | replace older capability ids, see below |

### Try a beta beside 1.x

Give the beta its own settings folder, so that it does not touch the one of 1.x:

```sh
FERRIS_IDEA_CONFIG_DIR="$HOME/ferris-idea-beta" ferris-idea ui <folder>
```

Use a copy of the project: both versions write to its `.ferris-idea/` folder. The system keychain is
shared by both versions. How to install both programs side by side: *open*.

## Self-hosted server

The self-hosted server is Experimental. These steps are the plan, not tested instructions.

1. Tell the people who use the server, and stop it.
2. Back up these parts together, while the server is stopped:
   - the configuration file and the TLS files it names;
   - the whole data folder (`server.data_dir`);
   - the keys: the key store of the account, or the service's state directory and credentials.
3. Replace the program with the one of the new release, and check its checksum.
4. Start the server and read its start summary. Sign in, open a project, check the audit log.

**An export is not a backup.** `ferris-idea-serve export` leaves out keys and secrets on purpose. Use
it to move an organisation to another server. The command to import it is Planned.

**Do not put back the data folder alone.** The server refuses people data that is older than its key
store remembers, and it reports a shortened audit log.

`ferris-idea-serve --deprecations` lists announced removals with their dates.

## Phones and other paired devices

- Your pairing stays valid. You do not pair again.
- An older app works with a newer desktop or server.
- A newer app may refuse an older desktop or server and says what to update. Nothing is changed then.
- The browser client always comes from the server, so both have the same version.

## Older capability ids

Some capability ids were replaced in 1.x. The older ones answer with a note that names the new one.
They keep working **until 2027-06-07 or 2027-06-14 at least**; the note names the day. MCP tool names
did not change.

```sh
ferris-idea capabilities <id>    # shows the current id and the day
```

## Going back to 1.x

*Open: each way is tested before 2.0 is released.*

- **Desktop:** quit Ferris IDEA, put the copy of the settings folder back, start 1.x. Do not start 1.x
  with settings that 2.0 has changed: it refuses a file of a newer format.
- **Projects:** nothing to do.
- **Server:** restore all parts of the backup together, with the program that wrote them. Work done
  after the backup is lost unless you save it first. The restore command is Planned.
- **Phones:** nothing to do for the pairing. A newer app may need the matching older version.

## Support of 1.x

Proposed: after 2.0, the last 1.x version gets fixes for security and data loss for six months. The
end date will be in [SECURITY.md](../SECURITY.md). Until then, only the latest release is supported.

## Known problems

*Open: filled during the beta.*
