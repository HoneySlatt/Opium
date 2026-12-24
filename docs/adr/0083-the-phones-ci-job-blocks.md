# 0083. The phone's CI job blocks, even when a server it downloads from fails

- Status: Accepted; supersedes [0036](0036-the-phones-ci-job-blocks-even-when-google-fails.md)
- Date: 2026-12-24

## Context

This ADR states whole, and unchanged, what ADR-0036 decided on 2026-11-07, with the owner's decision of
2026-11-18 on Gradle's repositories and the remedy as it was narrowed since.

CI's `android` job runs `scripts/check.sh android` in `nix develop .#android` at every push to `main` and
every pull request that changes more than Markdown, and weekly. The shell's Android SDK is Google's and
unfree, so cache.nixos.org holds none of it but an old `sdk-tools` archive: each run downloads the rest
from Google's server. Since it builds the APK, the job also downloads Gradle's plugins and libraries, from
Google's Maven, Maven Central, the Gradle Plugin Portal and a GitHub branch.

On 2026-11-04 and 2026-11-05 Google's server answered 404 for two of the versions asked for; by 2026-11-07
it served them again. During such a gap the job is red through no change of Opium's, and AGENTS.md has a
red CI on `main` fixed before any new work.

## Decision

**The job runs at every push and pull request, and a red caused by Google, or by a repository Gradle
downloads from, counts as any red.**

**The remedy** is in [CONTRIBUTING.md](../../CONTRIBUTING.md#the-checks). For Google's SDK, with
the owner's go: the version it no longer serves is moved where it is chosen, in `flake.nix` for most
tools, in `flake.lock` for platform-tools alone. For Gradle's repositories: the job is run again first; a
file whose checksum changed is read, and the verification file written again only with the owner's go.

## Alternatives considered

- **A download that fails does not block work**: the work goes on through the gaps, at the cost of an
  exception to the rule on a red CI, and of a red that people learn to ignore.
- **The weekly run only**, as fuzzing: minutes of CI saved per push, but the code built only for Android
  (`cfg(target_os = "android")`), which the `check` job never compiles, checked once a week.

## Consequences

- A gap at Google may stop the work on `main` until the version is moved or Google serves it again.
- What the job costs is in [the
  measurements](../measurements.md#cis-android-job-with-the-kotlin-and-the-apk-kotlins-ci-2026-11-18).
