# craft-zip (vendored)

- What: `craft-zip`, ZIP reading for untrusted files: an entry-count check on the raw bytes before the directory is indexed, entry reads
  that refuse to expand past a limit or past the declared size, a total budget, duplicate-name detection; and a deterministic writer.
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/zip`, commit `09c3736e7bbeb91bee91a89eb893ae3850691f69`
  (2026-11-28; the folder last changed in `86bb64075`).
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Origin as stated by craft-libs: written from the ZIP specification (PKWARE APPNOTE.TXT); the `zip` crate does the decoding.
- Changes: none to `src/` or `README.md`. `Cargo.toml` is rewritten: the workspace-inherited fields are written out, the workspace lint
  table is not carried over, and the optional features `lenient-bzip2`, `lenient-lzma`, `lenient-zstd` and `serde` are left out with their
  dependencies (`bzip2-rs`, `lzma-rs`, `ruzstd`, `serde`) and the dev-dependency on the crate itself with those features. The code they
  enable lies inside the `lenient` module, which LayoutCraft does not enable; the tests that need them are therefore not compiled here.
- Why vendored: the maintainers build offline (`AGENTS.md`).
- Updating: copy `crates/zip/{src,README.md}` from a newer craft-libs commit, update the commit here and in `Cargo.toml`.
