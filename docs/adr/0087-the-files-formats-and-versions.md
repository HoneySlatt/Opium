# 0087. The files' formats and versions

- Status: Accepted; supersedes in part [0086](0086-the-five-milestones-left-built-while-opium-waits.md)
  (the formats' conventions); superseded in part by [0088](0088-what-an-older-opium-keeps-and-going-back-to-it.md)
  (what an older build keeps, and going back to one) and [0089](0089-the-copies-of-what-the-user-clears-deleted.md)
  (the copies made before a conversion)
- Date: 2026-12-24

## Context

Opium keeps the user's history, playlists, pairings, downloads and settings in files of its own. The
[audit of 2026-11-17](../audits/2026-11-17-architecture.md) found that only the downloads' manifest
said its version, and that a build older than a file lost what it did not know: a history row of a
new service was deleted (DON-2), a new field dropped (DON-6), a whole file put aside for one unknown
value (DON-1, DON-2). The names in the files were Rust's own, so that renaming a type would have
changed them (DON-5).

[ADR-0086](0086-the-five-milestones-left-built-while-opium-waits.md) set that each file carries its
version, that a newer profile is refused, and that a cache of another version is thrown away. It left
open what a newcomer asks next: when a version changes, where backups go, which files carry none, and
what the phone does. The owner decided these four on 2026-12-24.

## Decision

**Every structured file Opium writes says its version**, as its first key: `version`. A file without
one is at version 1, the format of every file written before this ADR.

**A version goes up only when an older build would get the file wrong**: a field that changes meaning
or shape, or goes away. An addition (a field, a service, a codec) does not raise it, because an older
build keeps what it does not know and writes it back:

- the shared state's rows, the downloads' entries and the pairings have types of their own
  (`opium_core::kept`), apart from the types the apps show. An unknown field, service or value stays
  in them as read;
- a song of a service the build does not know is kept and not shown;
- two devices that hold different values of a field neither knows keep the one with the later stamp,
  whatever the order they meet in.

**A profile from a newer Opium is refused, and nothing in it is written.** Every file's version is
read before anything else, by the core. The message names the file, and says to update Opium or to put
the backups back:

- the desktop says it on the terminal and ends before its window opens;
- the phone's app stops as it starts, the reason in Android's log. Android already refuses to install
  an older app over a newer one, unless a computer forces it.

**A file at an older version is read, and converted when it is next written.** Its old bytes are first
copied beside it, as `<name>.v<version>` (then `.1`, `.2`… if taken), readable by the user alone. If the
copy cannot be made, the file is not written. Opium never deletes these copies; going back to an older
build means putting them back. Files that hold a sign-in get no copy, as a sign-out must leave none:
signing in again makes them anew.

**A cache at another version is thrown away and read again.** What cannot be read again is no cache: the
dates the user's files joined the library are kept in `files-added.json`, in the config folder.

**Some files carry no version**: a single raw value (Apple Music's token, SoundCloud's cookie, a lock);
what the phone's vault holds, sealed one value at a time; the phone's settings, which Android keeps key
by key; themes, which users write; pictures; `exit.log`. If one must change shape, it takes a new
name.

**Names in files are spelt out in the code**, never taken from a type's debug form. The files the first
versions wrote are kept in each crate's `formats/`, and tests hold every build to reading them.

**A downloads' manifest put aside is read back**: at the next opening, each of its songs whose sealed
file is still there, and that the new manifest does not name, returns to the list. Its subscriptions'
confirmations do not: a sign-out may have ended them since.

## Alternatives considered

- **A version raised at every change**: no judgement needed, but the smallest new field would lock an
  older build out of the profile.
- **The last backup only, or one folder of backups for each update**: the first allows one step back
  only; the second needs one central step that converts every file at start, where each part of Opium
  now looks after its own.
- **A version in every file, tokens included**: one rule, but sign-ins converted, with a risk of
  signing in again, though they are to move to the system's keyring (ADR-0078).
- **The phone opening without saving**: it would look as if everything was lost.
- **Unknown rows held as raw JSON**: simpler types, but nothing would say what a row holds, and a
  playlist of 100,000 songs would be held twice.

## Consequences

- Whoever changes a kept type judges whether the change is an addition. The tests on `formats/` fail
  at any change to what is written, which forces the question.
- A new field of the shared state holds its own stamp (`Latest`), or devices that do not know it can
  only pick one value by an arbitrary, though equal, rule.
- A new part of the shared state as a whole is kept on disk by an older build but neither merged nor
  sent on.
- Builds from before this ADR check nothing: given a newer profile, they lose what they do not know.
- The first start after this ADR reads the library's lists again, as the caches gain a version.
- Recent searches on the phone and first-seen times go to version 2, their first shape having no room
  for a version.

## Validation and reconsideration

Tests in each crate read every version of its files, pass an unknown service, field and value through
unchanged, and give a newer profile to the start, which leaves every file as it was. Ask the owner
again if a version has to go up for a third time in one file, or if backups come to weigh more than
the files they stand for.
