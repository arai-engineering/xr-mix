# Releasing XR Mix

Merge a reviewed PR into `main` to publish a stable release. The [CI workflow](../.github/workflows/ci.yml) runs on pushes to `main`, including direct pushes. Keep branch protection enabled so changes go through PR review. The workflow creates the version tag itself and never commits back to the branch.

| Event | Example executable version | Distribution |
| --- | --- | --- |
| Pull request or manual workflow run | `0.1.0-preview.43.1` | Downloadable CI artifacts |
| First merge in the 0.1 series | `0.1.0` | Stable GitHub Release tagged `v0.1.0` |
| Next merge | `0.1.1` | Stable GitHub Release tagged `v0.1.1` |

## What CI checks

The workflow checks version metadata, project locks, dependency audits, Rust and browser tests. Native runners build the macOS, Linux and Windows executables. Each build starts the simulator without the checkout and verifies the version, API and every embedded web file.

Only the publish job has write permission. It checks the main branch ancestry, exact commit and archive checksums before publishing the three archives and matching SHA-256 files. The initial release uses the [changelog](../CHANGELOG.md). Later release notes use GitHub's generated summary, so use descriptive PR titles and call out any setup or migration steps.

## Version numbers

The [series file](../.github/release-series) contains `major.minor`. The first main commit that introduces or changes it is patch zero. The patch number counts subsequent commits on the first-parent history of `main`. Retrying a job for the same commit gives the same version. A failed build can leave a gap. Use merge commits or squash merges for one patch per PR. A push containing several first-parent commits releases the final commit of the push.

For a new minor or major series, change the series file and set the versions in `Cargo.toml`, `Cargo.lock` and `web/package.json` to the new series with patch zero. Keep the marker unchanged on ordinary PRs. Local builds use the package version by default.

## Verify or recover

From a full checkout of the exact main commit, run these commands to reproduce the version and build on macOS or Linux.

```sh
bun test scripts/release.test.ts scripts/publish.test.ts
bun scripts/release.ts check
export XR_MIX_BUILD_VERSION="$(bun scripts/release.ts version)"
bun scripts/build.ts
./target/release/xr-mix --version
```

Check the published archive using the [download instructions](../README.md#download-and-try-xr-mix). Confirm the version in Settings and try the simulator before connecting hardware.

After a transient failure, rerun the failed jobs in the original main workflow. Manual workflow dispatch creates a preview. An existing tag pointing elsewhere or an incomplete release needs maintainer review. Never move a published tag. Deliver corrections by merging a new PR.
