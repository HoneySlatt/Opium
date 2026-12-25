# 0098. One rule for every list

- Status: Accepted
- Date: 2026-12-25

## Context

Lists are applied as they arrive (audit [ARC-3](../audits/2026-11-17-architecture.md)). An older one can
replace a newer one, a partial search the complete one, and a read begun before the user's change can put
the old state back.

An empty answer follows no single rule. A service that had songs and answers with nothing may be right, the
user having emptied the list elsewhere, or wrong: Apple Music answers 404 for some empty collections, which
Opium reads as empty, and any service may fail in a way that reads so; whether a Navidrome server that has
lost its disk does was not checked. The desktop never believes it for the songs, and for the other lists of
Apple Music and SoundCloud but the playlists; it believes it at once for the playlists and Navidrome's other
lists. The phone always believes it.

## Decision

**A list says what it is**: its items, whether they are kept from before or fresh, whether they are whole,
whether it is being read, and the last problem. This holds for the library's lists, the playlists, the pages
and the searches, on both apps.

**Only the newest read of a list, or of a search, applies.** A read whose part of a search is late never
takes away what a fuller one brought.

**A fresh list takes the place of the one shown once it is whole.** On a first read, with nothing to show,
pages show as they come. A read that fails, or ends in part, leaves what is shown and what is kept, and says
so.

**The user's changes lie over what is read.** A change shows at once and stays over what is read until a
read shows it too, or until a minute after its answer, as Apple's lists take a moment to follow. If it is
refused, it alone is taken back: a newer change of the same thing stays. If its answer is lost, it is not
taken for a failure: the list is read again, and Opium says that it was not confirmed.

**An empty answer is believed the second time.** Where something was shown:

1. the first empty answer changes neither the list shown nor the one kept, and Opium says that the service
   answered with nothing;
2. if the next read is empty too, the ordinary one or one the user asks for, the list shows empty. What was
   kept is set aside on the disk, until the service brings something again or the account ends.

The doubt is kept beside the list, so that it survives a restart. No read is made for it alone. A list the
user has just emptied in Opium already shows empty: there is nothing to doubt.

## Alternatives considered

- **Believed at once**: always up to date, but one failure empties the library, offline too.
- **Never believed**: no failure can empty anything, but a list emptied from another app shows for ever.
- **Believed after a second read a minute later**: a failure that lasts an hour passes for an empty library,
  and the app wakes for it.
- **A clear "empty" trusted, a 404 doubted**: it tells Apple's known case, and no failure of another
  service.

## Consequences

- A list truly emptied elsewhere shows its old content until the next read: when the app opens or comes back
  on screen over an hour later ([ADR-0099](0099-the-rules-both-apps-share.md)), or when the user refreshes.
- A list that shrinks without being empty is believed: nothing tells a failure from a choice there.

## Validation and reconsideration

Steps given their answers in every order, and the [parity tests](../parity.md): the scenario of a service
that answers with nothing holds for its first answer and changes for the second, where it expects the songs
still there; one is added and one for each kind of list. Reconsidered if a service is seen to answer with
half a library.
