# Known gaps and recommended next steps

This is the working backlog, reviewed on 2026-11-26 against `main` at 0a45c7c; the rows closed by #54 and #56 to #59 were updated afterwards. The previous version (2026-10-27) was written
for the JavaScript editor, which has since been removed ([42](42-javascript-removal.md)); items that only described that
editor were dropped (they remain in the Git history). Each item says how far it can be trusted:

* **Code**: confirmed on 2026-11-26 by reading or searching the Rust and browser sources. It was not necessarily tried.
* **Measured**: seen by running the program on sample files.
* **Unverified**: carried over from the previous backlog and **not checked** against the current code.

For what works, see [Features](48-features.md).

## 1. Visio repair/compatibility

**Unverified for the current code.** The last recorded acceptance run (2026-10-26, Microsoft Visio LTSC Professional 2021
16.0.14332.20416) opened the test matrix of [Testing](06-testing.md) without a repair, corrupt-file or safe-mode dialog; a
deliberately broken control file did produce one. That run predates the move to Rust.

It found one defect worth remembering: Visio ignored `<Connects>` rows when the connector's end cells held plain values. See
[Save](05-vsdx-save.md#new-connectors).

Differences from a Visio-made blank drawing noted then (none caused a dialog; all **unverified** now):

| Difference | Effect |
| --- | --- |
| A new package has no `docProps/thumbnail.emf` or `custom.xml` | No preview thumbnail or custom properties |
| A new package has a masters part, page relationships and `theme1.xml` that Visio's blank omits | Accepted as extra parts |
| A new blank page is 11 x 8.5 in; Visio on a metric machine defaulted to A4 | Different default size |
| `app.xml` names LayoutCraft as the application | Metadata only |

## 2. Import fidelity

| Gap | Status | Notes |
| --- | --- | --- |
| No formula evaluation during import | Code | `layoutcraft-formula` exists, but no other crate depends on it. Import relies on cached values; `colorexpr.rs` evaluates a subset of colour formulas |
| A master group whose master body holds a picture (`ForeignData`, for example rack units drawn as one EMF each) may come out blank when the drawing has no page shape for the picture | Unverified | `with_master_pictures` in `import.rs` would add a drawing-only child for each such picture, but nothing calls it (unused since the first commit; the compiler warns). A drop in LayoutCraft can write the master's sub-shapes into the page instead (`tests/master_pictures.rs`, which needs the stencils in `examples/`); whether drawings saved by Visio need the function is not measured. Hooking it up changes the import output, so it needs the private corpus and a check against Visio |
| A metafile or TIFF picture that cannot be decoded is not previewed | Code | `media.rs`. EMF and WMF are converted to SVG, TIFF to PNG (the first page of a multi-page TIFF) |
| DXF import draws lines, arcs, circles, ellipses, polylines, splines, solids, text, block references and dimensions; hatches, pictures, viewports, external references, line types and paper space are not imported | Code | `dxf_import.rs`. Curves become short straight segments, text placement is approximate, a drawing longer than 44 in is scaled down to fit; the summary says what was left out. Only drawings made by this repository's tests have been tried, none from a CAD program |
| Embedded OLE objects and ink are not edited | Code | An OLE object is shown as its preview picture. An embedded R13/R14 or R2000 DWG is drawn from its lines, arcs, circles, light polylines, points, solids, 3D faces, ellipses, sampled splines, rays and xlines, 2D/3D polylines, TEXT/MTEXT, solid hatches, block inserts, MINSERT arrays and visible ATTRIB values (with layer colours and, for R2000 and later, line weights) instead; an R2004 DWG is drawn the same way (a gradient hatch as the closest model gradient: linear, cylinder, spherical or hemispherical, with the curved, hemisphere and shift forms approximate and a one-colour tint approximated towards white); an R2007 DWG is drawn the same way, with its UTF-16 string stream; an R2010 DWG is drawn the same way, with its R2010 handle-size object header; an R2013 DWG is drawn the same way, with the R2013 DS binary-data flag; an R2018 DWG is drawn the same way, with its BLL graphic-image size; a pattern hatch is a light fill and block inserts and later DWG versions keep the preview ([64](64-dwg-reader.md)). Ink is not shown. Dimensions, leaders, images, wipeouts, MLINE, text styles, line types and paper space are not drawn. Package parts that are not edited are kept when saving |
| Old binary drawings lose formulas; Visio 4 and older are refused | Code | [47](47-legacy-formats.md). Version 5 is read (pages, shapes, outlines, pictures, formatting, connection points, shape data, text block settings and formulas, custom colour table entries, master instances, hatched fills and text fields); not read there: formula-driven shape data values. 414 of the local samples are version 5 (measured; 412 open, 2026-12-01) |
| Connector glue that a binary drawing only inherits from a master is not restored | Measured | About 0.9 % of the connections in the paired samples ([47](47-legacy-formats.md)) |
| Most zipped stencils cannot be opened as drawings: all 12 `.vssx` and 10 of 12 `.vssm` samples tried | Measured | Stencils are meant to be opened in the Shapes panel |
| Rich text: text-level hyperlink runs, some field formats | Unverified | |
| Non-uniform `SplineStart` knot layouts are approximated; curves are sampled | Unverified | |
| `Rounding` on non-rectangular geometry is approximated by the bounding rectangle | Unverified | |
| Drawing-scale edge cases (rotated, anisotropic, background pages at another scale: scaled to the page, not yet compared with Visio) | Unverified | |
| Data graphics made by Visio are not instantiated or rebound; no recordsets | Unverified | |
| Rectangular gradients, 3-D lighting and rotation, some shadow defaults are approximate | Unverified | |
| Parts of themes and quick styles (pattern fills, bevel and 3-D effects) are not modelled | Unverified | |

**EMF+ (2026-11-01, unverified since).** Metafiles that carry EMF+ records are played through `emf/plus.rs` when every drawing
record is supported (solid brushes/pens, paths, rectangles, ellipses, polygons, transforms, clips, bitmaps). Gradient/hatch
brushes, dashed or custom-cap pens, strings and curves fall back to the GDI records. Visio's linear gradient angle is
clockwise on screen (0 = left to right, 90 = top to bottom).

## 3. Editing and saving

The engine writes each edit into the opened package and saves that package. Since the previous backlog these exist (**Code**):
deleting, adding, renaming, duplicating and reordering pages; drawing order; replacing a shape with another master; comments;
layers; guides; ungrouping imported groups.

| Gap | Status | Notes |
| --- | --- | --- |
| A glued connector end whose other end is loose did not follow when its shape was moved | Fixed 2026-12-12 | The cause of the earlier report "in some imported drawings a glued end does not follow": the reroute after a move skipped every connector without two glued ends. Measured on local drawings before the fix: 7 of 1440 glued ends tried stayed behind, all on connectors with a loose end; after it, none. Tried: the first 25 connectors of the first 6 pages of each drawing, each glued shape moved once. Test: `a_glued_end_follows_its_shape_when_the_other_end_is_loose` |
| A rotated connector cannot be edited | Code | `groupedit.rs` refuses it |
| Ungrouping is refused for a group that is, or sits inside, an instance of a master | Code | |
| Replacing a shape is refused for connectors and members of groups | Code | `replace.rs` |
| Point editing is refused for some row types (and for a line with several geometry sections) | Code | `groupedit/vertices.rs`. Shapes with several geometry sections (a combined shape, say) have edit points since 2026-12-13: the points of every section in one list, each section one outline |
| Some copy, turn and group operations are refused for connectors in turned or flipped groups | Code | |
| Adding or removing lanes of an imported cross-functional chart | Unverified | |
| `docProps/thumbnail` is not regenerated | Code | Nothing writes it when an opened drawing is edited |
| Page titles in `docProps/app.xml` are not updated when pages change | Code | No code writes `TitlesOfParts` |
| No schema or Visio validation of saved files | Code | See section 7. A read-only check of the package (ZIP, content types, relationships, XML well-formed) exists since 2026-12-07 ([53](53-package-check.md)); the file-format and reference layers do not |

## 4. Building a package from the model

`write_fresh_document` builds a package from the model alone. The engine does not use it to save an opened drawing (**Code**);
it serves the built-in stencil and tests. Its limitations as listed before are all **unverified**: masters are dropped; one
fill and line per shape; rich text, macros, custom properties, comments, native data graphics, layers, backgrounds and page
setup are not carried over; connectors keep only their current route; the theme is generic; page IDs are renumbered.

## 5. Desktop app and AI assistant

| Gap | Status | Notes |
| --- | --- | --- |
| Not every command of the browser ribbon exists in the desktop app | Code | Ten web commands were not built on 2026-12-12 (`is_built` in `ribbon.rs`); the list is in [43](43-ui-parity.md) section 3. The list in [42](42-javascript-removal.md) is a snapshot |
| No automatic layout in the engine, app, shell or MCP tools | Code | |
| ~~No autosave or recovery of unsaved work~~ Built for the desktop app (T2-01, `docs/48`); the browser build has none | Code | |
| Printing on Windows only opens the drawing as a PDF in the system's viewer; on Linux and macOS File > Print hands the PDF to CUPS (`lp`), with a printer and copies and no other settings | Code | `layoutcraft-app/src/print.rs` |
| The model's own JSON file could not be opened or saved from the hosts | Fixed 2026-12-13 | The desktop app opens and saves `.layoutcraft.json` (File > Open model JSON / Save model JSON). The file is the model, not the package: picture bytes, master definitions and package-only parts are not in it, and the save says so. The browser host opens it with File > Open model JSON and saves it as a download. |
| Container commands in the desktop app are a menu, not a tab, with one plain container look; no callouts, lists or swimlane editing | Code | Insert > Container and the container's right-click menu (select contents, fit to contents, settings, disband, lock membership) exist since 2026-12-12; [52](52-desktop-todo.md), [45](45-containers.md) |
| Connector routing: no obstacle avoidance by default (`Engine::set_avoid_shapes` keeps a bent route clear of third shapes, measured in Visio, off until the conformance gate has run); walk preference and some route settings are not fully used | Partly | docs/66 |

## 6. Browser/platform gaps

| Gap | Status | Notes |
| --- | --- | --- |
| The "Compare with file" picker offers `.vsd` but none of the other old formats | Code | The open and stencil pickers offer them all |
| Opened stencils are remembered in IndexedDB, per browser and origin | Code | Cleared with site data |
| No service worker or offline install | Code | |
| Supported browsers beyond Chrome and Edge | Unverified | |
| ZIP64 and encrypted packages | Unverified | The reader (`craft-zip`) limits a package to 100,000 entries, each part to 256 MiB and all parts to 512 MiB, and refuses two entries with one name (`tests/hostile_zip.rs`); no ZIP64 drawing has been tried |

## 7. Verification and engineering gaps

| Gap | Status | Notes |
| --- | --- | --- |
| No Visio round trip in CI | Partly | CI has no Visio, so a maintainer records what Visio makes of the public fixtures (`tools/record-visio-roundtrip.ps1` writes `fixtures/public/visio-recorded.json`: Visio opens each file, reports pages, top-level shapes, connectors and texts, and saves a copy) and CI compares our reading with it (`layoutcraft-conformance` test `visio_recorded`). Recorded 2026-12-17 with Visio 16: all 7 fixtures agree. Visio hung when asked to open its own saved copy again under automation, so that step is not recorded. The record must be made again when a fixture is added or changed |
| No XSD validation against [MS-VSDX] | Code | The package layer of [53](53-package-check.md) exists; required elements and attributes are not checked |
| Tests that need the private corpus do not run without it | Code | `cfg(private_fixtures)`, [38](38-private-fixtures.md) |
| Very large documents and memory use | Measured 2026-12-18 (section "Large drawings" at the end): edits and page batches stay fast at 2000 shapes; opening and drawing take under a second, and a one-command-at-a-time build is still quadratic | The browser build and Visio were not measured |
| Accessibility review of the canvas and ribbon | Done by tests and reading on 2026-12-16 ([69](69-accessibility-review.md)); no screen reader tried | Keyboard-only create and connect and shapes for screen readers are built (2026-12-18, #340); reading by a real screen reader is still untested |
| Windows builds are not code-signed | Code | [36](36-packaging.md), [50](50-code-signing-policy.md) |

## Next steps

Suggested order, from the items above:

1. Glued connector ends with a loose other end follow their shape since 2026-12-12 (section 3); check a larger set of drawings, and turned connectors, which are still left alone.
2. Repeat the Visio acceptance run on files written by the Rust writer (section 1) and record it.
3. Check the **unverified** rows, and remove or confirm them.
4. Version 5 binary files are read since 2026-12-01 ([47](47-legacy-formats.md)), shape data, text block settings and formulas, master instances, hatched fills and fields since 2026-12-19; what is left there is formula-driven shape data values.

Out of scope unless explicitly approved: a full Visio formula or automation model, 3-D rendering beyond the current bevel
approximation, and running OLE, ink or VBA.

## Risk notes for a new developer

Carried over; the reasons still apply, the details are **unverified** for the Rust writer.

- **Do not write `<Connects>` without the formulas.** A connector with glue rows but plain endpoint values opened as a loose
  line in Visio. A whole-shape end needs `_WALKGLUE(...)` on both X and Y and the matching `_XFTRIGGER` trigger cell.
- **Do not apply unit attributes twice.** Cached `V` values are internal units.
- **Do not write `LineColor="none"` or `Color="none"`.** Use a valid colour with `LinePattern` 0.
- **Preserve package entries you do not edit.** Regenerating document, theme or master parts loses fidelity.
- **A LibreOffice success is not a Visio success**, and neither is a successful re-import.

## Master-import checklist (todo T1-06), checked 2026-12-16

Cases that broke other Visio importers, tried against ours with small drawings made here (no Visio comparison was needed where the
file format itself decides the answer).

| # | Case | Result |
|---|---|---|
| 1 | A geometry row marked `Del='1'` stays deleted on the instance | Matches: deleted in the master and deleted in the instance both drop the row (`layoutcraft-vsdx/tests/geometry_row_deleted.rs`) |
| 2 | A stretched master instance does not scale cells that must not scale | Matches: the box follows the instance size, the line weight stays the master's (`master_stretch.rs`); text size not separately checked |
| 3 | `PolylineTo`, even-odd `Ellipse` holes, `Rounding`, one-dimensional fills | Covered by existing tests (`electrical_symbols.rs`, `rounded_lines.rs`, `line_jumps.rs`); one-dimensional fills not separately checked |
| 4 | A fill that comes from the page theme is not white | Covered (`paired_theme_parts.rs`, `whole_theme_part.rs`, `style_variation.rs`) |
| 5 | A theme whose numbers are written with spaces around `=` or double quotes still parses | **Was a bug**: `schemeEnum = "34"` was not read, so the page lost its theme part. Fixed (`styles::scheme_numbers`), test `font_style_text_colour.rs` |
| 6 | Straight connectors with duplicate geometry rows keep their arrowheads | Matches: the arrowhead and the end are the same with a repeated row (`connector_repeated_row.rs`; the stale-path case is `connector_redundant_point.rs`) |
| 7 | A growing text block (`TxtWidth = TEXTWIDTH(TheText)`) does not wrap per character | Covered (`text_fit_label.rs`) |
| 8 | Thin lines stay one pixel when zoomed out | Matches: the floor is one device pixel at every raster scale (`layoutcraft-render/tests/hairline_floor.rs`) |

## Two image and text checks (todo T1-05), 2026-12-16

- **A 32-bit BMP whose alpha byte is ignored draws transparent areas black.** Ours reads the fourth byte of a 40-byte-header 32-bit BMP and
  keeps the transparency (`layoutcraft-vsdx/tests/bmp_alpha.rs`, BMPs built by hand). No difference found; no change.
- **Text with `Font` 0.** Measured in a hidden Visio on a drawing made here (a shape with `Font` V=`0`, one with `Font` V=`Arial`, one with
  the cell left out): `Font` is a number that indexes the application's font list (Arial reads back as 21; the cell left out is the
  theme's, `THEMEVAL()`). A `Font` of `0` written in the file is not the theme's or a default face: Visio adds a font named "0" to the
  document's list (the last entry, 163) and draws with its stand-in for a missing font. We also take the value as a face name, and draw
  with our fallback for an unknown face. So the case is the "missing font" one (see `65-document-parity.md`), not a rule of its own; no
  change.

## Dropping vendor stencil shapes, against Visio (todo T1-10), 2026-12-16

Twenty-one shapes from six vendor stencils (Cisco SAFE icons, CommScope fibre panels, Dell PowerEdge rack servers, HPE Apollo 80, Lenovo
ThinkAgile VX, a Datwyler rack part): the first, last and two shapes between from each stencil, each dropped once on an empty 8 x 6 inch page in
LayoutCraft, saved, opened in a hidden Visio and exported as a picture there. Compared: the shape of the ink box (aspect), the share of
the box that is inked and the mean colour of the ink. Visio's export is cropped to the drawing and small, so this is a coarse check of
what is drawn, not a pixel comparison; look at a pair by eye where it flags one.

| Result | Shapes |
|---|---|
| Same look | 18 of the 21: icons, fibre panels and modules, rack servers front and rear, blade fillers, drive bays, the rack part |
| Found and fixed | The "read-me" / revision-history sheets of three stencils (Dell, HPE, Lenovo). Their title shape has a red or blue `TextBkgnd`; Visio draws that block behind the title, we drew nothing (the rule for a plain shape ignored every block colour). A coloured block of a plain shape is now drawn; a white one still is not (`text_background_in`, unit test `a_plain_shape_shows_a_block_colour_that_is_not_white`). After the fix two of the three (Dell, Lenovo) still flag on mean colour only; by eye they match, the difference is the small export's anti-aliasing |

Not covered: connection points, shape data and text of these shapes; only what is drawn. Each further failure would be its own issue.

## Large drawings (todo T1-11), measured 2026-12-16, edits and building re-measured 2026-12-18

`cargo run --release -p layoutcraft-engine --example large_drawing_bench -- --runs 3 100 500 2000` builds a drawing of N boxes with a label
each and a glued connector from every box to the next (made by the engine's own commands, no third-party file), then times: save, open,
draw the page as SVG and as PNG at half size, move ten shapes, undo. The drawing is built inside one page batch (`begin_batch`/`end_batch`,
one undo step); `--commands` builds it one command at a time instead. Median of three runs; peak memory is the process's peak working set.
Machine: Intel Core i5-8250U (4 cores, 1.6 GHz), 16 GB, Windows 11, release build. The editor (egui window) and the browser build were not
timed: these are engine and renderer steps only.

All three rows are the median of three runs measured on 2026-12-18 after #324 (an edit patches and imports only the shapes it changed,
keeps the node cache up to 5000 top-level shapes, indexes glue and hops, reuses converted connectors and writes the page once) and #325
(a page batch writes many new shapes and connectors once, as one undo step).

| Shapes | Build (batch) | Save | Open | SVG | PNG (0.5x) | Move 10 | Undo | Peak memory |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 100 | 0.1 s | cached | 29 ms | 3 ms | 19 ms | 12 ms | 7 ms | 36 MB |
| 500 | 0.4 s | cached | 140 ms | 16 ms | 102 ms | 26 ms | 16 ms | 125 MB |
| 2000 | 2.1 s | cached | 541 ms | 64 ms | 370 ms | 81 ms | 55 ms | 478 MB |

What it says:

- **Opening, drawing and saving scale roughly with the size** and stay under a second at 2000 shapes (save returns the bytes kept after the
  last edit, so its time is not a measure).
- **An edit is incremental and stays under about 100 ms up to 2000 shapes**: moving ten shapes takes 12 ms at 100 shapes, 26 ms at 500
  and 81 ms at 2000 (was 70 ms, 345 ms and 1984 ms), and undo of that move 7 ms, 16 ms and 55 ms (was 22 ms, 101 ms and 632 ms). The
  node cache keeps the page's resolved shapes up to `MAX_CACHED_NODES = 5000`, and page XML larger than 64 KB is written with a quick
  deflate level after each edit; pages with more than 5000 top-level shapes fall back to the full import.
- **Building with a page batch is quick**: 0.1 s at 100 shapes, 0.4 s at 500 and 2.1 s at 2000 (one undo step for the whole drawing);
  building the same drawing one command at a time (`--commands`) is still quadratic (26 minutes at 2000 shapes with the node cache).
  MCP has `begin_batch`, `end_batch` and `cancel_batch` for the same session.
- Not measured: a drag with the pointer in the app (the engine is called once per drop, not per mouse move), zoom and pan, drawings with
  many pictures, the browser build, and Visio on the same drawings, so there is no claim against Visio here.
- Filed as issues #324 (edit cost) and #325 (the quadratic cost of building a drawing by commands, MCP and scripted use); both are fixed.

## Browser preferences between visits (todo T2-12), checked 2026-12-16

Not built, on purpose. The operator decided on 2026-12-13 that the JavaScript shell in `web/` is to be replaced by the egui app on wasm, and `AGENTS.md` rule 10 allows changes to the shell only for a proven shell bug. A new "clear my settings" button in `web/` would be new behaviour in the code that is going away. What the shell keeps today in the browser's local storage (read from `web/*.js`): `layoutcraft-options` (view options), `layoutcraft-data-sets`, `layoutcraft-ribbon-collapsed`, `layoutcraft-palette`, `layoutcraft-qat` (quick access toolbar), `layoutcraft-favourite-shapes`, `layoutcraft-mcp`, `layoutcraft-author`, `layoutcraft-tip-delay`. Not kept: a language (there is none yet, T3-05), recent files (a browser cannot reopen a file by path; only names could be kept). Carry into the egui-on-wasm host: the same settings through the app's own settings module, a recent-files list of names that reopens through a file picker, and one button that clears all of it. Maintainer decision needed if the old shell should get the clear button meanwhile.

