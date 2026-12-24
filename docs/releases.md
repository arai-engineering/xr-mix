# Releasing XR Mix

Each [CI run](https://github.com/arai-engineering/xr-mix/actions/workflows/ci.yml) builds preview archives for macOS arm64, Linux x86-64 and Windows x64. Pull requests, pushes to `main` and manual runs leave them under **Artifacts**. Only a new version tag pushed to a commit in `main` history can publish a [GitHub Release](https://github.com/arai-engineering/xr-mix/releases).

| Stage | Example | Result |
| --- | --- | --- |
| Preview | Pull request | Downloadable per-platform Actions artifacts |
| Release candidate | `v0.2.0-rc.1` | GitHub prerelease, excluded from Latest |
| Stable | `v0.2.0` | Regular GitHub Release |

Use semantic versions. During 0.x, choose a minor bump for new capabilities or incompatible changes and a patch bump for compatible fixes. Call out any changes to scenes, profiles, credentials or mixer behavior in the notes. Candidate numbers start at 1.

The first candidate is prepared as `0.1.0-rc.1`. After its PR merges, use the publishing steps below with `v0.1.0-rc.1`. To promote that candidate after testing, prepare `0.1.0` on a new branch. The examples below use the following minor release.

## Prepare a candidate

1. On a new branch from up-to-date `main`, add user-facing changes under **Unreleased** in the [changelog](../CHANGELOG.md). Include limitations and any migration steps.
2. Run the following in the project root, substituting the intended version.

```sh
bun scripts/release.ts prepare 0.2.0-rc.1
bun scripts/release.ts check v0.2.0-rc.1
bun test scripts/release.test.ts
bun scripts/build.ts
```

3. Review the diff. The preparation command updates the version in `Cargo.toml`, the local package in `Cargo.lock`, and `web/package.json`. Bun records dependencies in `web/bun.lock` and omits the root version. A version bump alone leaves that lock unchanged. Preparation moves pending notes into a version section. The check command prints the selected notes when given a tag.
4. Run the [development checks](../README.md#development). Commit the version changes and notes together and open a pull request, for example `chore(release): prepare 0.2.0-rc.1`. Review the CI artifacts and merge after the checks pass.

## Publish from the merged commit

Fetch the latest `main` and tags. Select the reviewed merge commit, confirm it is on `origin/main`, and run the version check again from that commit. Create and push a signed tag only when ready to publish. For example, with the reviewed commit checked out and your signing agent configured, run

```sh
tag=v0.2.0-rc.1
git merge-base --is-ancestor HEAD origin/main &&
  bun scripts/release.ts check "$tag" &&
  git tag -s "$tag" -m "XR Mix $tag" HEAD &&
  git push origin "refs/tags/$tag"
```

Tag only a prepared commit with an empty **Unreleased** section. CI reruns the tests, dependency audits and standalone builds. It checks the tag and each executable’s version against the manifests, verifies ancestry and all three SHA-256 files, then publishes each archive and its checksum. See [download instructions](../README.md#download-and-try-xr-mix) for how to verify each release. Test `xr-mix --version` and `xr-mix serve --demo --open` from the extracted download before connecting a mixer.

## Promote or revise

For fixes, add notes under **Unreleased** and prepare the next candidate, for example `0.2.0-rc.2`. For stable, prepare `0.2.0` after reviewing the candidate. Both carry forward notes within the same version series. Edit the new section into a coherent summary. Repeat the review, merge and tag steps with the exact new version. Stable builds include their own version string and go through the same checks.

If CI fails, inspect the failing job before retrying. Check for an existing draft if publishing failed midway. Keep published tags and assets intact. Deliver corrections under a new version.
