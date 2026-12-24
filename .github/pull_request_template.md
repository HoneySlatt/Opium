<!--
How to start is in CONTRIBUTING.md ("From outside the project"). A change that touches a decision
(docs/adr/), a dependency, a service or a file's format starts from an issue.
-->

## What and why

<!-- What changes, and the issue it follows. -->

## Checked

- [ ] `nix develop -c scripts/check.sh` ends with `all checks passed`; for the phone or the core it
      shares, `nix develop .#android -c scripts/check.sh android` too.
- [ ] The app was run on a throwaway profile and behaved as expected; how:
- [ ] New behaviour is tested; a bug's fix comes with the test that failed before it.
- [ ] Every document the change affects is updated; a change users see has its fragment in
      `changelog.d/`.
- [ ] A decision a newcomer would question is a proposed ADR.
- [ ] No token, account or other personal data is in the commits.

## Not verified

<!-- What you could not check, and why. The owner checks the real services, the phone, the sound and
the look. -->
