# Changelog

What changed for people who use LayoutCraft, newest first. Each line names the pull request it came from. The newest
section is **0.3.0** (18 December 2026, prepared for tagging); anything under "Not released yet" came after it. How a release is
put together: [docs/68-release-checklist.md](docs/68-release-checklist.md).

Entries up to 322 were written from the titles and descriptions of the merged pull requests; the notes of the earlier releases are on
the GitHub releases page.

## Not released yet

- Export a presentation (`.pptx`) from the desktop app: File > Export offers Presentation..., one slide per page, each a picture of the page (not editable shapes).
- GraphML graphs: MCP `import_graphml` draws a GraphML file on a new page as boxes, connectors and labels, and reports what it did not draw (layout, colours, other data, ports, undirected arrows, nested graph frames, other vocabularies).
- Hover tips for AI assistants: MCP `shape_tip` reads or sets the screen tip of a shape (Visio's Comment cell; an empty text removes it).
- Accessibility test: the control-name test now also opens the File page, Options, Print Preview, Export, Check a file and Open and Repair windows; every control in them has a name for assistive technology.
- New from template: two more built-in templates of our own, Network (router, switch and three devices) and Floor plan (three rooms around a hall with a table).
- Mermaid export: `Engine::export_mermaid`, MCP `export` with `format: "mermaid"` and File > Export > Mermaid flowchart write a page as Mermaid `flowchart` text (boxes, ellipses and diamonds as nodes, glued connectors as links), reporting what is not written in notes.
- Pages: drag selected shapes onto another page's tab to move them there (hold Ctrl when releasing to copy), and Ctrl+drag the right or bottom page edge to resize the page; one undo step each.
- Page links: link a shape to another page (right-click > Link to page..., or the Sub-address field of the Hyperlinks window), follow it with Ctrl+click or the right-click menu, and go back with Back in the page tab strip or Alt+Left.
- Several drawings at once: File > New tab (Ctrl+T) and File > Open in new tab... open more documents in tabs with their own undo histories; switch with Ctrl+Tab / Ctrl+F6 / Ctrl+Shift+Tab or by clicking a tab, and close clean tabs with ×. A tab with unsaved changes stays open until saved; AutoRecover covers the shown tab only.
- Options in one window: File > Options now has sections for Ribbon and toolbar, Appearance and language (the colour mode, renamed "UI color mode"), Files and folders (My Shapes and template folders, built-in template paper, Clear recent list, stencil pairs), SVG files (the remembered choice, with Ask each time to forget it), This drawing (glue settings) and AutoRecover. Existing controls stay and edit the same settings; language choice appears once a second language is built in.
- Docs: the README and overview no longer say Visio 5 files cannot be opened; they have been read since 2026-12-01 (docs/47), with the remaining limits there.
- Visio 5 shape data: the legacy reader now reads shape data rows of version 5 drawings, stencils and templates (row names, values, prompts, labels, formats, types, sort keys and invisible flags), so imported walls, dimensions and page sheets keep their Shape Data; formula-driven values remain empty as with other binary formulas.
- Visio 5 dimension text blocks: the legacy reader now reads the text block background, margins and vertical alignment of version 5 drawings, skips non-zero padding before the text transform, and reads custom entries of the file's colour table (a floor plan's custom-coloured dimension label is no longer black, and its text is placed at its own pin).
- Visio 5 master instances, hatched fills and text fields: version 5 shapes keep their master, style and sub-shape references (a floor plan's room now shows its green hatched fill and its walls are white with a thin outline instead of black), fill records behind padding are read, and text fields show their saved values (with their Field rows, so Visio shows them too); a field placeholder no longer leaves its hidden bytes in the text.
- Visio 5 formula-driven text block sizes: the legacy reader reads the text transform's formula blocks (TEXTWIDTH, TEXTHEIGHT, GUARD, MAX and the usual references and operators), writes them on converted shapes and marks instance cells Inh, so Visio recalculates the dimension labels' block sizes exactly; a stray byte in version 5 paragraph records no longer turns the bullet flag on and widens text.
- Desktop Mermaid, DOT and GraphML import: File > Open (or dropping a file) opens `.mmd`/`.mermaid`, `.dot`/`.gv` and `.graphml` as a new one-page drawing and says what was drawn and left out, as the AI-assistant tools already did.
- draw.io containers: a filled container is drawn behind the shapes it holds even when the file stores the children before the container.

## 0.3.0 (18 December 2026)

The changes since 0.2.5.

### Highlights

- **BPMN 2.0 process diagrams (based on BPMN 2.0, in progress).** Open and export `.bpmn` files with a BPMN stencil of our own,
  open Bizagi `.bpm` files read-only, and check a process for common mistakes with Process > Check Process in the desktop app or
  `check_bpmn` in an AI assistant (#339, #341).
- **The browser build is now the desktop app itself,** compiled to WebAssembly; it replaces the separate JavaScript page and opens,
  saves and exports drawings in the browser (#306).
- **Large drawings stay fast.** An edit patches and re-imports only what changed: moving ten shapes on a 2000-shape drawing takes
  81 ms instead of 1.98 s. A page batch builds a 2000-shape drawing in about 2 seconds instead of 26 minutes, as one undo step (#342, #343).
- **Easier drawing:** pulling a connector marks the connection point it will land on before release; stacked ribbon buttons share one
  width with centred names; shapes and connectors can be made with the keyboard (#345, #344, #340).
- **For screen readers,** the page, its shapes and connectors are exposed in the accessibility tree with their text, bounds and
  selected state (automated check; reading by a real screen reader is not yet verified) (#340).

### New in the desktop app

- BPMN 2.0 process files: File > Open reads `.bpmn`, File > Export writes the shown page back as `.bpmn`, and the drawing uses our own
  BPMN stencil (139 shapes: events, gateways, tasks, sub-processes, data, pools and lanes) (#339).
- Bizagi Process Modeler files (`.bpm`), read-only: each diagram page becomes a page with pools, lanes, tasks, events, gateways,
  sub-processes, data and associations; descriptions and custom extended attributes become Shape Data, embedded attachments are
  reported by name and size but not imported, and a `.bpm` file is never written back. The drawing saves as `.vsdx` or exports as
  `.bpmn` (#339).
- Process > Check Process runs the BPMN check on the shown page and lists each finding with severity and rule in words, a link that
  selects the shape, a count per severity, Check again and Save list as CSV; a page with no BPMN shapes is explained (#341, #344).
- Pulling a connector with the Connector tool, or dragging a connector end, marks the connection point the connector will land on,
  snaps the preview route to it and names the shape and connection point in the status bar (#345).
- Shapes and connectors can be made with the keyboard only: with a draw tool chosen, Enter places its shape at the centre of the view
  (or beside the selected shape, connected); Ctrl+Shift+Enter connects the selected shape to the next one, or two selected shapes
  (#340, fixes #327).
- Ribbon layout: buttons stacked in one column share a width with centred names; large buttons keep two-line names inside their box;
  on a narrow window the ribbon scrolls sideways as soon as its commands no longer fit and keeps one height (#344, #340, fixes #338).
- For screen readers, the page and its shapes and connectors are exposed in the accessibility tree with their text or alt text,
  bounds and selected state, and Tab selection updates it (#340, issue #328).

### Faster large drawings

- Moving shapes patches and re-imports only the shapes that changed instead of the whole page: moving ten shapes takes about 26 ms on
  a 500-shape drawing and 81 ms on a 2000-shape drawing (was 345 ms and 1.98 s), and undo of that move 16 ms and 55 ms (was 101 ms and
  632 ms) (#342, fixes #324).
- An open page batch collects drawn shapes, their text and connectors and writes the page once as ONE undo step: building a
  2000-shape drawing takes about 2 seconds instead of 26 minutes one command at a time (#343, fixes #325).

### Browser build

- The browser version is now the desktop app itself, compiled to WebAssembly (it replaces the separate JavaScript page, which is
  removed). It opens drawings by the browser's file chooser or by dropping a file, saves and exports as downloads, and keeps its
  settings in the browser. It is early: some commands (printing, checking a file, pictures, SVG files) say they are not available in
  the browser yet. See [docs/71-browser-host.md](docs/71-browser-host.md) (#306, fixes #295).
- The browser build opens a `.layoutcraft.json` model file with File > Open model JSON and saves it as a download (#340, fixes #296).

### MCP server (for AI assistants)

- `import_bpmn` (for `.bpmn` and `.bpm` files), `export_bpmn` and `check_bpmn` cover BPMN drawings and process checks (#339, #341).
- `begin_batch`, `end_batch` and `cancel_batch` collect drawn shapes, text and connectors into one undo step (#343).
- 101 tools in all.

### Known limits

- BPMN support is based on BPMN 2.0 and still in progress: not every file feature is drawn or preserved, `.bpm` files are read-only,
  and the BPMN check does not make a model complete or executable.
- The browser build is early: printing, checking a file, pictures and SVG files are not available there yet, and there is no hosted
  browser version.
- Accessibility: the tree is checked by a test; reading by a real screen reader is not yet verified.
- The Windows builds are not code-signed yet.

## 0.2.5 (17 December 2026)

The changes since 0.2.0.

### Highlights

- **Connectors you can pin.** A connector can keep the route you gave it instead of being rerouted automatically (#322, measured
  against Visio's reroute settings in #321).
- **Open and edit a part of a group** on the desktop, and select, move, align and format shapes with Visio's keys (#268, #266, #265).
- **Visio's drawing windows on the desktop:** Page Overview, Snap and Attach, Ruler and Grid, Text, Styles, Shape Formulas (#275, #274,
  #280, #276, #283, #286).
- **Older and more formats:** a reader for AutoCAD drawings (R13 to R2018, #315), and draw.io and Excalidraw files that say what was
  left out when they are opened (#313, #312).
- **A bigger MCP toolbox for AI assistants:** open, save and compare the model file, containers, comments, guides, quick styles,
  Change Shape, Tidy Spacing, a picture of a page, editable document properties (#314, #288, #287, #289, #322).
- **Built-in stencils in the Shapes panel**, with connection points taken from their SVG sources (#317, #316).
- **One program.** The AI assistant (MCP) server is inside the app (`layoutcraft-app --mcp`); every package holds one program, and on
  Windows the app opens no console window (#332).
- **Safer work:** AutoRecover keeps a copy of unsaved changes, the app asks before closing a drawing with unsaved changes, and
  File > Version history keeps what each Save replaced.
- **Print properly:** headers and footers, and on Windows printing straight to a printer.
- **More ways in:** a diagram from a CSV table, Mermaid flowcharts and Graphviz DOT graphs (MCP), and automatic page layout.
- **A colour picker** with a hue ring and a triangle, in every colour window.

### New in the desktop app

- File > Export offers PNG (#322). Document properties (title, subject, author, keywords, company, description) can be edited (#322).
- Command search finds a command even with a one-letter typo (#322).
- Draw tab with the drawing tools; Pencil, Freeform and Arc tools; Edit Points can add a point on a line and bend a line into an arc;
  Edit Points works on shapes with several geometry sections (#291, #269, #270, #284).
- Connection Point tool places points on turned and flipped shapes (#277). Ctrl+Shift+4 picks the text block tool (#285).
- Layers: Active, Snap and Glue switches, kept in the file (#278). Select menu: by layer and by master (#272).
- Rulers count in the drawing's unit on a scaled page (#279); ruler guides can be added and moved by keyboard (#281).
- Shape Data: number and date fields, rename, move a field up or down (#271). Copy Format also copies gradients, patterns, effects and
  line ends (#273). Copy as Picture copies the selection (#282).
- Callouts: the relationship, the tail, attach and detach (#320).
- Opening draw.io and Excalidraw tells you what was left out (#313).
- My Shapes: a long folder scrolls and can be searched (#304); the menu has a fixed width (#319); one arrow on submenus (#301).
- Stencil equipment labels can be shown, hidden and moved (#302).
- Save writes over the opened drawing (#265).

### Better fidelity with Visio drawings

- Document parity D to H: hidden labels of stencil masters, legacy drawing text and the Segoe stand-in, turned text blocks and
  missing-font stand-ins, theme line styles of the named theme part, text reflections, ports of scaled old stencils (#257, #262, #267,
  #294, #299).
- Containers measured and matched; Visio-measured notes on callouts, lists and reroute settings (#316, #318, #321).
- A glued connector end follows its shape when the other end is loose (#264). Align follows the shape selected first (#266).
- Stencils: connection points from SVG sources and built-in stencils in the panel (#317).

### MCP server (for AI assistants)

- The MCP server is inside the program: `layoutcraft-app --mcp --root <folder>` starts it without a window, and Help > AI assistant writes that configuration. Every package (Windows zip and MSI, Linux, macOS) holds one program; on Windows it opens no console window any more when started from the desktop.
- Tools for containers, comments and ruler guides (#288); quick styles, line ends and reversing a connector (#287); Change Shape, Tidy
  Spacing and moving a text block (#289); open, save and compare the model file (#314).
- `page_picture` returns a bounded PNG of a page; `document_properties` reads and edits the properties (#322).
- Pinned connector routes: `set_connector_route` and `move_connector_segment` (#322).

### Exports

- The document description goes into the exported SVG (a `<desc>`) (#322).

### Fixes and small changes

- Delete of a member picked inside a group leaves no residue (#293). Issue triage fixes (#305, #307).
- README: a search-friendly first screen, alt text and a FAQ (#303, #260).

### Also in this release (pull requests 326, 330, 333, 334)

- The Styles window is named "Named styles" and says what it is for (the drawing's saved styles, against the one-click looks of Shape Styles).
- Closing the window with unsaved changes asks first: Save and quit, Quit without saving, or Cancel.
- The connect arrows of a turned shape turn with it, and a new neighbour is placed out of the side the arrow is on.
- Fix: the plain connector arrowhead ignored the end size (small, large ...); it follows it now, and the medium size is unchanged. A drawing with such arrowheads at another size exports slightly differently, so the recorded DXF, PDF and web page comparisons of four private drawings were re-recorded.
- Fix: Fill, Line and Line ends showed two arrows (a drop-down and a sub-menu arrow) inside a menu.
- Fix: the Edit text window wraps its rows of buttons instead of growing as wide as the longest row.
- Fix: Save style in the Styles window gives a new style to the selected shapes (two undo steps: the style, then its use); saving a style that exists still only changes that style.
- A colour picker with a hue ring and a saturation/brightness triangle, a before and after swatch, sliders for red, green, blue, hue, saturation and brightness, and the code field. It is used in the Fill, Line, Text and Paper colour windows, the layer colour and every colour swatch; the New style form has a swatch next to each colour code.
- Fix: a bump on a line stayed (or did not appear) when the connector it crosses was changed by dragging a segment or an end; the hops of the connectors around it follow now.
- Fix: the shape context menu read "Add to stencil&"; it is "Add to stencil...".
- Fix: dragging a connector segment sideways moved a vertical segment the opposite way (a horizontal drag of a vertical segment went the other direction by the same amount); it now follows the pointer.
- Fix: a selected group (or a part of one) had no blue connect arrows; they now go round the box that holds the group and add a neighbour connected to the whole group.
- MCP tool `set_line_jumps`: read or set which lines hop and the look of the hop.
- Export to a presentation (MCP `export` with format `pptx`): one slide per page, each a picture of the page. Not checked in PowerPoint yet.
- File > Version history...: each Save keeps what the file held (the last 20, in the settings folder); open one as a new unsaved drawing.
- Graphviz DOT graphs can be drawn on a new page (MCP tool `import_dot`): nodes, edges, labels, shapes and direction; what is not drawn is reported.
- Page setup has Line jumps and Line jump style: choose which crossing lines hop and the shape of the hop; the connectors' hops follow, one undo step.
- File > Undo history...: a list of the undo steps with their names; pick one to undo back through it.
- File > Link data to shapes...: put the columns of a CSV table into the Shape Data of the shapes whose text is the key; typed values are kept; one undo step.
- Link a table to shapes by a key (MCP tool `link_data`): the columns become Shape Data, a refresh keeps hand-typed values; one undo step.
- Right-click on the empty page > Lay out the page...: direction and spacing choices, a count of the shapes that would move, one undo step.
- Automatic layout (MCP tool `layout_page`; the engine can do it, the desktop command is next): shapes go into layers along their connectors, top to bottom or left to right, with a preview and one undo step.
- File > New from template has three templates of our own: Flowchart, Org chart and Timeline, on US Letter or A4.
- Groundwork for other languages: texts live in a message table with an English fallback and a test that every language has every text (one window moved over so far; no second language yet).
- Key tips: tap Alt to see a letter under each ribbon tab (the same letters as Visio) and press it to pick the tab.
- Tables: the MCP tool `create_table` draws a table as a group of rectangles with its texts and a header row. Visio has no table object, so it opens there as ordinary shapes.
- Lists: the MCP tool `create_list` puts shapes into a list that lines them up in one direction with Visio's gap (the engine can do it; no desktop menu entry yet).
- MCP: tools to list, add, attach and detach callouts (a shape tied to a target, with a tail that follows it).
- Connector routing: measured in Visio that a connector with a bend keeps clear of the other shapes on the page and a straight one does not. The engine can now do the same (`avoid_shapes`, off by default until the conformance gate has been run).
- When the open file is changed on disk by something else (a cloud drive, a colleague), the app asks: reload it, keep your version, or save yours as a copy. A Save never writes over such a change without asking.
- Review changes: File > Review changes... marks the drawing as Before, lists what was added, removed or changed afterwards, and keeps the whole batch as one undo step or puts the drawing back (one Undo brings the rejected changes back). The MCP tools `review_begin`, `review_changes`, `review_accept` and `review_reject` do the same for an AI assistant.
- File > Export > Share file (and MCP `export` with format `share`): one read-only HTML page with page tabs, pan and zoom, shape data on click and the comments with their replies, for people without LayoutCraft or Visio. It loads nothing from anywhere.
- Comments can be answered: a Reply button in the Comments window (threads are shown together) and the MCP tool `reply_comment`. Visio shows a reply as a comment of its own.
- MCP tool `import_mermaid`: a Mermaid flowchart becomes a new page of shapes and connectors in one undo step, with a report of what was not drawn.
- AutoRecover: unsaved changes are copied to a recovery folder every few minutes (Options: on/off and interval); after a crash the app offers the copies and opens one as an unsaved drawing, never over the original.
- Shapes pane: a Quick Shapes area (the most placed shapes of the open stencils, kept between sessions) and an Options choice of US or metric for stencil pairs.
- Diagram from a table: File > "Diagram from a table..." and the MCP tool `import_table` draw a box per CSV row and a connector from each row's parent (a tree), with a preview and warnings, as one undo step.
- Print on Windows sends the pages to the chosen printer through the print spooler (a picture of each page at up to 300 dpi, with the header and footer as text); "Open as PDF" stays as a second button.
- Print and PDF pages can carry a header and a footer (left, centre, right; `{title}`, `{date}`, `{page}`, `{pages}`), set in the Print dialog.
- Right-click a page tab: Move the selection here / Copy the selection here (one undo step; connectors between the shapes go along).
- Accessibility review: the shape search, layer name and icon-only ribbon buttons now have names for screen readers, a test checks the control names of the main screens, and the findings are in `docs/69`.
- Hover tips on shapes: a "Screen tip" field in the Shape Fields window, stored in the shape's `Comment` cell as Visio does, and shown when the pointer rests on the shape.
- draw.io import: the module, curly bracket and UML frame shapes are drawn as themselves instead of a plain box.
- File > New from template...: a list of `.vstx` templates from a chosen folder and the usual Office template folders, with a search box; the new drawing is unsaved and the template file is not changed.
- The file check also reports, as warnings, a wrong root element, a page or master without an ID, a `Rel` without `r:id` or pointing at an undeclared relationship, and shapes, cells or connections missing a required attribute; none fired on 1,733 Visio-saved files.
- A coloured text background of a plain shape is drawn (the red or blue title bar of the read-me sheet at the start of several vendor stencils was missing); a white one still is not.
- A theme whose scheme numbers are written with spaces around `=` or in double quotes is read (a drawing with such a theme lost its colours).
- An unfilled label on a drawing with several theme parts takes the variation colour darkened by its font style, as Visio draws it
  (the labels of some Azure drawings were pale grey).
- MCP `shape_parts` lists the painted parts of a stencil shape so one part can be recoloured alone with `style_shapes`; the desktop inspector has a Parts list with a colour and an Apply button per part (one undo step each).
- A keyboard shortcuts manual ([docs/67-keyboard-shortcuts.md](docs/67-keyboard-shortcuts.md)), a release checklist and a draft of the next release's notes ([docs/70-release-draft-next.md](docs/70-release-draft-next.md)).

## 0.2.0 and earlier

See the [releases page](https://github.com/taron-sys/LayoutCraft/releases).
