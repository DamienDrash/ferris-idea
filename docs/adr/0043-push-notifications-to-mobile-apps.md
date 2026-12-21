# ADR-0043: Push notifications to the mobile apps while they are closed

- **Status:** accepted · **Version:** 2 · **Date:** 2026-12-16 · the Project Owner approved push
  notifications while the app is closed on 2026-12-16 („freigegeben"), as part of P5 (agent
  cockpit) of SPEC-0382, with the rules of this ADR (v1). v2: his decision on question 57 of the
  same day: Android uses UnifiedPush first, with a self-hosted ntfy distributor; no Firebase or FCM
  for now, FCM stays a later optional addition
- **Related:** [ADR-0025](0025-network-security-for-remote-connections.md) (threats T1–T3, every
  remote path encrypted and authenticated), [ADR-0040](0040-self-hosted-relay.md) (the optional
  relay of the user's own), [ADR-0029](0029-mobile-rust-core-native-ui.md),
  [SPEC-0324](../specifications/SPEC-0324-remote-control.md) (paired devices and their rights),
  [SPEC-0326](../specifications/SPEC-0326-mobile-core-and-ios-client.md) behaviour 65 (notices
  while the app is open), SPEC-0382 (mobile IDE, reserved) P5

## Context

An agent session on the host may need a person: a permission question, a finished change set, a
failed run. While the app is open it shows these as notices over the paired channel (SPEC-0326
behaviour 65). While it is closed, iOS and Android end its network connections within seconds;
only a push service (Apple Push Notification service on iOS; on Android a UnifiedPush distributor
or Firebase Cloud Messaging) can
wake it. Using them brings three risks:

- **Content at third parties.** A push payload passes Apple's or Google's servers and is stored
  there until delivered; whatever it says, file names, code, agent text or host names, leaves the
  encrypted path of ADR-0025.
- **Keys on the host.** Sending a push needs the provider's key (an APNs key, a Firebase service
  account). On every host it would be a long-lived credential for the whole app, copied to every
  computer and server a user pairs.
- **A project-run service.** A push service run by the project would see which devices belong to
  which hosts and when they are woken; the Project Owner excluded project-run services for remote
  paths (ADR-0040).

## Options

| Option | Content outside the encrypted channel | Provider key held by | Verdict |
|---|---|---|---|
| (a) The host sends the push with the content in the payload | everything in the notice | every host | rejected: content at Apple and Google, keys on every host |
| (b) The host sends a content-free push itself | none | every host | rejected: a long-lived app credential on every host |
| (c) **A small self-hostable push relay sends a content-free wake-up; the app fetches the details over the paired channel** (chosen) | an opaque random id and the time | the relay only | **chosen** |
| (d) No push; notices only while the app is open | none | nobody | kept as the default and as the fallback |

## Decision

1. **No content in a push.** A push carries only an opaque wake-up: a random 128-bit id that is new
   for every push and means nothing outside the device that receives it, and nothing else. No file
   names, code, agent text, host names, project names, counts or kinds. The text the person sees
   is shown as a generic notice ("Ferris IDEA: something needs you") until the app, woken, fetches
   the details from the host over the existing encrypted paired channel (ADR-0025) and replaces it
   with the real notice on the device (iOS: Notification Service Extension; Android: the message
   handler). If the host cannot be reached, the generic notice stays.
2. **The host holds no push keys.** A small relay, `ferris-idea-push`, holds the APNs key of the app
   build it serves (and, once FCM is added, its Firebase credentials). It knows, per
   registration, only a device's push token (on Android: its UnifiedPush endpoint) and a per-pairing random id (128 bits, made by the device at pairing, unrelated to
   the device's or the host's keys); it keeps no names, no hosts, no content and no logs of ids
   beyond what delivery needs. The host asks the relay to wake "pairing id X"; the relay maps X to
   the token and sends the content-free push.
3. **The host-to-relay hop is authenticated and encrypted** like every remote path (ADR-0025):
   the same hybrid Noise handshake as ADR-0040's relay, the relay's key pinned on the host, the
   host's key on the relay's allow list for that pairing id. A host can wake only the pairings it
   registered; a stolen pairing id alone wakes nothing.
4. **Self-hostable, optional, off by default.** The push relay is a program of its own that the
   user (or their organisation) runs, with their own APNs key for their own app build and, for
   Android, their own ntfy server. Without a push relay everything works as today: notices only while the app is open.
   The project ships no relay address. Rate limits on the relay (per pairing id) keep a broken or
   hostile host from flooding a phone.
5. **Android: UnifiedPush first (v2).** The app registers with a UnifiedPush distributor on the
   phone, by default the ntfy app connected to the user's self-hosted ntfy server; the endpoint it
   receives is stored on the push relay in place of a token. The relay posts the content-free
   wake-up to that endpoint over HTTPS only, encrypted end to end with Web Push message encryption
   (RFC 8291) to keys the app made at registration, so neither the ntfy server nor the network sees
   even the random id. No Google service is involved, and a phone without Google services works.
   Firebase Cloud Messaging is not used for now; it may be added later as an optional second way,
   under the same payload rule. The endpoint URL is a capability and is treated like a token:
   never logged, deleted with the pairing.
6. **Off per device and per kind.** The person switches notifications off per paired device and
   per kind (permission questions, finished change sets, failed runs, finished runs) in the app; the
   choice is kept on the phone and sent to the host, which then asks for no wake-up of that kind.
   Revoking a device's pairing (SPEC-0324) deletes its registration on the relay.
7. **Provider accounts are the Project Owner's.** The APNs key and the explicit App ID
   `dev.ferrisidea.mobile` with Push (Apple Developer account) for the official builds are
   created by the Project Owner, and so would a Firebase project be if FCM is added later; no
   agent creates them. The official key is topic-specific (limited to `dev.ferrisidea.mobile`, so
   it cannot reach the account's other apps) and for the production environment only; debug builds
   use the APNs sandbox, for which a second key, equally topic-specific, is created by the Project
   Owner when P5 needs it for hand tests. Keys are referred to only by their password manager entry
   name, and their secrets live only in the protected release environment, never in the
   repository.

## Consequences

- Apple sees only that an iPhone was woken, and when; on Android the user's own ntfy server sees
  only that an encrypted message passed for an endpoint; Google sees nothing;
  the relay operator sees only which pairing ids wake which tokens or endpoints, and when. None of
  them sees content.
- A woken app needs the host reachable (local network, SSH tunnel or ADR-0040's relay) to show
  details; otherwise the person sees the generic notice and opens the app later.
- iOS limits the time a Notification Service Extension may run (about 30 seconds); the fetch
  through the paired channel must fit, or the generic notice stays.
- One more program to run for users who want pushes; those who do not lose nothing.
- The specification follows in SPEC-0382's P5 version; until then nothing is sent.
