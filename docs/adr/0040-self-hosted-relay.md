# ADR-0040: Optional self-hosted relay for remote access

- **Status:** accepted · **Version:** 1 · **Date:** 2026-12-14 · the Project Owner decided on
  2026-12-04 (PO-STATUS, decisions of 2026-12-04 item 1): the local network and SSH stay the
  standard paths; a relay is wanted as an **optional** feature, a program of its own that the user
  hosts, off by default, end to end encrypted, never holding keys and never run by the project
- **Related:** [ADR-0025](0025-network-security-for-remote-connections.md) §1b, §1c, §5, §7, §8, §9
  (this ADR amends §7), [SPEC-0324](../specifications/SPEC-0324-remote-control.md) v5 behaviours
  7a–7h, [SPEC-0321](../specifications/SPEC-0321-every-host.md),
  [REMOTE_AND_MOBILE.md](../architecture/REMOTE_AND_MOBILE.md) section M16 item 2

## Context

M16.2 names three connection paths for a paired device: the local network, an SSH tunnel and
optionally a relay of the user's own. The first two exist (SPEC-0324 behaviours 5–7). They fail
when neither side can reach the other: both behind NAT, no SSH account on the host, a phone on a
mobile network. A relay both sides can reach closes that gap. ADR-0025 §7 set the frame (the relay
forwards opaque frames, holds no session keys, may require an access token) and left the details to
the M16 spec. This ADR settles them.

Threat T3 of ADR-0025 is a compromised relay: it may see addresses, timing and sizes, and drop,
delay, reorder or replay frames, but must not read or change content, impersonate an endpoint or
keep a session alive after revocation. A second concern is the hop between an endpoint and the
relay itself: a bearer token or a rendezvous id sent in clear would be a credential and metadata in
plain text on the network, which ADR-0025 rules out for every remote path.

## Options

| Option | Hop endpoint–relay | Who may use the relay | New secret | Verdict |
|---|---|---|---|---|
| (a) Plain TCP, 128-bit rendezvous id, optional bearer token (ADR-0025 §7 as written) | plain text: token and rendezvous id readable and replayable by anyone on the path | whoever knows or sniffs the token | yes, a token on every endpoint | rejected: a credential in clear text; a sniffed rendezvous id lets a stranger occupy the slot |
| (b) TLS to the relay with a certificate, token inside | encrypted, relay authenticated by X.509 | token holders | token, plus certificate handling | rejected: brings back X.509 and pinning overrides that ADR-0025 §1b avoided |
| (c) **The same hybrid Noise `XKpsk3` handshake to the relay, relay key pinned, endpoint keys on the relay's allow list** (chosen) | encrypted and mutually authenticated, post-quantum hybrid like every paired channel | only endpoints whose static keys the operator listed | none | **chosen** |
| (d) A third-party rendezvous or TURN service | — | — | account | rejected: the Project Owner excluded third-party and project-run services |

## Decision

1. **A program of its own, off by default.** The relay is `ferris-idea-relay`, built from
   `crates/pairing`. The project never runs one and ships no relay address; nothing in Ferris IDEA
   uses a relay until the user names one for a host and for a device. A relay is optional; the
   local network and SSH stay the standard paths.
2. **The hop is a paired channel.** Each endpoint (the host's `serve --pair` and the device)
   connects to the relay over TCP and runs the hybrid `Noise_XKpsk3_25519_ChaChaPoly_BLAKE2s` with
   ML-KEM-1024 of ADR-0025 §1b, §1c with the prologue roles `endpoint>relay`. The endpoint pins the
   relay's static key, which the user copies from the relay's start line; the endpoint
   authenticates with its own long-term static key. The relay accepts only keys on its **allow
   list** (a file the operator edits, 0600 in a 0700 folder, one hex key per line) and checks it on
   every handshake and once a second for live connections: a key taken off the list loses its
   waiting and relayed connections within a second. There is no access token and no other
   relay credential, so there is no new secret to store or leak.
3. **Rendezvous by key.** The host's hop says `wait`; the relay files it under the host's static
   key, which the hop handshake proved. A device's hop says `to <host key>`; the relay joins it with
   one waiting hop of that host when both keys are on the allow list, answers `go` to both, and from
   then on copies bytes between the two hops. The random, rotating rendezvous id of ADR-0025 §7 is
   dropped: on an authenticated, encrypted hop it would hide nothing from the relay that the hop
   keys do not already tell it, and an observer on the network sees neither.
4. **End to end through the relay.** Inside the joined hops the host and the device run their own
   handshake (`XXpsk3` for pairing, `XKpsk3` later) and channel exactly as over TCP or `ssh -W`,
   with the same pins. The relay holds no session key and sees only the inner ciphertext
   (SEC-12); a changed, dropped or reordered inner message fails decryption and closes the
   session (ADR-0025 §8).
5. **Limits.** The relay keeps the time and rate limits of ADR-0025 §8 for its own handshakes (10 s,
   10 attempts per address and minute, back-off 1 s doubling to 5 minutes), at most 4 waiting hops
   per host key and 16 joined sessions per key; a device whose host has no waiting hop gets `none`
   and the connection closes. Hops carry heartbeats and close after 45 s of silence. It listens on
   loopback unless started with `--allow-network`, like `serve --pair`.
6. **What a relay learns** (stated, not hidden; padding is not planned, ADR-0025 §7): the network
   addresses of both endpoints, their static public keys (and so which device talks to which host),
   when and for how long, and the sizes and timing of the inner messages. It never learns content,
   file names, project names, rights, the pairing code or any session key, and it cannot
   impersonate an endpoint: the inner handshake pins the other side's key.
7. **Host side.** `serve --pair` with a relay keeps two waiting hops at the relay and opens a new one
   for each that turns into a session; after a failure it waits 1 s, doubling to 5 minutes. The
   loopback listener stays as before; no inbound port is needed and `--allow-network` is not
   implied. Sessions through the relay go through the same pairing window, pins, rights, audit and
   revocation as any other connection; the host counts them as one source for its rate limit.
8. **Discovery stays off.** No relay announces hosts or projects, and the local network has no
   discovery (ADR-0025 §5 unchanged).

## Consequences

- No new dependency: the relay reuses the Noise module, the channel, the key file rules of
  ADR-0025 §3a (SEC-16) and the listener of `crates/pairing`.
- Every relayed byte is encrypted twice (the hop and the end-to-end channel). The cost is one more
  handshake per connection and 19 bytes per message; established sessions are unaffected otherwise.
- A device must be on the relay's allow list before it can pair through the relay; the operator adds
  its public key (shown by the device side, SPEC-0324 v5 behaviour 7f).
- ADR-0025 §7 is amended by decision 3: the relay authenticates endpoints by their keys instead of a
  token, and the rendezvous is the host's key instead of a rotating random id.

## Revision

- **v1 · 2026-12-14** — first version.
