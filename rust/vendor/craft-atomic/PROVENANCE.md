# craft-atomic (vendored)

- What: `craft-atomic`, crash-safe atomic file writing (stage beside the target, flush, rename; Windows rename retry).
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/atomic`, commit `09c3736e7bbeb91bee91a89eb893ae3850691f69` (2026-11-28).
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Origin as stated by craft-libs: extracted from the storage engine of PhotoCraft; uses only the Rust standard library (and `rustix` on Apple targets).
- Changes: none to `src/`, `tests/` or `README.md`. `Cargo.toml` is rewritten: the fields craft-libs inherits from its workspace are written out
  and its workspace lint table is not carried over.
- Why vendored: the maintainers build offline (`AGENTS.md`), and a git dependency on the whole craft-libs workspace would have to be fetched first.
- Updating: copy `crates/atomic/{src,tests,README.md}` from a newer craft-libs commit, update the commit here and in `Cargo.toml`.
