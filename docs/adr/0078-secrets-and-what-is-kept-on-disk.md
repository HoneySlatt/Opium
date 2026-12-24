# 0078. Secrets, and what is kept on disk

- Status: Accepted; supersedes [0013](0013-secrets-and-what-is-kept-on-disk.md),
  [0034](0034-what-opium-is-to-become.md) and [0044](0044-navidromes-password-as-it-is-used.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what three ADRs decided between 2026-10-31 and 2026-11-10 about
the keys Opium holds to its user's accounts.

Opium holds Apple Music's `media-user-token`, SoundCloud's OAuth tokens and its bot guard's cookie, the
Navidrome server's address, user and tokens, the sign-in browsers' profiles with their cookies, the
Opium Connect keys, and the key that seals downloads. It also keeps the user's history, playlists and
settings. An audit on 2026-10-31 found secrets that could leave through error messages and stored
addresses, and files other local users could read. The [stage 1 audit](../audits/2026-11-10-stage-1.md)
(S9) found that Navidrome's password was used more than the documents said, and that the password and
the salted token, which signs in as well as the password does, crossed the network in clear when an
address was typed without a scheme.

## Decision

**Tokens are kept in files only the user can read**: written with mode `0600` into folders of mode
`0700`, aside then renamed over the old one (`desktop::backend::write_private`), under the config folder:
`apple-music/media-user-token`, `soundcloud/tokens.json` and `soundcloud/datadome`,
`navidrome/credentials.json`. The sign-in browsers' profiles, the settings, the history, the session and
the shared state are made private the same way, those made before included.

**Every token of the desktop is to move to the system's keyring** (Secret Service, Windows'
credentials), as the phone's sign-ins are already in its vault. Not built yet.

**The key that seals downloads lives in the desktop's keyring**, as one item (`downloads::keyring`,
attributes `application=opium`, `purpose=downloads`), never in a file. On the phone, sign-ins and the
downloads' key are in the app's vault, sealed with an Android Keystore key (`data/Vault.kt`).

**Navidrome's password is used, never kept**: to make Subsonic's salted token
(`md5(password + salt)`) at sign-in, and to open a session on Navidrome's own API (`POST /auth/login`),
which a playlist's cover needs, at sign-in and each time that session lapses, when the user types it
again. It is in no file, no setting and no log. The salted token and the session's token are kept with
the server's address, as the other tokens are.

**A Navidrome address typed without a scheme is reached over HTTPS**, unless it is on the local network
(a private IPv4 address, a link-local or unique local IPv6 one, `localhost`, or a name ending in
`.local`), which is reached over HTTP. A scheme typed is always followed.

**Secrets go nowhere else**:

- never printed, logged or put in an error message: SoundCloud's errors carry no address asked,
  and a station that fails says so without its signed address;
- a Navidrome cover's address is kept and shown unsigned, and signed only as it is fetched;
- an address holding a user and a password (`https://me:pass@host`) is refused;
- Apple Music's token goes to Apple's hosts only: a redirect elsewhere is refused.

**What is kept is written whole or not at all**: aside, then renamed into place, for the settings, the
session, the shared state, the downloads' manifest and the covers.

## Alternatives considered

- **Signed Navidrome addresses kept as they are**: every kept list and cover cache carried the server's
  credentials.
- **HTTPS always, unless `http://` is typed**: simplest and safest, but a server at home without a
  certificate fails until the user types the scheme, and the error shows in the frozen window.
- **HTTP kept, and written down**: the leak to a server on the internet left possible.

## Consequences

- A copy of the config folder holds tokens: a test profile copied from it is deleted after use
  (CONTRIBUTING.md).
- Anything new that holds a secret follows the same rules; a review checks errors and logs for addresses
  with tokens in them.
- Moving the tokens to the keyring needs a migration, and a fallback where no keyring answers.
- A Navidrome address kept before 2026-11-10 keeps the scheme it was given; nothing is migrated. A
  server on the internet typed without a scheme and serving HTTP only fails to connect; the user types
  `http://` to accept the risk.
- The keyring item is shared by every run on the owner's session: agents never change or delete it
  (AGENTS.md).
