# Releasing

1. Bump `version` in `Cargo.toml` in a pull request, with `Cargo.lock` and `fuzz/Cargo.lock` updated, and merge it once CI is green.
   Run `scripts/wasm` in it too, and bump `version` in `claude-plugin/.claude-plugin/plugin.json` when the build changed: the Claude Code mod installs from `main` as committed.
2. Tag the merged commit on `main` with `v` and that version, and push the tag:

   ```sh
   git switch main && git pull
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

   `gh release create vX.Y.Z --target main --generate-notes` does the same and adds a GitHub release.
3. The tag starts [`publish.yml`](.github/workflows/publish.yml), which publishes the crate to crates.io.

`publish.yml` uses crates.io trusted publishing: no token is stored in the repository.
It runs in the `crates-io` environment, limited to `v*` tags, and trades the job's OIDC token for a short-lived crates.io token.
It fails unless the tag is `v` and the version in `Cargo.toml`, then runs `cargo publish --locked`.
A version is published once: to fix a bad release, bump the version and tag again.

## The Claude Code mod

`claude-plugin/vt.wasm`, `vt.js` and `vt.d.ts` are committed, since a marketplace install clones the repository and builds nothing.
`scripts/wasm` builds them byte for byte the same on any machine, with its own pinned Rust toolchain and wasm-bindgen at the version `Cargo.lock` pins.
A pull request changing them, or the library, `wasm/`, `Cargo.toml` or `Cargo.lock` they are built from, runs [`wasm.yml`](.github/workflows/wasm.yml), and `scripts/check`, which fail unless they match a fresh build.
So a pull request changing what the build is made of commits the rebuild with it.
Bump the pinned toolchain in `scripts/wasm` when the library needs a newer Rust, and commit the rebuild with it.
