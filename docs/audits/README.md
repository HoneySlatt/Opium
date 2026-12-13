# Audits

One file per audit, named `YYYY-MM-DD-<scope>.md`: its scope and starting commit, the dimensions it
covered, each finding with how it was verified, the owner's decisions, and what was fixed. Open
items go to the known debt, [`../debt.md`](../debt.md).

A field watch is filed here too, as `YYYY-MM-DD-field-watch.md`: what moved in the platforms, the
services, the rivals, the hardware and the dependencies, each finding with its source; its ideas go
to the PLAN's *Ideas* ([ADR-0056](../adr/0056-the-field-watched-every-two-months.md)).

| Audit | Scope |
|---|---|
| [2026-10-31](2026-10-31-full.md) | The whole app, before the method; fixed the same day |
| [2026-11-05](2026-11-05-licence.md) | What stood between Opium and MIT OR Apache-2.0, a licence since given up ([ADR-0032](../adr/0032-the-gpl-kept-and-kopuzs-code-still-written-again.md)); what Kopuz does badly in the code written again (M1.9) |
| [2026-11-05](2026-11-05-cenc-clean-room.md) | `cenc` written again in a clean room: the export, the briefs, the questions, the tool calls and the token comparison (M1.10) |
| [2026-11-05](2026-11-05-widevine-clean-room.md) | `widevine` written again in a clean room: the same evidence, and the first runs on the owner's CDM (M1.11) |
| [2026-11-06](2026-11-06-apple-music-clean-room.md) | `apple-music`'s derived items written again in a clean room: the same evidence, and the figures on the owner's account (M1.12) |
| [2026-11-06](2026-11-06-kopuz-whole-tree.md) | Opium's whole tree compared with Kopuz at both revisions, every long run read by hand; one part still adapted, kept by the owner; the credits made true (M1.13) |
| [2026-11-10](2026-11-10-stage-1.md) | The stage audit that closes Stage 1: every dimension, what each left out, its proofs beside it (M1.8) |
| [2026-11-16](2026-11-16-architecture.md) | Architecture and evolvability, stability and recovery, what a contributor meets: what costs more the later it is done; read, not proven by tests |
| [2026-11-17](2026-11-17-architecture.md) | Architecture, contributors and evolvability again, by three reviewers and a challenger: what the audit of 2026-11-16 missed or got wrong; read, not proven by tests |
