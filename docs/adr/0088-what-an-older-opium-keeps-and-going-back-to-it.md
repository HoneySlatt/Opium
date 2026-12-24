# 0088. What an older Opium keeps, and going back to one

- Status: Accepted; supersedes in part [0087](0087-the-files-formats-and-versions.md) (what an older
  build keeps, and going back to one)
- Date: 2026-12-24

## Context

[ADR-0087](0087-the-files-formats-and-versions.md) lets a newer build add a field, a service or a value
without raising a file's version, because an older build keeps what it does not know. The review that
closed its milestone found where that was not so: a few small objects dropped an added field; a field
added to a row that two devices already had never reached the other one; and a session the older build
cannot show was replaced by its empty queue. It also found what putting an older copy back costs: the
downloads made since were swept, and a device forgotten since was paired again.

No later build can repair these from its side, so the rule is set before this build is the older one.

## Decision

**A version goes up only when an older build would get the file wrong**: a field that changes meaning or
shape, or goes away, or one added to an object closed to additions (below). Any other addition (a
field, a service, a codec) does not raise it: an older build keeps what it does not know, and writes it
back.

- The shared state's rows, the downloads' entries and the pairings have types of their own
  (`opium_core::kept`), apart from the types the apps show. An unknown field, service or value stays in
  them as read. So it does in a dated value (a name, a place, a setting) and in a service's count.
- **Three objects are closed to additions**: a stamp (`at`, `device`); a song taken out of a playlist
  (`removed`); a playlist deleted (`deleted`). What would be said of a change is added beside its stamp.
- A song made a row again (played, queued, added to a playlist, downloaded) keeps what the older rows of
  it say. What was said of an id, a cover, an encoding or a file is not carried to another one.
- A song of a service the build does not know is kept and not shown. A last session holding one is not
  shown either, and stays until music is played on this device: an app opened and closed does not
  replace it.
- Of one row, two devices keep all that either says. Where they say two things of one field neither
  knows, both keep the one with the later stamp, else the greater as text, whatever the order they
  meet in.

**Going back to an older build means putting back the copies** the newer one left (`<name>.v<version>`).
They hold what was there at the update, so what was done since is not in them, and for two files that
matters:

- **the downloads**: the songs downloaded since are not in the list, and stay on the disk. The store
  knows a copy put back by the copy still beside it, or by a sealed song newer than the list, and from
  then on sweeps no sealed file it cannot name;
- **the pairings**: a device forgotten since is paired again. Nothing in the copy can tell, so the
  message that refuses a newer profile says to forget it again.

## Alternatives considered

- **Every object open to additions**: a stamp is repeated for each song of each playlist and orders
  every change, and what is taken out would grow for ever with what was said of it.
- **Closing the dated values too**: no code to write, but one more trap for whoever adds a field, for a
  few percent of the time a large library takes to load.
- **No copy of the pairings, as of the sign-ins**: going back would then mean pairing every device again,
  where forgetting one again is a click.
- **Songs' files moved aside at each conversion**: gigabytes moved for a case the list's date tells.

## Consequences

- A leftover sealed file, left by a removal or a download cut short just before the list was saved, may
  be taken for a song of another list and kept for good. It costs its size on the disk.
- A song read back from a list put aside, then removed, stays removed: once read, that list is renamed
  `manifest.read-back.json`.
- Whoever adds a field asks first which object it goes in; the tests of `formats/` mark every open
  object with an unknown field, and fail if one drops it.

## Validation and reconsideration

Tests give each open object an unknown field and find it again on the disk and on a second device, in
both orders; open an older app and close it over a session it cannot show; put back an older list of
downloads, renamed or copied. Reconsider if a closed object needs an addition: its file then goes up a
version.
