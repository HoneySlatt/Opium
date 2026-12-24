# 0064. The parsers of untrusted data fuzzed two ways

- Status: Accepted; supersedes [0030](0030-the-kopuz-code-rewritten-in-a-clean-room.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what ADR-0030 decided on 2026-11-05 about fuzzing.

Opium parses what servers send: MP4 and CENC boxes, HLS playlists, Apple's answers. The
[licence audit of 2026-11-05](../audits/2026-11-05-licence.md) found that a box of size 0 or a deep
nesting made the old parser hang, crash or leave a sample encrypted.

## Decision

**These parsers are fuzzed two ways**:

- **deterministic mutation tests inside `cargo test`**, with a fixed seed and no new dependency, in
  CI at every push;
- **`cargo fuzz` targets** for the MP4 and CENC boxes, the HLS playlists and Apple's answers, run by
  hand and weekly in CI. They need a nightly toolchain, from rust-overlay, already an input of the
  flake, in a shell of its own (`nix develop .#fuzz`), and `libfuzzer-sys`, in a crate outside the
  workspace.

**Miri is decided when it is first needed.**

## Alternatives considered

- **Mutation tests alone**: they find only cases near the ones written.
- **`cargo fuzz` alone**: it runs too rarely to catch a regression at once.

## Consequences

- A nightly shell and a dependency outside the workspace: `libfuzzer-sys` is under MIT OR
  Apache-2.0, with LLVM's NCSA for libFuzzer itself.
- The commands are in [CONTRIBUTING.md](../../CONTRIBUTING.md#fuzzing).
