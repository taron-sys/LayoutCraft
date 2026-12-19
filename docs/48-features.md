# 48. Features and file formats

What LayoutCraft does today. For what is missing or inexact, see [Known gaps](07-known-gaps.md).

## Status

- Early software, released as pre-releases and developed in the open.
- The desktop app and the MCP server share one Rust editing engine (`layoutcraft-engine`); the browser build runs the same
  engine compiled to WebAssembly.
- Fidelity with files made by Microsoft Visio is incomplete. Some notes in this folder predate the move to Rust and still
  describe the old JavaScript editor, so check the code when in doubt.

## Files

- Open: `.vsdx`, `.vstx`, `.vsdm`, `.vstm`, draw.io (`.drawio`, where a filled container is drawn behind the shapes it holds even if the file stores the container after them), Excalidraw (`.excalidraw`), DXF (`.dxf`, desktop app and MCP server:
  the model space as a new drawing with its layers, see `layoutcraft-engine/src/dxf_import.rs`), and LayoutCraft's own model
  JSON (`.layoutcraft.json`, desktop app and MCP server). Stencils (`.vssx`) open in the Shapes pane.
- The older `.vsd` / `.vss` / `.vst` (Visio 2000-2010) and `.vdx` / `.vsx` / `.vtx` files are converted to a new drawing when
  opened (desktop app and MCP server); the app says what could not be carried over ([47](47-legacy-formats.md)).
- Save: `.vsdx`. The writer patches the original package, so parts it does not edit are kept as they were.
- Save the drawing's model as `.layoutcraft.json` (desktop app, File > Save model JSON...; MCP `save` with that ending). The
  file is the model, not the package: picture bytes, master definitions and package-only parts are not in it, and the host
  says what it left behind.
- Export from the desktop app (File > Export): SVG, PDF (all pages), DXF, draw.io (all pages), Excalidraw, PNG, a
  presentation (`.pptx`, one slide per page, each a picture of the page), BPMN 2.0 for the current page, and a single
  HTML web page with a tab per page (or a read-only share file). Saving to draw.io or Excalidraw and opening it again keeps the shapes' sizes, text and
  relative positions, but not the page origin or size (the drawing is placed from its own box); a custom filled shape can come
  back as an SVG-picture shape (the documented fallback), and some connector and Excalidraw text-frame detail is not kept yet
  (#298). The browser shell also exports PNG (and SVG/PNG per page in a ZIP) and can copy the
  selection as an image. The exported SVG is made from the drawing, not from the view: fitting the page to the window
  (Ctrl+Shift+W) or panning and zooming leaves the text positions in the export unchanged (test
  `fitting_the_page_does_not_move_svg_export_text`).
- Print from the desktop app (File > Print, Ctrl+P): every page, as the PDF of File > Export, to a printer of the print queue
  (CUPS `lp` on Linux and macOS, with the printer and the number of copies). On Windows the PDF opens in the system's viewer instead.

## Editing (desktop app)

- Draw and move shapes, resize, rotate, flip, group/ungroup, change z-order, align and distribute, duplicate,
  cut/copy/paste, undo/redo, snapping to grid, shapes and guides, pan and zoom.
- Connectors that stay glued to shapes, and text editing on shapes. Draw them with the connector tool (Ctrl+3) between
  shapes or the empty page, or from the arrows shown around the shape under the pointer (View > Add and Connect Arrows):
  drag an arrow to connect, click it to place a connected shape. Arrowheads are under Home > Shape Styles > Line ends;
  Reverse Ends is in Home > Arrange.
- Several drawings at once (desktop app): File > New tab and File > Open in new tab... open more documents beside the shown one; a document tab strip appears above the ribbon while more than one is open (click a tab to switch, × closes a tab with no unsaved changes; a tab with unsaved changes says so and stays open until saved). Each tab keeps its own drawing, undo history, selection, page position and view. Ctrl+T opens a new tab; Ctrl+Tab, Ctrl+F6 and Ctrl+Shift+Tab move between tabs. Limits: AutoRecover copies only the shown tab, the file-changed-on-disk check runs for the shown tab (and when a tab is shown again), there is no tiling or moving a tab into a second window, and the browser build has New tab but Open in new tab says it is not available there.
- Pages: add, duplicate, rename, delete, reorder; move or copy selected shapes to another page from its tab's menu or by dragging them onto the tab (Ctrl copies); Ctrl+drag the right or bottom page edge to resize the page; link a shape to another page (Link to page...), follow it with Ctrl+click, and return with Back in the page tab strip or Alt+Left; page setup; borders and titles; layers; document properties.
- A Shapes pane with a built-in "Basic shapes" stencil plus stencils you open, among them those of the My Shapes folder (More shapes > My Shapes, [54](54-my-shapes.md)).
- Check a file (File > Check a file..., MCP `validate_package`): a read-only list of what is wrong in a Visio package, by part ([53](53-package-check.md)). A stencil that cannot be opened is refused in plain words.
- Check Diagram (finds loose connectors, overlaps and similar problems), Compare File, Reports (inventory of shapes and
  Shape Data), and comments.
- Visio containers and swimlanes are imported and rendered. The desktop app puts a container round the selected shapes
  (Insert > Container); a container's right-click menu selects its contents, fits it to them, sets its margin and whether it
  grows, locks its membership and disbands it. There is one plain container look, and no callouts or lists ([45](45-containers.md)).
- View > UI color mode (also in File > Options): the window is dark, light or follows the operating system (light when the system does not say; on Linux the desktop portal or the GTK theme settings are read at start, so a later change needs a restart). The name avoids confusion with the drawing's Design > Themes. The drawing
  keeps its own colours; those are Design > Themes and Variants.
## Options (todo T3-06)

2026-12-19. File > Options is one scrollable window with sections: **Ribbon and toolbar** (quick access toolbar, hidden ribbon commands, Restore the defaults), **Appearance and language** (UI color mode dark / light / system, language), **Files and folders** (My Shapes folder, template folder, A4 or US Letter for built-in templates, Clear recent list, stencil pairs US/metric), **SVG files** (the remembered answer for dropped SVG files: ask each time, picture, editable shapes or add to the active stencil), **This drawing** (the shown drawing's glue settings from Snap and Attach) and **AutoRecover**. Controls that already exist elsewhere stay there and edit the same setting: the View tab's UI color mode, the template window's A4 check box, the SVG question's remember box, the Snap and Attach window. `UI color mode` replaces the old label `Palette` (the View ribbon group too), so it is not mistaken for the drawing's Design > Themes.

- **Files.** The two folder fields are typed paths (no folder picker yet); empty means the default. In the browser the folder fields are disabled with a note, since the browser build has no folder access. The settings are kept in `myshapes.txt`, `template-folder.txt`, `template-a4.txt` and `recent.txt` (cleared) and the language in `language.txt`.
- **Language.** Only English is built in so far; the list shows the languages in the language tables, and a second language appears here once one is added and reviewed.
- **SVG choice.** Choosing "Ask each time" forgets the remembered answer (the same as unticking "Remember my choice" in the SVG question), so the question comes back for dropped files; Insert > Picture always asks.
- **This drawing.** The same glue controls as Snap and Attach (attach where dropped, connection points, and the four kept-for-other-programs bits); each change is one undo step. Ruler & Grid, container settings and page setup stay in their own windows because they belong to a page or shape.
- **Not moved here:** view toggles and snap strength (View tab and Snap and Attach), wheel zoom, auto layout or other per-command settings.
- **Restore the defaults** resets the quick access toolbar and hidden ribbon commands only, as before.
- Tests: `options_gathers_the_scattered_settings_and_changes_them` (every section and label, UI color mode changes the theme and says its new name, glue change one undo step, template paper, clear recent, language and SVG choices shown); the control-name test opens Options and finds every control named; `options_customise_the_quick_toolbar_and_the_ribbon` still passes.

- Keyboard shortcuts are listed under Help > Keyboard shortcuts.

## Browser version

A few commands are not in the desktop app yet. They appear greyed out in its ribbon with the hover text
"not in the native app yet". PNG export and copy as image are in the browser shell.

## AI assistant

The [MCP server](32-mcp.md) exposes drawing tools to any MCP client. The desktop app's
Help > AI assistant (MCP) window shows the client configuration.

## Header and footer on printed pages (todo T2-13)

2026-12-16. Print has a header and a footer, each with a left, a centre and a right part (File > Print). A part may use `{title}` (the first page's name), `{date}` (today, UTC, read by the app), `{page}` and `{pages}`. The text is added to every page of the PDF that Print and File > Export make from the engine: `Engine::export_pdf_marked(scale, paper, fonts, pictures, &PageMarks)` (`layoutcraft_engine::pdf::PageMarks`). Without marks the file is byte for byte the one written before (test).

- **Where:** Helvetica 9 pt, dark grey, 24 pt from the paper's edge: the header's baseline 24 pt below the top, the footer 15 pt above the bottom. Left parts start at the left margin, right parts end at it, centre parts are centred (widths from the font's metrics). A drawing that fills the whole sheet is printed over by the marks; there is no setting to shrink the drawing.
- **Limits:** only pages that stay vector pages get marks; a page the PDF carries as a picture gets none (`PdfExport::marks_skipped`, named in the status line after printing). Characters outside Latin-1 print as `?`. The Print Preview does not draw the marks. The fields are kept for the session, not in the file or the settings.
- **Direct printing on Windows (the print spooler route, chosen by the operator 2026-12-16):** Print now sends the pages to the chosen printer on Windows (default: the default printer; the list comes from `EnumPrintersW`). Each page is drawn as a picture at up to 300 dpi (`Engine::print_page_rgba`) and sent with GDI (`CreateDCW("WINSPOOL")`, `StartDocW`, `StartPage`, `StretchDIBits`, `EndPage`, `EndDoc`; `AbortDoc` when anything fails), so any printer with a driver prints it, also one that does not read PDF. Copies are repeated inside one job. A page larger than the printable area is scaled down to fit and centred, and the status line says so; a page that fits keeps its size. The header and footer are drawn as text in Arial 9 pt with the printer's own fonts (not through the PDF). "Open as PDF" is still there beside Print, for the viewer. Code: `print.rs`, module `spooler` (windows-sys features `Win32_Graphics_Printing`, `Win32_Storage_Xps`).
  - **Tried:** the page placement, the colour-order conversion and the mark positions as tests; the printer list read from this machine (read only). **Not tried: an actual print.** No job was sent to a printer or to "Microsoft Print to PDF" while developing; the first real print has to be checked by hand: pick a printer, print a two-page drawing with a header and footer, and look at the paper (or the PDF) for the picture's place and size, the marks, and the page count.
  - **Limits:** the job is built on the window's thread, so a long drawing holds the window while it prints; pictures are not vector (large text is soft at 300 dpi, and files are bigger in the queue than a PDF); no paper size, orientation or tray choice (the printer's defaults are used); no progress bar or cancel.
- **Tests:** `layoutcraft-engine/tests/pdf_marks.rs` (page numbers per page, inside the sheet, left < centre < right, no marks = same bytes); the print dialog's fields are in the control-name test of the app.

## Diagram from a table (todo T2-04)

2026-12-16. File > "Diagram from a table..." (and the MCP tool `import_table`) makes a diagram from CSV text: one rounded box per row, and a connector from each row's parent to it. The code is `layoutcraft-engine/src/table_import.rs` (`preview`, `Engine::import_table`), so the app and the MCP server give the same result.

- **Format.** Comma, semicolon or tab separated (found from the first line, or given). Fields in double quotes may hold the delimiter, line breaks and `""` for a quote. Blank lines are skipped; a byte order mark is ignored; CRLF or LF. The first row is a header unless told otherwise. Columns are counted from 1 in the window and the tool. The id column names a row, the label column is the text of its box (default: the id), the parent column holds the id of the row's parent (empty: a root; no parent column at all: a grid without connectors).
- **Limits (refused with a message, never cut):** 200 rows, 64 columns, 2 MB. No file or network access in the engine: the app reads the file you type in, the tool reads only below its root (and `csv` text needs no file).
- **Layout.** A tidy tree: leaves side by side, a parent centred over its children, one level per row, from the page's top left; boxes 1.6 x 0.6 in. The page is made larger when the diagram does not fit (nothing is moved or deleted). Placed as new shapes: the document's own styles apply.
- **What it tells you (preview and result `warnings`):** an empty id (row left out), an id used twice (the later row left out), an empty label (the id is shown), a parent that is not a row, a row that is its own parent, a loop of parents (each becomes a root, the loop is cut).
- **One undo step.** All boxes, connectors and the page growth are one step (`collapse_history`); a failure part way undoes what it did and returns the error.
- **Tests.** The reader (quotes, blank lines, CRLF, BOM, delimiters, limits), the tree layout, the warnings, one undo step and the page growth (`tests/table_import.rs`), the MCP tool below the root (preview, draw, outside the root, both or neither input), and the app window (draws on the button, one undo) and its control names.
- **Not built:** choosing columns by header name (columns are numbers), several parents per row, extra columns as shape data, an import that adds to a tree already drawn (it always adds new boxes), a file picker in the window (the path is typed), and the page tab it draws on is the current one.

## AutoRecover (todo T2-01)

2026-12-16. Code: `layoutcraft-app/src/autorecover.rs`, the timer and the offer in `main.rs`.

- **What it does.** While the drawing has unsaved changes, the app writes a copy of it every few minutes (1, 2, 5, 10 or 30; default 5) into `recovery/` of the settings folder (the per-user folder, or the portable one). The copy is written under a name the offer does not read and then renamed, so a kill in the middle leaves the earlier copy. It never writes to the original file. A drawing without unsaved changes has no copy: a clean save, a new or another drawing, switching AutoRecover off and a normal exit delete it.
- **After a crash.** At the next start the window "Recovered drawings" lists the copies of runs that are gone (name of the original, how long ago). Open opens the copy as an **unsaved** drawing with no file name, so Save asks for a name and cannot replace the original by accident; the status line says which file it was a copy of. Discard deletes the copy; closing the window leaves the copies for the next start. A copy that was opened stays on disk until the run ends normally, so a second crash loses nothing.
- **Two apps at once.** Each running app touches a lock file beside its copy every 30 s; a copy whose lock is younger than two minutes belongs to a running app and is not offered to another one. A copy with no lock, or an old one, is offered. This does not use the process list, so a process number that is reused cannot hide a copy; the price is that a copy of an app that crashed less than two minutes ago is offered only at the start after that.
- **Setting.** Options: a check box and the interval, kept in `autorecover.txt`. A test run neither reads nor writes the user's own files.
- **Tests.** The setting; a copy written and the app "killed" (no discard) found by a later run, holding exactly what was written, with the original byte for byte unchanged; a running app's copy not offered; a clean save and a half-written file; the app writes a copy of an edited drawing, not of a clean one, respects the interval and removes the copy when switched off; a recovered copy opens unsaved with no path. **Not done:** a test that kills a real process (the kill is simulated by not cleaning up), and a manual check in the running app.
- **Not covered:** only the one open drawing is copied (the app has one drawing window); the copy is a whole file each time (a very large drawing takes as long as a save, on the window's thread); the browser shell has no AutoRecover.

## Mermaid flowchart import (todo T2-03)

2026-12-16. The MCP tool `import_mermaid` (engine: `layoutcraft-engine/src/mermaid.rs`, `Engine::import_mermaid`) draws Mermaid flowchart text on a **new page** as one undo step and returns `{page, nodes, connectors, losses}`. The first page and everything else in the drawing are left alone. Desktop File > Open (or dropping a file) opens a `.mmd` or `.mermaid` file as a new drawing with this reader (2026-12-19).

| Mermaid | Becomes |
|---|---|
| `flowchart` / `graph` with `TD`, `TB`, `BT`, `LR`, `RL` (default TD; fenced ```` ```mermaid ```` text accepted) | the direction of the layers |
| `A`, `A[text]`, `A("text")`, `A{text}`, `A((text))` | rectangle, rounded box, diamond, ellipse |
| `A([text])` stadium, `A[[text]]`, `A[(text)]`, `A[/text/]`, `A>text]`, `A{{text}}`, `A(((text)))` | a rounded box, plain box, plain box, plain box, plain box, diamond, ellipse; **reported** as drawn plainer |
| `-->`, `---`, `-.->`, `==>`, `--o`, `--x`, `<-->` | a connector; dotted, thick, circle/cross ends and two-way arrows are **reported** as drawn plain |
| `-->|text|`, `-- text -->`, `-. text .->`, `== text ==>` | the connector's text |
| `A --> B --> C`, `A & B --> C & D`, `;` between statements | chains and groups: a connector for every pair |
| quoted labels `A["text (with) brackets"]`, `<br/>` | the label, with a line break |
| `%% comment` | ignored |
| `subgraph ... end`, `direction` in a subgraph | **not drawn as a frame**; the nodes are drawn, reported |
| `style`, `classDef`, `class`, `linkStyle`, `click` | ignored, reported once each kind |
| other diagram types (`sequenceDiagram`, `classDiagram`, ...) | refused with a message naming the kind |

Layout: layers by the longest path from a node nothing points at (a link back to an earlier node is ignored for the layers), nodes of a layer in the order the text first names them, layers centred, 1.6 x 0.7 in boxes; the page is made large enough. A later mention of a node with a label names it. Limits: 200 nodes, 200 KB; more is refused, not cut. A line that cannot be read stops the import with its line number and nothing is added.

Tests: the reader (shapes, labels, chains, quotes, comments, the loss messages, refusals, layers with a loop), the new page and its one undo step down to the bytes, the directions, a refused text adds nothing, and the MCP tool (new page, losses, below the root, not both inputs).

**Export as Mermaid text (2026-12-19).** `Engine::export_mermaid(page)` (MCP `export` with `format: "mermaid"`, and File > Export > "Mermaid flowchart" as `.mmd`) writes a page as a `flowchart` in the subset above: each plain box, rounded box, ellipse or diamond is a node (`n1`, `n2`, ... in page order) with its text; glued connectors between two of them are arrows, with their text as a link label. The direction is chosen from the layout: left to right when the nodes lie wider than tall, otherwise top to bottom. What cannot be written is in `notes`: shapes that are not a plain box, ellipse or diamond (lines, free forms, triangles, pictures, groups), connectors without two glued shape ends, positions and styles (Mermaid stores no layout), a `|` in a link's text (written `/`), and shapes without text (they come back with the node id as text). A double quote in a node's text is written as Mermaid's `#quot;` and a line break as `<br/>`. Tests: `mermaid_export.rs` unit test and `layoutcraft-engine/tests/mermaid_export.rs` (an imported chart written and read back, LR kept, the notes). **Not built:** subgraph frames, link and node styles, sequence and class diagrams; the writer's connector styles are not set (all links are plain arrows).

## Graphviz DOT reader (todo T4-07, engine and MCP)

2026-12-17. `Engine::import_dot(text, name)` and the MCP tool `import_dot` (tool 94) draw a DOT graph on a NEW page in one undo step, with the layered
drawing of the Mermaid reader (`draw_flowchart`). Written from the public DOT grammar; no Graphviz code was read or used (AGENTS.md 15).

- **Read:** `digraph` / `graph` (also `strict`), node statements with `label` and `shape` (box-like, ellipse-like, diamond, rounded), edges `->` and `--`,
  chains `a -> b -> c`, groups `a -> {b c}`, edge `label`, `rankdir` (TB, LR, BT, RL), quoted and unquoted ids, `//`, `/* */` and `#` comments.
- **Reported in `losses`, not drawn:** subgraph and cluster frames (their nodes are drawn), colours, fonts, sizes, line styles, arrow heads, `node [..]`
  and `edge [..]` defaults, ports, an undirected graph's missing arrows (drawn with arrows). Other text is refused with its line.
- At most 200 nodes and 200 KB. Tests: `dot.rs` unit tests, `layoutcraft-engine/tests/dot_import.rs`, the MCP test.
- **Not built:** a window inside the app (desktop File > Open opens `.dot`/`.gv` as a new drawing, 2026-12-19; the table window is the model), HTML-like labels,
  `record` field shapes, edge ports.

## GraphML reader (todo T4-07, engine and MCP)

2026-12-19. `Engine::import_graphml(text, name)` and the MCP tool `import_graphml` (tool 102) draw a GraphML graph on a NEW page in one undo
step, with the layered drawing of the Mermaid reader (`draw_flowchart`, top to bottom because GraphML stores no layout). Written from the
public GraphML format description; no GraphML tool or library code is used, and the XML is parsed with `roxmltree`, bounded to 200 KB and
refusing a DTD.

- **Read:** `graphml`, `key` (with `for`, `attr.name` and a `<default>`), `graph` with its `edgedefault` (or an edge's `directed`),
  `node` and `edge` with `data`. A node's label is the text of its `label` or `name` key (not case sensitive), else the node id; an edge's
  label is the text of its `label` or `name` key. A node's `shape` key may be box-like (rectangle, box, square, plain box), rounded (round,
  rounded, stadium), ellipse-like (ellipse, oval, circle) or diamond; else a box. Key defaults are used when a node or edge has no data for
  the key. At most 200 nodes and 200 KB.
- **Reported in `losses`, not drawn:** other node, edge and graph data (by key name), unknown keys, nested graphs (their nodes are drawn
  flat), graph-level and node extension elements of other vocabularies (such as yEd's shape nodes, which leaves the node named by its id),
  ports, hyperedges, `<desc>` descriptions, an undirected graph or edge (drawn with arrows from the source to the target), and an edge that
  names a node that is not in the file (left out). Malformed XML, a DTD, a root that is not `<graphml>`, and a graph with no nodes are
  refused in plain words.
- Tests: `graphml.rs` unit tests, `layoutcraft-engine/tests/graphml_import.rs` (hand-written GraphML of our own), the MCP test and a tool-list
  entry.
- **Not built:** a window inside the app (desktop File > Open opens `.graphml` as a new drawing, 2026-12-19), layout coordinates or colours/fonts/styles, GraphML ports, nested-graph frames,
  hyperedges.

## Export to a presentation (todo T4-01, engine, MCP and desktop)

2026-12-17. `Engine::export_pptx` and `export` with format `pptx` (MCP) write a `.pptx`: one slide per page, each a picture of the page (PNG at 192
pixels to the inch), the page name as the picture's alternative text. The slide size is the first page's size (at most 56 inches, the format's limit,
the page scaled down to fit); a page of another size is fitted inside it. **The slides are pictures, not editable shapes.** The package follows the
public Office Open XML layout (one master, one blank layout, a plain theme of our own); the test reads every part back (well formed XML, PNG pictures,
slide count and size). It was NOT opened in PowerPoint or another presentation program: that check is still to do on a maintainer's machine.
`zip` (MIT, already used by `layoutcraft-vsdx`) became a dependency of `layoutcraft-engine`.

2026-12-19. File > Export in the desktop app offers "Presentation (.pptx: every page as a slide picture, not editable shapes)" and writes the
same package (`desktop_export` in `layoutcraft-app/src/main.rs`); the status line says how many slides were made and that they are pictures, not
editable shapes. Test: `the_export_window_offers_a_presentation` (the window lists it and the desktop path writes a presentation package, not the
SVG fallback).

Not built: speaker notes, editable shapes on the slides, a choice of pages, hyperlinks.

