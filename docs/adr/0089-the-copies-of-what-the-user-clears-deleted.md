# 0089. The copies of what the user clears are deleted

- Status: Accepted; supersedes in part [0087](0087-the-files-formats-and-versions.md) (the copies made
  before a conversion)
- Date: 2026-12-24

## Context

[ADR-0087](0087-the-files-formats-and-versions.md) has Opium copy a file beside itself before converting
it, and never delete the copy. On the phone, the recent searches cleared by the user then stayed in
`recently-searched.json.v1`, with nothing to say so. Whoever clears a list expects it gone. The owner
decided it on 2026-12-24.

## Decision

**A file at an older version is read, and converted when it is next written.** Its old bytes are first
copied beside it, as `<name>.v<version>` (then `.1`, `.2`… if taken), readable by the user alone. If the
copy cannot be made, the file is not written; if the write then fails, the copy is taken away. Files that
hold a sign-in get no copy.

**Opium deletes these copies in one case: the user clears the list the file holds.** Those put aside
because they did not read (`<name>.bad`) go with them. An empty list saved where nothing was read, as after
a list just put aside, is no clear, and deletes nothing. Today this is the phone's recent searches. A list
to be cleared, in a file that changes version, follows the same rule.

## Alternatives considered

- **Copies never deleted**: going back to an older build would bring the searches back, which is what the
  user asked not to have.
- **Copies deleted after some time**: they would be gone when going back is needed, or still there after
  the list is cleared.

## Consequences

- After a clear, an older build put back starts with no recent searches.
- The history of songs played is in `shared.json`, with the shared settings: when that file changes
  version, clearing the history must clean its copies without losing the rest
  ([debt](../debt.md#waiting-for-stage-7-the-library)).

## Validation and reconsideration

Tests clear the searches before and after a conversion and find no copy left, and no other file gone.
