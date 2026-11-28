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
- A crash between the write and the rename leaves a `.<name>.<pid>-<n>.craft_tmp` file beside the drawing. Nothing removes these yet
  (`sweep_temp_files` exists; see the todo list).

## Todo

In order of value.

1. **Remove orphaned staging files.** Call `craft_atomic::sweep_temp_files` with a minimum age (at least a day) for the folder of a drawing
   after it was opened or saved, and for the settings folder at start.
2. **Printing: `craft-print` without its `ui` feature.** The app exports PDF but has no Print command. The crate hands a PDF to CUPS or the
   Windows spooler. Its printer and job widgets need `craft-ui`, which is built on a fork of egui (see "Not used"), so only the spooling part
   is a candidate; check what `craft-host` and `craft-winprint-gdi` bring in first.
3. **Hardened ZIP reading: `craft-zip` (optionally `craft-opc`).** Built for untrusted archives: the end records and central directory are
   checked before anything is indexed, declared entry sizes are not trusted, ZIP64 is handled. `07-known-gaps.md` lists ZIP64 and encrypted
   packages as unverified. This changes `layoutcraft-vsdx`, so it needs the full gate and a wasm build check.
4. **TIFF pictures are not previewed** (`07-known-gaps.md`). `craft-tiff` is mostly a tag reader over the `tiff` crate; enabling the `tiff`
   feature of the `image` crate already in use is probably the smaller fix and needs nothing from craft-libs.
5. **Settings: `craft-settings`.** Platform folders, a `config.toml`, atomic saves, recovery and migration, in place of the three text
   files. Only worth it together with the portable mode below.
6. **DXF import: `craft-dxf`.** A DXF tag reader and writer from the published DXF reference; LayoutCraft only exports DXF today.

### Portable settings (found 2026-11-28)

The app keeps its state in `%APPDATA%\LayoutCraft` (or `$XDG_CONFIG_HOME/LayoutCraft`, `~/.config/LayoutCraft`):
`stencils.txt`, `recent.txt` and `appearance.txt` (`stencil_memory_file` in `layoutcraft-app/src/main.rs`). The portable Windows zip is
the same program, so it writes there too. That contradicts `tools/package-portable.ps1`: its header says nothing is written outside the
unpacked folder, and the `README-portable.txt` it writes says settings are not written outside the user's own files.

Proposed fix (one change, app and packaging only):

- A marker file beside `layoutcraft-app.exe` (shipped in the portable zip only) switches on portable mode: the state files go into a data
  folder beside the program, and nothing is written to the per-user folders. Deleting the marker switches it off.
- When that folder cannot be written (a read-only drive), the app says so in the status line and uses the per-user folder.
- `README-portable.txt` describes this in place of the current sentence. The MSI and the Linux and macOS packages are unchanged.
- A test checks that with the marker the state file is inside the program's folder, and without it it is not.

## Not used

- The UI crates (`craft-ui*`, `craft-dialogs`, `craft-keymap`, `craft-menu`, the `ui` feature of `craft-print`): craft-libs patches egui to
  its own fork (`[patch.crates-io]`), LayoutCraft uses eframe 0.37 from crates.io, and they bring a design system of their own.
- `craft-dwg`: contains MPL-2.0 code (acadrust, which ports ACadSharp routines); rule 20 asks for licences compatible with MIT OR Apache-2.0.
- Crates that duplicate working code here: `craft-cfb`, `craft-metafile` (EMF, WMF, EMF+), `craft-pdf`, `craft-mcp-server`.
- `craft-offcrypto`: password-protected drawings are rare; the gap is only listed as unverified.
- `craft-stencilcraft-*`: another app's own file format, not Visio stencils.
