# craft-dxf (vendored)

- What: `craft-dxf`, a DXF reader (ASCII and binary, pre-2007 code pages) with a typed model of the drawing (header, layers, blocks,
  entities) and the conversion of planar entities to Bézier paths (`paths`).
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/dxf`, commit `09c3736e7bbeb91bee91a89eb893ae3850691f69`
  (2026-11-28; the folder last changed in `ac7c2e5ee`).
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Origin as stated by craft-libs: written from Autodesk's published DXF Reference; moved there from CADCraft's `cadcraft-dxf`.
- Changes:
  - `src/paths.rs`: `entity_paths` and `spline_path` are `pub` (they were private), so LayoutCraft converts one entity at a time and keeps
    its layer and colour. Nothing else in `src/` is changed.
  - `Cargo.toml` is rewritten: the workspace-inherited fields are written out, the workspace lint table is not carried over, and `kurbo`
    is the crates.io release (craft-libs patches it to a vendored copy).
  - The integration tests (`tests/it`) are not copied; the unit tests in `src/` are, with the five files they compare against
    (`tests/data/drawing_*.dxf`). Those are the expected output of the crate's own writer (`src/drawing.rs` writes them again with
    `WRITE_DXF_GOLDENS` set), not drawings from a CAD program; the unit test checks that the writer still gives them byte for byte.
- Why vendored: the maintainers build offline (`AGENTS.md`).
- Updating: copy `crates/dxf/src` from a newer craft-libs commit, apply the two `pub` changes again, update the commit here and in `Cargo.toml`.
