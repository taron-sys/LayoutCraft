# 51. Libraries from craft-libs

craft-libs (https://github.com/storytold/craft-libs) is a Rust workspace of libraries shared by other apps, under MIT OR Apache-2.0
like LayoutCraft. On 2026-11-28 its ~250 crates were reviewed (at commit `09c3736e7`) for ones that close a gap in LayoutCraft. This note
records what was adopted and what is left to do. A crate is only used after its own provenance has been checked against `AGENTS.md`
rules 14, 15 and 20, and it is vendored under `rust/vendor/` (the maintainers build offline), with a `PROVENANCE.md` beside it.

## Done

### Crash-safe saving: `craft-atomic` (2026-11-28)

Vendored in `rust/vendor/craft-atomic` (see its `PROVENANCE.md`). Before, every save was a plain `fs::write`: a crash, a full disk or a
power loss during a save left the user's drawing truncated. `atomic_write` writes a hidden file beside the target, flushes it and renames
it over the target, so the old file stays whole until the new one is complete; on Windows the rename is retried while a virus scanner or
indexer holds the file.

Used for: Save and Save As (`layoutcraft-app`), the MCP `save` and `export` tools (`layoutcraft-mcp`), the exports and CSV reports of the
app, and the app's own state files (`recent.txt`, `stencils.txt`, `appearance.txt`).

Behaviour that changes with it:

- A saved file is a new file: owner, group, ACLs, extended attributes, alternate data streams and hard links of the old file are not kept.
- A crash between the write and the rename leaves a `.<name>.<pid>-<n>.craft_tmp` file beside the drawing. The app removes such files
  once they are a day old (below).

### Removing left-over staging files (2026-11-28)

`layoutcraft-app/src/staging.rs`: when a drawing is opened, and for the settings folder at start, `craft_atomic::sweep_temp_files`
removes the staging files of that folder that are at least a day old, on a background thread. Other programs that use craft-atomic
name their staging files the same way, so theirs are removed too once that old; no save leaves its staging file untouched for a day.
Subfolders are not searched. The MCP server does not sweep its roots.

### Portable settings (2026-11-28, #93)

Not from craft-libs, but found in this review: the portable Windows zip wrote its state to `%APPDATA%\LayoutCraft` although its
README said it did not. A `portable.txt` beside the program now keeps the state in `LayoutCraftData` beside it
(`layoutcraft-app/src/settings.rs`, `docs/36-packaging.md`).

### Printing (2026-11-29)

Not from craft-libs: `craft-print` needs `craft-host`, which brings `craft-i18n` (ICU4X with its CLDR data, about 15 crates, most of them not
in the offline cache), and on Windows two git forks of `winprint.rs`. `layoutcraft-app/src/print.rs` does the small part directly:
File > Print (Ctrl+P) makes the PDF of File > Export and hands it to CUPS (`lp`, the printers from `lpstat`, a printer and the number of
copies). Windows has no print path yet: the PDF opens in the system's viewer, and the dialog and the status line say so.

### Hardened ZIP reading: `craft-zip` (2026-11-29, #98)

Vendored in `rust/vendor/craft-zip` (see its `PROVENANCE.md`). The package reader refuses an archive that declares more than 100,000
entries before its directory is indexed, refuses two entries with one name, and keeps each part within 256 MiB and all of them within
512 MiB while it reads (`tests/hostile_zip.rs`).

### TIFF previews (2026-11-29, #97)

Not from craft-libs: the `tiff` feature of the `image` crate already in use. TIFF pictures are served to the renderers as PNG
(`tests/tiff_pictures.rs`).

### DXF import: `craft-dxf` (2026-11-29)

Vendored in `rust/vendor/craft-dxf` with `rust/vendor/craft-codepage` (see their `PROVENANCE.md`; two functions of `craft-dxf`'s `paths`
module made public). `layoutcraft-engine/src/dxf_import.rs` turns the model space into a new drawing: craft-dxf reads the file and gives
each curve as a Bézier path; the import draws out block references and dimensions, takes colours and line weights from the entity, its
layer or its reference, converts the units, scales a drawing larger than 44 in down to fit, and makes a page layer per DXF layer. The
page is written in one go by the fresh writer, which now also writes a page's layers and the shapes' layer membership
(`tests/fresh_layers.rs`); 20,000 lines on 20 layers import in about 2 s. File > Open in the desktop app and the MCP `open` and
`compare_files` tools take `.dxf`; `docs/07-known-gaps.md` lists what is not imported. `encoding_rs` (the code pages of DXF files before
2007) came with it from crates.io.

## Todo

Nothing from this review is left open.

## Not used

- `craft-print` and `craft-settings`: both need `craft-host` and through it `craft-i18n` (ICU4X and CLDR data); printing is done directly
  (above), and three small text files do not need a settings library.
- The UI crates (`craft-ui*`, `craft-dialogs`, `craft-keymap`, `craft-menu`, the `ui` feature of `craft-print`): craft-libs patches egui to
  its own fork (`[patch.crates-io]`), LayoutCraft uses eframe 0.37 from crates.io, and they bring a design system of their own.
- `craft-dwg`: contains MPL-2.0 code (acadrust, which ports ACadSharp routines); rule 20 asks for licences compatible with MIT OR Apache-2.0.
- Crates that duplicate working code here: `craft-cfb`, `craft-metafile` (EMF, WMF, EMF+), `craft-pdf`, `craft-mcp-server`.
- `craft-offcrypto`: password-protected drawings are rare; the gap is only listed as unverified.
- `craft-stencilcraft-*`: another app's own file format, not Visio stencils.
