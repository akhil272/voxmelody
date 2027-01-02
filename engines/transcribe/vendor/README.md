# Vendored source

`tinyasr` is the `src` folder, `Cargo.toml` and `LICENSE` of https://github.com/dkaraush/tinyasr
at commit `17d480f8b9fba8cce6e46d91e4c66a339df0e00a` (Apache-2.0), unchanged.

To update it, copy the same files from a newer commit, and check that `tinyasr::version()` is at
least the `version` of the model files pinned in `scripts/build-manifest.mjs`.
