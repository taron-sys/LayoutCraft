# LayoutCraft — handover documentation

Last updated: 2026-10-28

This folder documents the current state of LayoutCraft from the VSDX import,
round-trip save, authored-object save, fresh-package and feature-sprint work. It
is intended to be read before changing the importer or writer.

## Using and building

- [48 Features and file formats](48-features.md)
- [49 Building and testing](49-building.md)
- [32 AI assistant (MCP server)](32-mcp.md)
- [50 Code signing policy (draft, not in effect)](50-code-signing-policy.md)
- [51 Libraries from craft-libs (adopted and todo)](51-craft-libs.md)

## Start here

1. [Overview and status](01-overview.md)
2. [Running on Windows](02-windows-setup.md)
3. [Architecture](03-architecture.md)
4. [Visio import](04-visio-import.md)
5. [VSDX save](05-vsdx-save.md)
6. [Testing and Visio validation](06-testing.md)
7. [Known gaps and next steps](07-known-gaps.md)
9. [File reference](09-file-reference.md)
12. [Handover brief for a Linux/Rust port](12-handover-rust.md)
13. [Document schema and golden fixtures](13-document-schema.md)
14. [v1 scope and provenance](14-v1-scope-provenance.md)
15. [Native conformance runner](15-conformance-runner.md)
17. [v1 desktop UI toolkit](17-ui-toolkit.md)
18. [Rust core: model and VSDX package](18-rust-core.md)
19. [Headless scene/SVG/raster renderer](19-headless-renderer.md)
20. [VSDX patch writer](20-vsdx-patch-writer.md)
21. [Fresh VSDX writer](21-fresh-writer.md)
42. [Removal of the JavaScript editor](42-javascript-removal.md) (what went, what stays, how to run the tools now)
44. [Document model: in-memory source of truth, undo journal, recalculation, save (design)](44-document-model.md)
47. [Old Visio formats: `.vsd` and `.vdx`](47-legacy-formats.md)

## Test fixtures and distribution

- [Provenance statement](../PROVENANCE.md) — what the project claims, and what it does not
- [38 Private test fixtures](38-private-fixtures.md)
- [39 Public fixture replacement](39-fixture-replacement.md) — the redistributable
  self-authored set in `fixtures/public/`
- [41 Legal-risk audit loop](41-legal-audit-loop.md) — the repeatable audit prompt
  and the residual owner/counsel questions
- [43 UI parity with Visio](43-ui-parity.md) — layout and convention comparison, ribbon table, keys,
  roadmap and naming proposals (planning document)
- [45 Containers](45-containers.md) — what was measured about containers and their membership
- [52 Desktop parity: what is left](52-desktop-todo.md) — the working list for the desktop app, the gaps in both hosts, and the same feature in each host
- [53 Package check (read-only)](53-package-check.md) — what `validate_package` checks, and what it found on the local corpus
- [54 My Shapes folder and empty stencils](54-my-shapes.md) — measured in Visio, and what the menu does
- [55 Open and Repair](55-open-and-repair.md) — what is repaired on a copy, and the Visio measurements behind it
- [56 How the window looks](56-interface-look.md) — interface colours and shape cards of the desktop app
- [56 Text on a line](56-line-labels.md) — measured in Visio: margins that leave no height
- [57 Writing stencils](57-stencil-writing.md) — a new stencil, shapes added as masters, what Visio needs in the file
- [58 SVG pictures](58-svg-pictures.md) — an SVG file as a picture: what is written, what is left out
- [59 SVG as editable shapes](59-svg-shapes.md) — one shape for each path; what is left out; the draw.io and Excalidraw exports
- [60 Managing stencils](60-stencil-management.md) — rename, delete, duplicate, reorder; what Visio records
- [61 Editing a master](61-stencil-master-editing.md) — a master as a one-page drawing; placed shapes stay
- [62 Stencils that are ours to ship](62-open-stencils.md) — own SVG sources, builder, and where more material may come from
- [62 Picking and ungrouping](62-picking-and-ungrouping.md) — a click picks what is painted; a picked part stands for its group
- [63 Nested masters](63-nested-masters.md) — where a shape takes its cells from, `master_id` against `master_explicit`, groups with a body, frames that are not ink
- [64 DWG reader, stage 1](64-dwg-reader.md) — the R13/R14 DWG container: file header, section checks, object map (nothing is drawn yet)
- [65 Document parity](65-document-parity.md) — drawings that look as in Visio: what is measured, how, and what is not (features are in 43 and 52)
- [66 Connector rerouting](66-connector-reroute.md) — what Visio's reroute settings do (measured), and a way to keep a user's route: automatic or pinned
- [67 Keyboard shortcuts](67-keyboard-shortcuts.md) — the desktop keys by group, how plain letters are treated, and the plan for changing keys
- [68 Release checklist](68-release-checklist.md) — collecting highlights, release notes, updating the front page, version and checks
- [Feature names](feature-names.md) — naming checks and the labels to ship (naming policy record, not legal advice)

## Quick start

Prerequisites: a current stable Rust toolchain (`rustup`); for the browser shell also the `wasm32-unknown-unknown` target and a current Chrome or Edge;
Microsoft Visio 2021/365 only for the compatibility checks. No Node.js is needed.

```sh
cd rust
cargo run --release -p layoutcraft-app        # the desktop app
cargo xtask serve                             # the browser build: http://127.0.0.1:8137/web-host/index.html
```

The browser build needs `web-host/layoutcraft-app_bg.wasm` and `web-host/layoutcraft-app.js`, which are not committed: build them once with `CARGO_TOOLCHAIN= sh tools/build-web-host.sh public` (from the repository root, with the `wasm-bindgen` tool installed, see [49](49-building.md);
leave `CARGO_TOOLCHAIN=` out on the maintainers' Windows machine, which pins the GNU toolchain). `cargo xtask serve [port] [--host <address>]` is a small static file
server for the repository root on 127.0.0.1 (see [42](42-javascript-removal.md)); `cargo xtask provenance` and `cargo xtask notices [--check]` are the other repository tools.

## What is currently true

- The editor is the Rust core (`rust/`) behind two hosts: the native egui desktop app and the same app compiled to WebAssembly for the browser (`web-host/`, [71](71-browser-host.md)).
  The rest of this list was written for the JavaScript editor that has since been removed ([42](42-javascript-removal.md)); the Rust core carries the import and the save, but check the code before relying on a detail.
- `.vsdx`, `.vstx`, `.vsdm` and `.vstm` files are imported by reading the OPC
  package directly in the Rust core. `.vsd` (versions 5, 6 and 11) and `.vdx` are
  converted to a `.vsdx` package first ([47](47-legacy-formats.md)).
- Opening a VSDX retains the original package. Saving can **patch** that
  package, preserving unknown parts, masters, images and macros.
- New shapes, connectors and pages created in LayoutCraft are written as inline
  Geometry objects without a stencil.
- Page-level Visio groups import with membership metadata and select/move as a
  unit; `Ctrl+G`/`Ctrl+Shift+G` group editor objects. Containers/lists import
  their real `Relationships` membership and selection is container-aware.
  Rotated groups import with the composed transform and save a whole-group
  move; horizontal/vertical swimlanes and CFFs can be authored with lanes,
  phases and structured lane edits. Rich text/fields, Shape Data, autosize and
  hyperlinks import/edit/save, connector route style/fixed/walk/line-jump
  config is editable, and themes/quick styles plus document default colours
  are applied. A layered auto-layout re-arranges the selection or page
  top-down/left-to-right (groups as units; containers, labels and backdrops
  stay), and the labelled Connect tool creates arrow connectors by clicking a
  source and target. Pictures import/render/crop/adjust/save, and can be
  inserted, replaced or dropped in. Shape Data can drive text callouts and
  numeric bars that follow their target and update live. Rotated resize and
- If no original package is available, or the document was created from JSON,
  a **complete new VSDX package** is generated.
- Deleting a page while patching offers to rebuild a fresh package with the
  page omitted.
- All nine files in `examples/` have been rebuilt from scratch, re-imported,
  ZIP-checked and opened in LibreOffice. They and the patched/fresh/added-page
  outputs have now also been opened in Microsoft Visio LTSC Professional 2021
  without repair dialogs; see [Testing](06-testing.md) for the matrix and the
  connector-glue defect that run found and fixed.
- The working copy was not a Git repository when this documentation was
  written. `08-phase-history.md` reconstructs the development sequence from the
  session; initialise Git on the Windows machine before further work.

## Most important handover caveat

The writer is deliberately pragmatic rather than a full Visio object model.
It round-trips a lot of real-world content, but a fresh rebuild flattens:

- imported masters into inline Geometry
- per-part fills/strokes into one fill/line per shape
- rich text is no longer flattened: runs, paragraphs, fields, Shape Data and
  hyperlinks are modelled; canvas text-selection formatting and text-level
  hyperlink runs remain editor gaps
- pictures are no longer flattened: media parts, page relationships and
  Content-Types are written; EMF/WMF/TIFF are preserved but not previewed
- Shape Data and LayoutCraft-authored text callouts, headings, data bars, icon sets
  and colour-by-value rules are written; native DataGraphic masters and comments
  are not
- macros/custom properties, OLE/ink and content that never entered the editable
  model

Patching an existing package preserves all of that as package bytes, but it
still has a small set of unsupported edits documented in
[Known gaps](07-known-gaps.md).

Further notes (research, working logs, legal and release preparation) are kept in a private repository and are not part of this one.

## Recommended first actions on Windows

1. Read [Running on Windows](02-windows-setup.md) and start the app or the server.
2. Open each file in `examples/` and compare against its PNG thumbnail where
   one exists.
3. Save a patched copy of **MS Example.vsdx**, open it in Visio and confirm
   Visio does not show a repair dialog.
4. Save a fresh copy of a new/blank document and of **MS Example.vsdx**
   imported as JSON, then open both in Visio.
5. Work through the checklist in [Testing](06-testing.md).
6. Record every Visio repair prompt or visual mismatch in
   [Known gaps](07-known-gaps.md) before changing code.
- [69 Accessibility review](69-accessibility-review.md) — what was checked in the desktop app, the control-name test, the gaps filed
- [70 Draft notes for the next release](70-release-draft-next.md) � notes written from the changelog, known limits, what was and was not checked, checklist status (not published)
- [71 The Rust browser host](71-browser-host.md) — replacing the JavaScript shell with the egui app on wasm: stages, constraints, risks
- [72 BPMN 2.0](72-bpmn.md) - scope, decisions and evidence of the BPMN file layer; the wording "based on BPMN 2.0"
- [73 BPMN 2.0 coverage](73-bpmn-coverage.md) - which elements are typed, kept as written, drawn or validated
- [74 Bizagi .bpm import](74-bizagi-bpm.md) - read-only import of Bizagi Process Modeler `.bpm` files into the BPMN drawing model
