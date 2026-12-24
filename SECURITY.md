# Security

## Reporting a vulnerability

Report it privately, through GitHub: the repository's **Security** tab, then **Report a
vulnerability**, or [this form](https://github.com/HoneySlatt/Opium/security/advisories/new). Do not
open a public issue for it.

Say what is affected (the desktop app, the phone's, the commit), how to reproduce it, and what it
lets someone do. Never include a token, a password, a cookie or a decrypted song: say where it
appears instead. The owner answers as soon as they can; there is no bounty.

## What is supported

Opium is not released yet: fixes land on `main`, and only its latest commit is supported.

## What matters most

- **The accounts**: a sign-in's token, the downloads' key or the Navidrome credentials readable by
  another user of the machine, printed, or sent anywhere but to its own service
  ([ADR-0078](docs/adr/0078-secrets-and-what-is-kept-on-disk.md)).
- **Opium Connect**, which listens on the local network and is reached through relays: anything a
  device that is not paired can read or do, or a paired one beyond what pairing gives it
  ([ADR-0076](docs/adr/0076-opium-connect-at-home-and-away.md)).
- **What Opium reads from outside**: the services' and lyrics sites' answers, protected files, music
  files and their tags, what paired devices send, themes, settings. A damaged or hostile one must
  give an error, never a crash, a hang, memory exhausted or code run
  ([ADR-0067](docs/adr/0067-the-quality-bar.md); how it is tested:
  [ADR-0064](docs/adr/0064-the-parsers-of-untrusted-data-fuzzed-two-ways.md)).
- **The Widevine CDM**, a program of the browser's that Opium loads into its own process
  ([ADR-0063](docs/adr/0063-the-widevine-cdm-borrowed-and-driven-from-one-thread.md)): anything that
  makes Opium load another file in its place. A flaw in the CDM itself goes to its maker.

What is already known to fall short is in the [debt](docs/debt.md).
