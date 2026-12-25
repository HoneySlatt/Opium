# 0093. The log

- Status: Accepted
- Date: 2026-12-25

## Context

Opium wrote what went wrong to standard error. Started from a desktop's menu, that is the session's
journal, among other programs' lines; on Android it goes nowhere. A user who reports a problem had nothing
to attach. The [architecture audit](../audits/2026-11-17-architecture.md) (ERR-1) also found writes whose
failure nobody heard of: the pairings, the shared state, a renewed sign-in.

A log that leaves the user's machine must hold no secret
([ADR-0078](0078-secrets-and-what-is-kept-on-disk.md)), must not fill the disk, and must not wake the app at
rest.

## Decision

**The crates say lines through `tracing`; the `logging` crate alone knows where they go.** Each app starts
it once, in the process that owns the profile, or that can't have it and ends on the line that says why.
Only Opium's own crates are kept, from the level "info" up: nobody here checked what the libraries say.

**Two files, 1 MiB each at most**: `opium.log`, and the one before it, `opium.1.log`. When the first is
full it replaces the second.

| | Folder |
|---|---|
| Desktop | `$XDG_STATE_HOME/opium`, or `~/.local/state/opium` |
| Phone | `log`, in the app's private files |

They are readable by the user alone. On the desktop the lines go to standard error too.

**Each line is written by the thread that says it, at once**, in about 10 µs. The log has no thread, timer
or queue: it never wakes the app, and a crash loses no line said before it. So a line is for what a report
needs, never for a frame, a packet or a cover.

**Secrets are kept out twice.** The crates put none in what they say, as ADR-0078 decides. Then every line
goes through one filter, for what they did not foresee: it hides what follows a secret's name, an address's
query, user and password, and any long run of characters that isn't words. It hides too much rather than
too little; one long run stays, a Navidrome song's id right after the service's name, as nothing else tells
which song failed. A line is cut at 4 KiB.

**What is personal and no secret stays in** (the owner's choice): titles, folders, devices' names, the
Navidrome server's address. The log is never sent by Opium. The user reads it, takes out what they want,
then attaches it; the issue form says so. A file edited or deleted while Opium runs is written on at the next
line.

**On the phone, a long press on Opium's icon offers "Share log"** (the owner's choice), which opens
Android's share sheet on one file of both. No screen of Opium's changes, as the windows are frozen
([ADR-0065](0065-todays-windows-frozen-until-uwui-replaces-them.md)).

**`exit.log` stays apart** ([ADR-0082](0082-the-exit-watch-without-a-core-dump.md)): the exit watch
writes it from a process that is stuck, perhaps while a thread holds the log.

## Alternatives considered

- **Titles, folders and names hidden, or replaced by codes**: safe to attach unread, and the first question
  on many reports would be which song, which folder.
- **`tracing-appender`**, which rotates files: by the hour or the day, not by size, so a flood has no bound.
- **The system's logs only** (journald, logcat): no file to attach on many systems, and Android gives an app
  no way to let the user share them simply.
- **Writing in batches**: fewer writes, but a timer that wakes the app, and the last lines lost in a crash,
  the ones that matter.
- **Android's bug report, or `adb`** for the phone: out of reach of most users. **A button in the phone's
  Settings**: easier to find, and a change to a frozen screen.

## Consequences

- `tracing` and `tracing-subscriber` are direct dependencies. The libraries used the first already; the second
  is new to both apps, with the few small crates it needs (`sharded-slab`, `thread_local`, `lazy_static`).
- A crate that starts to say lines is added to `logging`'s list; a test fails otherwise.
- The filter can hide another long id that would have helped, or a long title without spaces.
- A long press is little known: the issue form tells of it. The uwui windows can offer something better.
- "Share log" starts the app: when the app can't start, on a profile of a newer version for one, it can't
  open either.
- On the desktop, a service out of reach is tried again each minute, and said once until the reason changes.
  The phone tries again when its network comes back or the app is shown, but leaves a service that keeps
  failing alone for up to half an hour; it says each try.
- A crash of Opium's own code (a panic) still goes to standard error alone: the crash report is an idea in
  the [PLAN](../PLAN.md#ideas).

## Validation and reconsideration

Tests hold the bound under a flood, the files' modes, the filter over made-up secrets, and, over a fake
server, that no password, token or signed address reaches the files. The wake-ups at rest and the start-up,
before and after, are in the [measurements](../measurements.md). A line that must be said often, or a write
seen to delay the window, would reopen the choice to write at once.
