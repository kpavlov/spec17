# Contributing

Bug reports and pull requests are welcome. Before you send changes, read
`AGENTS.md` (commands, rules) and add or update the requirement in `specs/`
first for new behaviour.

## Releases

For a tagged release, start from a clean checkout with the version set in `Cargo.toml`. The tag is `v<version>` (for example `v0.1.0`); the GitHub release is named after the version alone (`0.1.0`). Push the tag and dispatch the Linux x86_64, Linux ARM64, and Windows x86_64 builds:

```sh
git tag v0.1.0
git push origin v0.1.0
gh workflow run prerelease.yml -f tag=v0.1.0
```

On a Mac, build, sign, and upload its native archive to the same prerelease. The Mac and CI uploads can happen in either order.

```sh
git checkout v0.1.0
make upload TAG=v0.1.0
```

After all uploads finish, run the tap workflow. It verifies the release archives and updates `Formula/spec17.rb` on the default branch. Rerun it if you replace an archive. When the workflow succeeds, promote the prerelease.

```sh
gh workflow run tap.yml -f tag=v0.1.0
# Wait for the tap workflow to succeed before promoting.
gh release edit v0.1.0 --prerelease=false --latest
```

Archives are named `spec17-<version>-<os>-<arch>.tar.gz` (`.zip` on Windows), each with a `.sha256` file. Use `make dist` to package locally. The Mac build signs ad hoc by default. Set `SIGN_IDENTITY` on `make upload` or `make dist` to use another signing identity. Run the upload on each Mac architecture you want to ship. Uploads require an authenticated `gh`, and tap generation requires permission for the workflow token to push to the default branch.

### Dev releases

On an Apple Silicon Mac, run this from a clean `main` matching `origin/main`.

```sh
make release-dev
```

The command builds and signs a timestamped archive, uploads it with its checksum to the rolling prerelease, and writes `Formula/spec17-dev.rb`. Commit and push that file to publish the Homebrew update. Users get the new binary with `brew update && brew upgrade spec17-dev`. [Rolling prerelease](https://github.com/kpavlov/spec17/releases/tag/edge)

`spec17 --version` and the dashboard's Settings screen show the dev build's commit and UTC build time, for example `0.1.0-dev+a91c8e8b23c4 (2026-11-20T18:08:16Z)`.

Homebrew's standard HEAD option still builds the default branch locally.

```sh
brew install --HEAD kpavlov/spec17/spec17
```

If the repository is private, set `HOMEBREW_GITHUB_API_TOKEN` to a token with repository read access for prebuilt downloads.

## Contribution terms

spec17 is source-available (see `LICENSE`), and the licensor also sells
commercial licenses, so contributions need broader rights than the public
license gives. By submitting a change, patch, or pull request to the licensor
(Konstantin Pavlov, IT Staff OÜ), you:

1. confirm that the contribution is your own work, or that you otherwise have
   the right to submit it under these terms, and that your employer, if it
   has rights to your work, has allowed it;
2. grant the licensor a perpetual, worldwide, non-exclusive, no-charge,
   royalty-free, irrevocable license to use, reproduce, change, publicly
   display, distribute, and sublicense your contribution under any terms,
   including commercial ones;
3. grant the licensor and its licensees a perpetual, worldwide,
   non-exclusive, no-charge, royalty-free, irrevocable patent license for any
   patent claims you can license that your contribution, alone or combined
   with the software, would infringe.
