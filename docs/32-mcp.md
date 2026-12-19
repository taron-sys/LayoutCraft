# 32. MCP server (Model Context Protocol)

`layoutcraft-mcp` (crate `rust/layoutcraft-mcp`, see also [35](35-mcp-native.md)) lets an AI assistant (Claude Code, Claude Desktop, any MCP client) create and edit LayoutCraft drawings. It drives the same engine
(`layoutcraft-engine`) as the desktop app and the browser shell, so every format they handle works here too. No network, no shell: stdio only, one JSON-RPC 2.0 message per line
(protocol revisions 2025-06-18, 2025-03-26, 2024-11-05; spec: modelcontextprotocol.io). It serves the 49 tools below. Until the JavaScript editor was removed ([42](42-javascript-removal.md)) a Node server,
`mcp/server.mjs`, served the same tool list; it is gone, and so is the need for Node or for a built `layoutcraft.wasm`.

## Start

```
layoutcraft-mcp --root <folder>
layoutcraft-app --mcp --root <folder>     (the same server, inside the desktop program: no window opens)
```

Build it with `cargo build --release -p layoutcraft-mcp` in `rust/` (the program is `rust/target/release/layoutcraft-mcp`, `.exe` on Windows); no package ships it any more: `layoutcraft-app --mcp --root <folder>` is the same server (see "One program" below).
Files are read and written only below `<folder>` (default: the current directory); a path outside it is refused. The drawing lives in memory until `save`.
An assistant connected this way can change files below that folder, so choose it with care.

Client configuration (Claude Code `.mcp.json`, Claude Desktop `claude_desktop_config.json`):

```json
{ "mcpServers": { "layoutcraft": { "command": "C:/path/to/LayoutCraft/layoutcraft-mcp.exe", "args": ["--root", "C:/path/to/my/drawings"] } } }
```

The program is started by the client, not by the app. On Linux and macOS use the same configuration with the path of your
`layoutcraft-mcp` (no `.exe`). The desktop app's Help > AI assistant (MCP) window writes the configuration for you.

For Claude Code: `claude mcp add layoutcraft -- C:/path/to/LayoutCraft/layoutcraft-mcp.exe --root C:/path/to/my/drawings`.

## Units

Inches. The origin is the lower left corner of the page and y grows upward (the tools convert from the engine's pixels). Page indexes start at 0.

## Tools

|
| `review_begin`, `review_changes`, `review_accept`, `review_reject` | review a batch of edits: mark Before, list what was added, removed or changed (and the Before picture of a page), then keep the batch as one undo step or put the drawing back ([52](52-desktop-todo.md)) |
| `reply_comment` | answer a comment: a comment on the same page and shape that names its parent (`parent` in `list_comments`); deleting a comment deletes its replies ([52](52-desktop-todo.md)) |
| `import_mermaid` | draw a Mermaid flowchart (text or a file below the root) on a new page as one undo step; returns {page, nodes, connectors, losses} ([48](48-features.md)) |
| `import_table` | draw a diagram from CSV text or a file below the root (a box per row, a connector from each row's parent; `preview` true only reports) as one undo step ([48](48-features.md)) |
| `validate_package` | check a Visio package below the root without opening it: ZIP, content types, relationships, XML; returns `{opens, errors, warnings, diagnostics}` in a fixed order ([53](53-package-check.md)) | Tool | What it does |
|---|---|
| `new_drawing` | empty drawing, `width`, `height` (inches), `metric`, `name` |
| `open` / `save` | `.vsdx`, `.drawio`, `.excalidraw`, `.dxf` (open; a `.dxf` becomes a new drawing and the answer says what was not imported) and `.vsdx` (save), below the root |
| `export` | `svg`, `png`, `dxf`, `excalidraw` or `mermaid` (one page), `drawio` (all pages), `pptx` (all pages as slides, needs a path), `share` (read-only HTML); with `path` it writes the file, without it returns the text (`png` and `pptx` need a path; `scale` 0.1 to 8) |
| `list_pages`, `list_shapes` | pages with sizes and shape counts; shapes with id, type, x, y, w, h, rotation, text, fill, line |
| `draw_shape` | `kind` rectangle / rounded / ellipse / diamond / triangle / textbox / line, corners `x0 y0 x1 y1`, optional `text` and `style` |
| `draw_path` | `kind` polyline / polygon / curve / arc through `points` (`bow` for an arc), optional `text` and `style` |
| `edit_points` | `action` list / move / insert / delete / bend on the points of a freeform shape |
| `add_connector` | draw a connector from `from` to `to`; each end is glued to a shape (`id`, `side` 0 whole shape / 1 top / 2 right / 3 bottom / 4 left) or loose at a page position (`x`, `y` in inches) |
| `set_text`, `style_shapes`, `delete_shapes` | text, style (fill, line, weight, pattern, fontPt, fontFamily, textColor, bold, italic, underline, fillTrans, lineTrans, shadow, beginArrow, endArrow, lock: the position, size, turn and delete locks, which these tools do not check), delete |
| `move_shapes`, `rotate_shapes`, `flip_shapes` | move by (dx, dy) inches, rotate by degrees counter-clockwise, mirror |
| `align_shapes`, `distribute_shapes` | left / center / right / top / middle / bottom to the first shape; even spacing of three or more |
| `group_shapes`, `ungroup_shape`, `reorder_shapes` | group (returns the group id), ungroup, front / back / forward / backward |
| `list_connectors` | the connectors of a page and what they are glued to |
| `apply_quick_style` | give shapes one quick style of the Shape Styles gallery (`Plain`, `Soft fill`, `Blue accent`, `Green accent`, `Orange accent`, `Shadow`, `Dark`): fill, line, text colour and shadow together, one undo step |
| `set_connector_ends` | the line ends connectors made from now on get, for the session: `beginArrow` / `endArrow` 0-45, `beginSize` / `endSize` 0-6; not an edit; answers the ends in use |
| `reverse_connector` | begin and end of a connector trade places, glue included; the line ends stay at their end of the line |
| `page_picture` | a picture of a page as an MCP image (base64 PNG) with its size in pixels, so an assistant can look at the result of an edit; `scale` 0.1-4 pixels per 96th of an inch (default 1); more than 3000 pixels on a side or 3 MB is refused with the reason. No crop box or selection yet |
| `shape_parts` | the painted parts of one stencil or master shape (a server symbol: body, front, lights), each with the id of the page-level shape that holds its paint, its fill and line colour, and whether it can be recoloured. Pass that id to `style_shapes` to recolour the part alone; the other parts and the other instances stay as they are. Parts without such a shape, and tint parts, are listed but not editable. The desktop app shows the same list in the inspector (Parts) |
| `set_connector_route` / `move_connector_segment` | keep (`keep`) or give back (`auto`) the routes of connectors (no `ids` = the page); move one segment of a route sideways by `offset` inches (docs/66) |
| `document_properties` | read the document properties and change the ones given (title, subject, creator, keywords, description, category, manager, company); one undo step |
| `insert_container`, `fit_container`, `container_settings`, `disband_container` | a container round shapes (returns its id); fit it round its members; read and change its margin (inches, 0-5), grow-as-needed and membership lock (one undo step for the changes of one call; answers the settings and the members); take it away and keep the members |
| `list_comments`, `add_comment`, `edit_comment`, `delete_comment` | the drawing's comments; add one to a page or a shape (author defaults to "AI assistant", the date is now in UTC; returns its id); change its text; delete it |
| `list_guides`, `add_guide`, `move_guide`, `delete_guide` | the ruler guides of a page; add a vertical guide at x or a horizontal one at y (inches; returns its id); move one; delete one |
| `change_shape` | replace a shape by an instance of a master of an open stencil (`stencil`) or of the drawing (`master` ID); glued connectors are routed again; returns the new id |
| `tidy_spacing` | straighten and evenly space two or more shapes in the rows and columns they roughly form (our own rule, not compared with another product); returns how many moved |
| `move_text_block` | move a shape's text block by (dx, dy) inches inside the shape; it keeps its size |
| `set_shape_name` | name a shape (Shape.Name); unique on the page (`.<shape id>` is added to a taken name); empty = automatic name; list_shapes shows `name` |
| `set_alt_text` | alt text of a shape (Shape > Alt Text); an empty text removes it; list_shapes shows `altText` |
| `set_hyperlinks`, `set_shape_data` | replace a shape's links (address, subAddress, description); write a Shape Data row |
| `add_page`, `rename_page`, `duplicate_page`, `delete_page`, `set_page_size` | pages (the last page stays) |
| `add_layer`, `list_layers`, `set_layer`, `assign_layer`, `delete_layer` | layers by name: rename, show / hide, print, lock, colour; put shapes on a layer or take them off |
| `check_diagram` | problems on a page: loose connector ends, duplicate connectors, shapes nothing connects to, overlaps, shapes outside the page, and with `altText: true` shapes with neither text nor alt text; changes nothing ; `allPages: true` checks every page (each problem then has a page index); `csv: path` also writes the list as a CSV file (Page, Problem, Shape, Message, Fix) |
| `inventory` | the Report of the application: a row per shape (page, shape id, text, one column per Shape Data name; `columns` picks and orders them, `allPages`, optional `csv` file) |
| `find_shapes` | find shapes by a part of the text, alt text, name or Shape Data value (`query`), or by a Shape Data row (`dataName`, optional exact `dataValue`); one page or `allPages`; the rows of `list_shapes` plus the page index |
| `add_border`, `remove_border` | Design > Borders & Titles: a border (Frame, Double frame, Frame with title block, Title bar) as a background page beneath a page, and off again. The model shows the background as part of the page, so `list_shapes` then lists the border shapes too |
| `get_page` | one page in one answer: index, name, size, shape and connector counts, layers, the assigned background page |
| `compare_files` | compare two drawing files below the root (.vsdx, .drawio, .excalidraw, .dxf) without touching the open drawing: added / removed / changed, optional CSV file; ids of .drawio / .excalidraw / .dxf files shift when shapes are added or removed |
| `insert_picture` | a PNG / JPEG / GIF / BMP file below the root as a picture shape in the box (x0, y0)-(x1, y1) inches |
| `open_stencil`, `drop_master` | open a stencil (a .vssx / .vsdx below the root, or the built-in Basic shapes without a path) and drop one of its masters with its centre at (x, y) inches |
| `shape_operation` | union, combine, fragment, intersect, subtract, join, trim (the first shape is the one the others work on) |
| `list_themes`, `apply_theme` | the gallery (whatever the build has) and applying a theme to the drawing or one page |
| `undo`, `redo` | one change set |

Resources: `layoutcraft://page/<n>/svg` (the page picture) and `layoutcraft://model` (the drawing model as JSON).
Errors (bad input, a path outside the root, an unknown shape) come back as a tool result with `isError: true`, never as a crash.

## Test

`cargo test -p layoutcraft-mcp` (in `rust/`): the tool list is the checked-in `tests/oracle/tools-list.json` (edit it together with the tool it describes), every listed tool is implemented, drawing and listing work,
and a path outside the root is refused. The maintainers' harness (private repository) also starts the built program as a child process and talks to it over stdio (107 checks: handshake, tool list, a drawing with a
connector, styles, the exports, a save / open round trip for .vsdx and .drawio, themes, pages, undo / redo, resources, every refusal).

## Not yet

Connector routing options, PDF export, a long-lived multi-document mode.

## Connecting a client from the application

* **Help > AI assistant (MCP)** in the desktop app (the native egui application, docs/17 and docs/34) opens a window with the configuration for a client: it fills in the path of the `layoutcraft-mcp` that sits next to the application (or you type the path), and you type the drawings folder, then copy the JSON block (Claude Desktop: Settings > Developer > Edit Config, then restart it) or the `claude mcp add` command (Claude Code). The server is started by the client, never by the application.
* The browser shell has the same dialog (`web/mcpinfo.js`); there you type the path of the program, and the entries are remembered in the browser. A web page cannot start the server.

## Callouts (2026-12-16)

`list_callouts`, `add_callout` (target, text, optional width and height in inches), `attach_callout` (callout, target) and `detach_callout` (callout) work on the callout relationship of `docs/45-containers.md`. Attaching and detaching are one undo step each.

`create_list` (ids, direction right, left, down or up): put shapes into a new list; the first stays, the rest follow with a 1.5 mm gap, the list is the box round them; one undo step.

`create_table` (left, top, rows, columns, optional cellWidth, cellHeight, header, cells): draw a table as a group of rectangles; one undo step.

`layout_page` (ids optional, direction down or right, spacing tight, normal or loose, preview): automatic layout in layers along the connectors; preview returns the moves, otherwise one undo step.

`link_data` (csv or path, keyColumn, matchField, overwrite, ids): put the columns of a table into the Shape Data of the shapes whose text is the key; hand-typed values are kept unless overwrite; one undo step.

`import_dot` (text or path, name): draw a Graphviz DOT graph on a new page, one undo step; what is not drawn is in `losses`.

`import_graphml` (text or path, name): draw a GraphML graph on a new page, one undo step; the text of the `label` or `name` data key labels a node or edge, a `shape` key picks the shape; what is not drawn (layout, colours, other data, ports, undirected arrows, nested graph frames, other vocabularies) is in `losses`.

`set_line_jumps` (code, style, factorX, factorY, all optional): read or set the line jump settings of a page; connectors get their hops again, one undo step.

`shape_tip` (shape, optional text, page): read or set the hover tip (screen tip) of a shape, kept in Visio's Comment cell; an empty text removes it; setting is one undo step; returns `{shape, tip}`.

## One program (2026-12-17, issue 332)

The desktop program is also the MCP server: `layoutcraft-app --mcp [--root <folder>]` runs `layoutcraft_mcp::serve_stdio` before any window or graphics
set-up and ends when stdin closes. The Windows release program is built as a window program (`windows_subsystem = "windows"`, not in debug builds or
tests), so starting it from the desktop no longer opens a console window; a client that starts it with `--mcp` still gets its pipes, because the standard
handles are inherited. Help > AI assistant writes the configuration for the running program with `--mcp`. `layoutcraft-mcp` stays a crate and a small
program of its own (it has no window toolkit, so a server or a CI job can build it alone). Test: `layoutcraft-app/tests/mcp_mode.rs`. The packages (Windows portable zip and MSI, Linux tar.gz, deb, rpm and AppImage, macOS app and disk image) hold the one program, and the release smoke check
(`tools/packaging/smoke-mcp.sh`) starts it with `--mcp`. The Windows packaging was checked on a real build; the Linux, macOS and MSI scripts and the release workflow were edited but not run
here (no such machine), so expect the first release run to show a slip.
