# 0081. One instance per profile, held by a lock and reached through the session bus

- Status: Accepted; supersedes [0018](0018-one-instance-through-the-session-bus.md) and
  [0043](0043-one-instance-per-profile-held-by-a-lock.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what two ADRs decided on 2026-11-04 and 2026-11-10.

Two instances on the same files each rewrite whole files from their own copy: whichever writes last
silently takes the other's changes away, and the downloads of one are swept by the other. The owner lost
data this way on 2026-11-07. Files opened from the file manager also need to reach the instance already
running.

The desktop app tells the desktop what it plays through MPRIS, on the session bus, under the name
`org.mpris.MediaPlayer2.opium`. Looking for that name alone left two ways for two instances to run at
once, which the [stage 1 audit](../audits/2026-11-10-stage-1.md) (L2) found: a double launch races, and a
later request can take the name from its holder. With no session bus, the check finds nothing at all.

## Decision

**Two instances on the same files are impossible.** The first thing `main` does is take an exclusive lock
(`flock`) on a file in Opium's config folder, held until the process ends; the kernel lets it go then,
crashes included.

- **The lock taken**: the app starts. It asks for its MPRIS name without letting a later request replace
  it.
- **The lock held by another**: started without files, the app asks the running instance to come forward
  (MPRIS `Raise`); started with files, it hands them over (MPRIS `OpenUri`) and brings it forward; then it
  exits. If the bus cannot reach the running instance, it says so and exits all the same.
- **The lock cannot be taken for another reason** (the folder unwritable): the app says why and exits,
  rather than run unguarded.

**The program holding the name is asked whether it is Opium** (its `DesktopEntry` and `Identity`) before
anything is handed to it: any program may take the name first.

**The lock covers one profile**: an instance on another config folder, such as an agent's throwaway
profile, runs beside the owner's, touching none of its files.

## Alternatives considered

- **The bus alone, stricter**, one name never replaced: with no session bus the app must either start
  unguarded or refuse to start, and two sessions sharing one home folder do not see each other.
- **The lock alone**: it tells that another instance runs, but can neither bring it forward nor hand it
  files.
- **One instance per user**, the lock in the runtime folder: no test instance could run while the owner's
  Opium runs.

## Consequences

- With no session bus, the lock still guards the files; MPRIS is then unavailable.
- A test build started on a profile where Opium runs only raises that window, and exits; on a throwaway
  profile it runs beside the owner's (CONTRIBUTING.md).
- A config folder on a network file system that ignores `flock` is not guarded; Opium does not support
  one.
- A Windows port needs another way to find the running instance (ROADMAP).
