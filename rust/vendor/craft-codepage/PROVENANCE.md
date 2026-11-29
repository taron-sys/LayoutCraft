# craft-codepage (vendored)

- What: `craft-codepage`, single-byte code page tables (Windows, Mac OS Roman, DOS), used by `craft-dxf` for DXF files written before 2007.
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/codepage`, commit `09c3736e7bbeb91bee91a89eb893ae3850691f69`
  (2026-11-28; the folder last changed in `74703d201`).
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Changes: none to `src/` or `README.md`. `Cargo.toml` is rewritten (workspace fields written out, workspace lints not carried over).
- Why vendored: the maintainers build offline (`AGENTS.md`).
