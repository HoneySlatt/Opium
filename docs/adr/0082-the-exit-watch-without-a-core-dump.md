# 0082. The exit watch, and no core dump unless asked

- Status: Accepted; supersedes [0021](0021-the-exit-watch.md),
  [0024](0024-the-exit-watch-aborts-for-a-core-dump.md),
  [0039](0039-the-exit-watch-leaves-no-core-dump-unless-asked.md) and
  [0045](0045-no-core-dump-through-the-core-size-limit.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what four ADRs decided between 2026-11-04 and 2026-11-10.

Closing the desktop app now and then left the process behind: the window gone, the process still there
until killed by hand, so that starting Opium again only reached the hung instance
([ADR-0081](0081-one-instance-per-profile.md)). The cause is not found. One hang caught on 2026-11-04 was
still inside eframe's teardown, with the Mesa OpenGL driver's threads alive; which call blocked is not
known, and the hang does not come back under gdb.

A core dump of a hung process shows that call, but holds the whole of Opium's memory: the services'
tokens, the downloads' key and decrypted audio, against
[ADR-0078](0078-secrets-and-what-is-kept-on-disk.md) and the DRM rules.

Under the usual `core_pattern`, which pipes a dump to `systemd-coredump`, the kernel does not enforce the
core size limit (`RLIMIT_CORE`), but `systemd-coredump` reads the crashed process's limit and stores no
dump below a page.

## Decision

**Once what the app keeps is on disk, it ends within five seconds, torn down or not** (`desktop::exit`):

- `on_exit` saves the session, the settings and the shared state, then calls `exit::leaving()`, which
  starts a watch thread.
- **Five seconds later** (`GRACE`: the player waits half a second for its engine, the other devices a
  second to say goodbye), if the process is still there, the watch notes where the teardown stood
  (`exit::reached` marks each stage) and what each remaining thread waits on (its name, `wchan` and system
  call, from `/proc/self/task`), appends it to `exit.log` in the cache folder and to stderr, then ends the
  process with `std::process::abort()`.

**Opium sets its core size limit to 0 at start**, the soft and the hard limit both, so that nothing in the
process raises it again and the programs it starts inherit it: neither the watch's abort nor any crash
leaves a core dump.

**`OPIUM_CORE_DUMPS=1` in the environment leaves the limit as it was**, for whoever debugs a hang, on a
throwaway profile, where no real secret is in memory.

## Alternatives considered

- **Finding and fixing the hang first**: not reproduced; meanwhile users could not reopen the app.
- **Killing the process at once after saving**: no teardown at all, and nothing learnt of the hang.
- **Ending with `_exit`**: no dump ever, and the hang no longer debuggable.
- **The watch capturing the other threads' stacks itself**, through a signal sent to each: code that runs
  in signal handlers inside a process already stuck, to keep for good.
- **Keeping the dump by default**: secrets and decrypted audio left on disk after each hang.
- **Not dumpable** (`prctl(PR_SET_DUMPABLE, 0)`): no dump is even attempted, and other processes of the
  user can no longer read Opium's memory; but xdg-desktop-portal then refuses every call, the folder and
  file windows with it (its issue 1490, which its maintainers keep on purpose). **Both, as ssh-agent
  does**: the strongest, but the portal lost too, unless the file windows are made without it, which the
  frozen window rules out until the move.

## Consequences

- The app always ends, and `exit.log` collects what is needed to find the cause. A hang leaves nothing
  else unless the variable is set.
- Anything that must be on disk at exit is written before `leaving()` is called. `abort` skips destructors
  and `atexit` handlers: nothing may rely on them.
- With `systemd-coredump`, a crash still leaves a line in the journal with Opium's command line,
  environment, open files and memory map: nothing secret may be put in Opium's environment.
- A crash handler that ignores the limit (some distributions' `apport` or `abrt`, a custom script) may
  still keep a dump; Opium does not guard against it. Other processes of the same user can still read
  Opium's memory.
- A crash of any kind leaves no dump either, so a crash report of Opium's own (an idea in the
  [PLAN](../PLAN.md#ideas)) matters more.
- Once the hang is found and fixed, whether the watch stays, and how it ends the process, is decided again
  by an ADR (ROADMAP).
