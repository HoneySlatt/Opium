# 0072. Actions for users' agents and the `opium` command

- Status: Accepted; supersedes [0034](0034-what-opium-is-to-become.md),
  [0037](0037-uwuis-decisions-of-2026-11-07-taken-into-opium.md) and
  [0038](0038-opium-measured-against-the-market.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what three ADRs decided between 2026-11-06 and 2026-11-08 about
driving Opium from outside its window.

On uwui, an application declares its actions once: a name, typed parameters, a description, a
permission and a family. Before uwui's 1.0, a local MCP server lets the user's assistant call them on
the desktop; the user consents agent by agent. Adapters for Android's AppFunctions, Apple's App Intents
and Windows' registry of agents come when a program needs them (SlimeEngine's ADR-0213 and ADR-0218).
Some of Opium's actions change a real account at a service: a like, a playlist, the library.

## Decision

**Opium declares its actions once, on uwui's declaration**; the `opium` command and users' agents share
it. It is a native part, always built; nothing answers an agent before the user has accepted it. Actions
go through the paths the app uses already, SoundCloud's browser seam among them, and no token, password
or key reaches an agent.

**What an accepted agent may do:**

| Action | Rule |
|---|---|
| Play, edit the queue, move through the app | Allowed |
| Change Opium's own playlists and favourites | Allowed |
| Delete a playlist | Confirmed in Opium's window each time, as a shared deletion is final |
| Change an account at a service: a like, a playlist, the library | Confirmed each time |
| Ask for a download or its removal | Confirmed each time |
| Change a setting | Never |

- "Favourite" means Opium's own; a service's like stays an account change.
- An undo is a change that compensates, kept in a journal that survives a restart, never overwriting a
  newer edit from another device.
- An agent makes a bounded number of changes in a row.
- What an action returns marks the text that comes from outside (titles, notes) as untrusted.
- Opium says, where an agent is accepted, that what the agent reads goes to its provider.

**The `opium` command** (`opium play`, `opium next`, `opium queue add`) drives the running app from a
terminal or a script, on the same machine, by the same declared actions.

**When.** The actions are declared at Stage 5, as the interface moves onto uwui's commands; agents on
the desktop reach them once uwui's local MCP server exists. The `opium` command comes at Stage 6.
Android's adapter, through AppFunctions, comes at Stage 3, when the phone moves to uwui.

## Alternatives considered

- **The actions an optional piece**: a build could leave them out, at the cost of one more combination
  for CI, against the closed list of optional pieces ([ADR-0068](0068-what-opium-is-to-become.md)).
- **Agents that only read and play**: the safest, but "add this to my playlist" impossible.
- **Agents with settings, confirmed**: a confirmation misread opens an outside service.
- **Changes to Opium's own playlists confirmed**: an agent tiresome for the commonest use.

## Consequences

- Users' agents add a surface to keep safe: consent, rights, confirmation, undo and logs, tested as the
  rest. The rule that Opium talks to no new host holds: the MCP server is local.
- At Stage 3, before Android's adapter: the lowest Android that AppFunctions needs, and whether any
  agent calls it on GrapheneOS, without Google's services. Neither is checked yet.
- When an agent can attach to an Opium already running, `AGENTS.md` gains a rule that no agent attaches
  to the owner's own Opium without asking.
