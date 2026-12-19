# 52 Desktop parity: what is left

Written 2026-11-29, when the desktop parity work moved to another machine and the work here turned to drawings and stencils
that open badly. [43](43-ui-parity.md) is the full comparison, with sources and priorities; this note is the working list.
Check the code first: parts of 43 are older than the app.

Re-checked against the code on 2026-12-12. Three entries were smaller than the list said: the engine already takes a
shape's `lock` through its style edit, already edits freeform points and fits a curve, and already makes and shows
background pages. The list below now says what is actually left for each. The unchecked boxes are the checklist of the
rolling desktop-parity pull request; the first unchecked item is the next one to build.

## Asked for by the maintainer

- [x] **Connector line ends before drawing** (P1, 2026-11-29, for drawings with many connectors of one non-default kind,
  such as network diagrams). Built 2026-12-12: the engine keeps the line ends new connectors get
  (`Engine::connector_ends` / `set_connector_ends`) and writes them in the same undo step as the connector, so the
  Connector tool, connect arrows and a shape dropped on an arrow all take them. With the Connector tool in hand or
  nothing selected, the Line ends menu sets that default, shows it, and offers **Back to the default ends**. Still to do:
  check in Visio that a connector drawn this way shows those ends. Copy Format copies line ends since 2026-12-13.
- [x] **Reset scale and rotation** (#300, 2026-12-14). The right-click command on an instance of a master puts its scale
  and rotation back to what a fresh drop of the master has (the master's own size and Angle), about the shape's pin, in
  one undo step. The shape's position is not reset; the issue's mention of position was a typo.

## Containers, callouts and lists ([45](45-containers.md))

- [x] Fit to contents in LayoutCraft. Built 2026-12-12: a container's right-click menu fits its frame to its members
  with the container's own margin and the heading member's room, as measured in `docs/45-containers.md`; the members
  stay where they are and the fit is one undo step.
- [x] A container grows to hold what is dropped on it. Built 2026-12-12: a move that takes a shape wholly into a
  container set to resize as needed grows the container to hold all its members with the container's margin and heading
  room, and never shrinks it; the growth is part of the move's undo step. This follows the Visio measurement in
  `docs/45-containers.md` ("Add an outside shape as a member, expand as needed").
- [x] A container tools tab or menu: margins, resize setting, styles. Built 2026-12-12 as a **Container settings...**
  window from the container's right-click menu: the margin it leaves (used by Fit to contents and by growth), whether it
  grows as needed, and a Styles... button that applies one of the drawing's styles to it. There is still no tab and only
  LayoutCraft's one plain container look (below).

## Waiting on a decision

- Layout: connector style and re-layout page. Both notes call it a large engine feature; agree what it should do before
  building it.

## Waiting on a Visio measurement

- Align, distribute and rotate containers: how Visio moves a container's members under Align, Distribute and Rotate has
  not been measured. Measure it before building; do not guess.
- Callouts and lists were measured through automation on 2026-12-16 (`docs/45-containers.md`, "Callouts and lists"); not built yet. Swimlanes and the
  application's own drag of callouts and list items are still unmeasured.

## Missing in the desktop app

- [x] P1 Shape Styles: quick style gallery. Built 2026-12-12: the Shape Styles menu leads with tiles that show each
  style's fill, line, text and shadow; a click gives the selection that look in one undo step. The seven styles are
  LayoutCraft's own (`layoutcraft-engine`'s `QUICK_STYLES`, `Engine::apply_quick_style`). The Styles window still applies
  the drawing's named styles; a gallery of Visio's own quick styles was not measured and is not claimed.
- [x] P2 Lock a shape from the ribbon. Built 2026-12-12: Home > Arrange > Lock is a switch that locks or unlocks the
  selection's position, size, rotation and delete through the file's Protection cells, one undo step; text and format
  stay editable. The switch shows the selection's state.
- [x] P2 Backgrounds: an entry on the Design tab and a paper colour. Built 2026-12-12: Design > Backgrounds has a
  **Background page** window (which background page lies beneath, and making the shown page a background page; the page
  tab and Page Setup keep their entries) and a **Paper colour** window that changes only the view, as the web shell's
  paper colour did. The drawing, its export and its print keep their own paper.
- [x] P2 Tools: text block. Built 2026-12-12: Home > Tools > Text Block, then drag inside a shape; the text block
  moves and keeps its size, in the shape's own axes (turned or mirrored shapes follow the pointer), in one undo step.
  The engine writes the `TextXForm` cells (`page_op` 41, `layoutcraft-vsdx`'s `text_block_patches`). Ctrl+Shift+4
  picks the tool (2026-12-13).
- [x] P2 Tools: edit points and fit curve. Built 2026-12-12: Home > Tools > Shapes > Edit Points (Home > Tools > Points since 2026-12-13) shows a freeform's points
  (the engine's op 27 moves one, op 29 deletes the chosen one, each one undo step); Fit Curve (op 35) smooths an open
  polyline. Since 2026-12-13 a click on a line adds a point (op 28) and a drag on a line, or on an arc's middle handle, bends
  it (op 34); Delete on a chosen arc straightens it. A shape of several geometry sections (a combined shape) has edit points too: one handle list over
  all its outlines, each edit stays in its outline (`freeform_points_json` lists them in `paths`; no segment joins two outlines).
- [x] P2 View: page breaks. Built 2026-12-12: View > Show > Page Breaks draws dashed lines where the printer cuts the
  page into sheets. The engine's `page_breaks_json` carries the rule measured for the web shell (Visio, step 225):
  printable area over the print scale, from the page's bottom-left corner, and no cuts when the drawing fits one sheet.
- [x] P2 View: print preview. Built 2026-12-12: File > Print Preview (and Preview... in the Print dialog) shows one
  page at a time as it prints, with Previous/Next page. The picture comes from the engine's print scene
  (`Engine::print_page_rgba`), which is the same view the PDF export draws.
- [x] P2 Options: customise the ribbon and the quick toolbar. Built 2026-12-12: File > Options lists the quick access
  toolbar's commands (add, remove, move up or down, up to ten) and a checkbox per ribbon command; the choices are kept
  in `qat.txt` and `ribbon-hidden.txt` in the settings folder. Consolidated 2026-12-19 (T3-06): UI color mode (renamed
  from Palette), language, files and folders, SVG choice, This drawing glue settings, AutoRecover and stencil pairs are
  in the same window, in sections (`docs/48-features.md`, "Options").
- [x] P2 Ribbon: the Draw tab. Built 2026-12-13: the drawing tools (rectangle to pencil, freeform and arc) moved from
  Home > Tools > Shapes to Draw > Drawing Tools, in `web/ribbon.js` so both hosts show them there; on the desktop Edit
  Points and Fit Curve stay on Home > Tools in a Points drop-down. Each tool's button carries its name and whether it is
  in use for assistive technology. Ink and touch drawing (pens, eraser, lasso) is not built.

The ribbon tests in `rust/layoutcraft-app/src/ribbon.rs` list which commands are not built and which desktop-only
commands exist; a new button changes those lists, so say so in the pull request.

## Partly there (P0 and P1)

- Dynamic grid and AutoConnect: simpler than described in 43.
- Task panes menu, comments pane (replies since T3-12 step 1; not docked), Shape Data window (one shape at a time, not docked), New (a blank page, or File > New from template: [New from template](#new-from-template)), help
  pane, snap and glue settings (glue only to connection points and whole shapes; guides, handles, vertices and outlines
  are kept in the file but not glued to).
- Copy Format gives the format once; it copies only cells the source shape holds itself (not what its style or theme
  gives it), and not the shadow's colour and offset or the bevel's size.
- Shape effects are one preset each, without settings.
- Container style: one plain look.
- The text window formats selected characters but shows plain text: the format of the text appears on the canvas only.

## Open decisions for the maintainer

- Arrow keys: move to the next grid position, and Shift + arrow one screen pixel (changes today's steps)?
- The Home tab says **Select** twice (pointer tool and menu) and **Styles** twice (drop-down and button): rename?
- Tidy Spacing uses our own rule; compare with another product's result or keep it?
- Lock shape and reverse ends: more engine behaviour behind them?

## Missing in both hosts, not on this list

Rows of [43](43-ui-parity.md) section 3 that neither the desktop app nor the browser has, as of 2026-12-12. They are not
built and nobody is working on them; they are listed here so that a feature gap is not mistaken for parity. Move a row up
into the lists above when it is picked.

- Data: link data to shapes, refresh, data graphics and their legend (P3). Imported data graphics are also not rebound
  ([07](07-known-gaps.md) section 2). On 2026-11-13 the maintainer decided to skip linked data for the browser shell; that
  decision was not made again for the desktop app.
- Layout: re-layout page and connector style (P2): under "Waiting on a decision" above. On 2026-11-13 the maintainer
  decided to skip Auto Align & Space and Re-layout for the browser shell; whether that holds for the desktop app is the
  open decision. Auto Align of connector lines (P3).
- Callouts (P2): under "Waiting on a Visio measurement" above.
- Process: sub-processes, import and export of a workflow (P3).
- Review: tracked markup, language (P3). Spelling is only the browser text editor's own check.
- Insert: icons (would need our own set), fields and symbols in text, picture crop (P3).
- Developer: Behavior settings (P3; Protection is partly there through Home > Arrange > Lock), the document stencil and
  drawing explorer (P3). Macros and Visual Basic are not planned.
- Window: tile and cascade windows, moving a tab into a second window, the ink tab, contextual tabs (P3); several documents in tabs are built (T4-06).

## The same feature in each host

`AGENTS.md` rule 8 puts behaviour in the engine so that the desktop app, the browser and the MCP server give the same
result. Being in the engine does not make a feature usable from a host: the host has to call it. Checked on 2026-12-12 by
searching `layoutcraft-app`, `layoutcraft-wasm` and `layoutcraft-mcp` (and `web/` for the browser) for the engine call
behind each feature. Rows where all three hosts have the feature are left out.

| Feature | Engine call | Desktop | Browser | MCP |
|---|---|---|---|---|
| Line ends for new connectors | `set_connector_ends` | yes | no | `set_connector_ends` (2026-12-13) |
| Quick style gallery | `apply_quick_style`, `quick_styles_json` | yes | no | `apply_quick_style` (2026-12-13) |
| Containers: insert, fit, grow, settings, membership lock, disband | `insert_container`, `fit_container`, `container_settings`, `set_container_lock`, `disband_container` | yes | no | `insert_container`, `fit_container`, `container_settings` (margin, grow, lock), `disband_container` (2026-12-13; growing one step at a time is not a tool) |
| Lock a shape | style edit (op 10) `lock` | yes | yes | the `lock` key of `style_shapes`'s style object, named in its description since 2026-12-13 (it writes the lock cells; the MCP tools themselves do not check them) |
| Move a text block | `page_op` 41 | yes | not wired (the binding passes any page op) | `move_text_block` (2026-12-13) |
| Edit points, fit curve | `page_op` 27, 28, 29, 34, 35 | yes | yes | no |
| Draw arcs, freeforms, pencil lines | `draw_curve`, `draw_arc`, `draw_polyline`, `draw_stroke` | yes (Ctrl+7, Ctrl+5, Ctrl+4) | yes | no |
| Reverse connector ends | `reverse_ends` | yes | yes | `reverse_connector` (2026-12-13) |
| Change Shape | `replace_shape` | yes | yes | `change_shape` (2026-12-13) |
| Comments | `comments_json`, page ops | yes | yes | `list_comments`, `add_comment`, `edit_comment`, `delete_comment` (2026-12-13) |
| Ruler guides | `guides_json`, `page_op` 16 to 18 | yes | yes | `list_guides`, `add_guide`, `move_guide`, `delete_guide` (2026-12-13) |
| Page breaks | `page_breaks_json` | yes | own copy of the rule in `web/shell.js` (`pageBreaks`) | no |
| Print and print preview | `print_page_rgba`, PDF export | yes | through the browser's print | PDF export only |
| Tidy Spacing | `tidy` | yes | no | `tidy_spacing` (2026-12-13; our own rule, see above) |
| Assign a background page | `page_op` | yes | partly | no (`add_border` makes one; `get_page` reports it) |
| PNG export, copy as image | render to PNG | copy as image (whole page) | yes | no |
| DXF and old binary formats opened | `dxf_import`, legacy import | yes | no | yes |

Two notes for the people who change the hosts:

- The browser's page breaks are a second copy of an engine rule; with the browser shell being retired
  ([43](43-ui-parity.md) batch 10) it is left as it is, but a change to the rule must change both or move the shell to
  `page_breaks_json`.
- The MCP server has no tool for most of the desktop work of December 2026. Adding one is a change to the tool list
  (`layoutcraft-mcp/tests/oracle/tools-list.json`) and to the maintainers' MCP check ([35](35-mcp-native.md)).

## Not tried by hand

The automated tests cover these, but nobody has used them in the running app: theme and variant pictures, the File page,
the Shapes panel layout, command search, text raised / lowered / small capitals, glow / soft edges / reflection, vertical
text alignment, lasso and Select menu, picture drop and Insert > Picture, Copy Format, Tidy Spacing, the container
commands.

## Working notes

- `rust/layoutcraft-app/src/main.rs` contains NUL bytes: edit it with a byte-safe tool.
- Pictures of the window: the app has no screenshot mode; use a temporary local hook and never commit it.
- Scripted Visio checks: Windows PowerShell 5.1 can loop for ever in its own COM binding when it opens a file; call
  `Documents.OpenEx` through `[System.__ComObject].InvokeMember(...)` instead, under a time limit, in a hidden instance of
  its own.

## New from template

Added 2026-12-16 (todo T2-02). File > New from template... opens a window with a folder field (remembered between runs), a search box over the template names, the list of `.vstx` files found below that folder (three levels deep, at most 500) and below the usual Office template folders (`Documents\Custom Office Templates`, `%APPDATA%\Microsoft\Templates`), a button to choose one template file, and a Blank drawing button. Choosing one starts a new drawing with the template's pages, styles and shapes.

- The template file is only read. The new drawing has no file name, so Save asks for one, and it is saved as a drawing (`.vsdx`): the engine retypes the main part from template to drawing (`layoutcraft_vsdx::template::template_as_drawing`, `Engine::new_from_template`).
- A macro-enabled template (`.vstm`) is refused in plain words (its macros would not be run or kept); a stencil is refused as not a template; a plain drawing is accepted as a model. Old-format templates (`.vst`) are converted as when opening them.
- Unsaved changes: the usual question is asked first.
- Tests: `layoutcraft-vsdx/tests/template.rs` and `layoutcraft-engine/tests/new_from_template.rs` (templates made by our own writer), the list and search in `layoutcraft-app/src/templates.rs`, and the window end to end in `layoutcraft-app` (`a_template_from_the_list_starts_a_new_drawing_and_the_template_file_is_not_changed`).
- Not done: a gallery with previews (the list is names only), a folder picker button (the folder is typed; on Windows the app has no folder dialog yet), Visio's own template folders by install path, and shipping our own templates (T3-04).

## Hover tips on shapes

Added 2026-12-16 (todo T2-08). A shape can carry a tip that shows when the pointer rests on it.

- **Where Visio keeps it:** in the shape's own `Comment` cell. Measured on a hidden Visio instance of our own (2026-12-16): setting `Shape.CellsU("Comment").FormulaU` to a quoted text on a new rectangle and saving wrote `<Cell N='Comment' V='My screen tip'/>` among the shape's cells; there is no `Shape.Comment` property. That a Visio window shows this text on hover was not watched (a hidden instance has no pointer); it rests on Visio's documented use of that cell as the ScreenTip. A Shape Data field is not used. A shape named `DefaultLabel...` also uses the cell as its label (`import.rs`).
- **Editing:** the Shape Fields window has a "Screen tip" field above the rows; leaving it writes the tip (one undo step). An empty field removes the cell. Engine: `Engine::page_op(46, page, 0, "id|tip")` writes, `Engine::shape_tip(page, id)` reads (`layoutcraft_vsdx::screentip`). The tip is read from the file's page, not from the model, so the model and its golden files are unchanged.
- **Showing:** the canvas shows the tip as the pointer's tooltip over the picked shape (not while dragging). The lookup is cached per shape and drawing state, so the page is not parsed on every frame.
- **Limits:** at most 1,024 characters; the tip of a group's member is not the group's (only the shape's own cells are read); the MCP tool `shape_tip` (2026-12-19) reads or sets a shape's tip (by shape id, including a connector's) and says `{shape, tip}`; no hover tip in the web shell, no tips on connectors in the desktop canvas.
- **Tests:** `layoutcraft-vsdx/src/screentip.rs` (cell placement, group members, a `Comment` cell in a section is no tip), `layoutcraft-engine/tests/shape_tip.rs` (save, reopen, remove, refuse an unknown shape), and the window and the hover lookup in `layoutcraft-app`.

## Pages: move shapes to another page, page size

Todo T2-10, 2026-12-16. What was done and what was not:

| Part | State |
|---|---|
| (a) Move or copy the selected shapes to another page | **Engine, menu and drag.** `Engine::move_shapes_to_page(from, ids, to, keep)`: the shapes keep their place, a connector with both ends on them goes along, the clipboard is left as it was, ONE undo step, a refused request leaves no trace. In the app: right-click a page tab > Move the selection here / Copy the selection here, or drag the selected shapes onto another page's tab (Ctrl held at the drop copies; `page_tab_rects`). Ctrl+drag on a selected shape starts a drag rather than toggling it out at the press; a Ctrl press without movement still toggles it as before. Test: `shapes_dragged_onto_another_page_tab_move_there_and_ctrl_copies_them` (2026-12-19). |
| (b) Resize the page | **Engine and app.** `page_op(6, page, 0, "w,h")` is one undo step. Ctrl+drag the page's right edge, bottom edge or the corner between them resizes the page (a preview outline follows the drag, clamped to 0.5..200 in; release applies ONE undo step). The page origin is its lower left corner, so those two edges are the ones that move with the pointer (`PageResize`, `page_edge_at`). Test: `ctrl_drag_of_a_page_edge_resizes_the_page_in_one_undo_step` (2026-12-19). |
| (c) Page link with a back button | **Built 2026-12-19.** A page link is the Visio-compatible hyperlink with an empty Address and a Sub-address naming another page (other hyperlinks stay; an earlier page link is replaced). Made in the Hyperlinks window (type the page name in Sub-address), or with the shape's right-click menu **Link to page...** picker (`Engine::page_op` 19, one undo step). Followed by **Ctrl+click** on the shape (when it has a page link; otherwise Ctrl+click still toggles the selection) or the right-click menu **Go to the linked page**; an unknown page name says "No page is named X." and stays on the page. The page tab strip shows a **Back** button while there is history; **Alt+Left** does the same. External addresses and bookmarks are not followed; the history is page indexes, cleared when another drawing is opened or made. Test: `a_page_link_jumps_to_its_page_and_back_returns`. |

Tests: `layoutcraft-engine/tests/page_moves.rs` (move, copy, connector carried, undo and redo, refusals, page size and its undo) and `the_selection_can_be_moved_or_copied_to_another_page_in_one_undo_step` in `layoutcraft-app`.

## Comment replies (todo T3-12 step 1)

2026-12-16. A comment can be answered. **Where Visio keeps replies: nowhere we could find.** Visio's `comments.xml` (read from a Visio-made file, `docs/48` and `layoutcraft-vsdx/src/comments.rs`) has no field for a parent. So a reply is a comment of its own, on the same page and shape as the comment it answers, with one extra attribute `ParentCommentID`. **Measured on a hidden Visio instance of our own (2026-12-16):** a file with that attribute on one comment opens in Visio, all five comments are listed with their texts, and Visio drops the attribute when it saves the file. So Visio shows our replies as separate comments, and a drawing saved by Visio keeps the replies but not which comment they answer. Nothing else about the file changes.

- **Engine:** `page_op(47, ...)` with `parent id|author|initials|YYYY-MM-DDTHH:MM:SS|text` (the text may hold `|`); `comments_json` lists `parent` for a reply and nothing for a comment that starts a thread (so existing output is unchanged). Deleting a comment deletes its replies and theirs, in one undo step. Replying to a missing comment, with no text or with a malformed argument is refused and changes nothing.
- **MCP:** `reply_comment` (`id`, `text`, optional `author`, `initials`); 81 tools.
- **Desktop:** the Comments window shows each thread together, replies indented, with a Reply button (an inline field with Send reply and Cancel reply); Delete comment says it removes the replies too.
- **Tests:** `layoutcraft-engine/tests/comment_replies.rs` (same shape, thread of three, reopen, cascade delete and one undo, refusals), the MCP tool test, the app tests (thread order, answering and deleting). The Visio probe was run by hand, not in a test (it needs Visio).
- **Not built:** the **docked** comments pane (the Comments window is still a floating window); resolving a thread; editing the author name (the app writes "Me").

## Read-only share file (todo T3-12 step 2)

2026-12-16. File > Export > "Share file" and the MCP tool `export` with `format: "share"` (`layoutcraft-engine/src/sharefile.rs`, `Engine::export_share_file`) write ONE self-contained HTML file for people who have neither LayoutCraft nor Visio. It is a separate export from "Web page" (that one keeps the shapes' hyperlinks and is compared with the web shell's output; it is not changed).

- **In the file:** a tab per page; the drawing as inline SVG; pan (drag), zoom (mouse wheel, + and - buttons, keys `+` `-` `0` and the arrows) and Fit; a click on a shape shows its text and its shape data (rows marked hidden are left out); the comments of the page, with replies indented (T3-12 step 1), and the comments of the clicked shape. The file cannot change the drawing.
- **Reads nothing from anywhere:** no outside script, style, font or picture; a content security policy (`default-src 'none'`) tells the browser to allow no connection; there is no form. Text from the drawing reaches the page only through JSON that cannot end its script and through `textContent`. Tests check the forbidden words, the escaping, and that the script parses (`node --check`, skipped on a machine without node).
- **Privacy:** the file holds the whole drawing's text, shape data and comments, whoever receives it can read them all. Nothing is uploaded by LayoutCraft.
- **Tests:** `layoutcraft-engine/tests/share_file.rs`, unit tests of the escaping in `sharefile.rs`, the MCP export test (below the root), the Export window lists it.
- **Not tried:** **in a browser** (no browser was driven here: the pan, zoom, click and keyboard behaviour is untested beyond the script parsing; please open one file by hand in two browsers and on a phone), shape names (the model has none, so a clicked shape is titled "Shape <id>"), hyperlinks (not kept), very large drawings (the file embeds every page's SVG), a print style, and high-contrast and screen-reader checks (the tabs and buttons have roles and names; the drawing itself is one image with a text alternative).

## Review of a batch of changes (todo T3-09 and T3-12 step 3)

2026-12-16. One review serves a person and an AI assistant (`layoutcraft-engine/src/review.rs`). Start it (the drawing as it is becomes **Before**), make the edits, look at what changed, then **keep** or **reject** the whole batch.

- **Differences:** added, removed and changed shapes, connectors and pages since the start, with the same wording as File > Compare (`compare.rs`; one engine function feeds both). The **Before** picture of a page is available (`review_before_svg`, and through the MCP tool with a path).
- **Keep:** everything done since the start becomes ONE undo step (`collapse_history`). **Reject:** the drawing goes back to Before; the batch is merged into one undo step and the return is one more, so a single Undo brings the rejected changes back. Rejecting when nothing changed adds no undo step.
- **One review at a time.** Opening or creating another drawing ends it, and so does undoing past its start (the next call says so). A review is kept in memory only: closing the app ends it, the edits stay.
- **Desktop:** File > "Review changes..." starts a review and opens the Review window (counts, the list of differences up to 200, Keep the changes, Reject the changes). Closing the window only hides it; File > Review changes shows it again.
- **MCP:** `review_begin`, `review_changes` (the differences; with `page` and `path` the Before picture as SVG below the root), `review_accept`, `review_reject`: 85 tools. An assistant calls `review_begin` first, edits, and the person looks at the window and decides; the assistant should not accept for the person.
- **Tests:** `layoutcraft-engine/tests/review.rs` (changes by kind, keep as one step, reject and its undo, nothing changed, the Before picture, ending a review), the MCP tool test (below the root, one at a time), the app test (reject, then keep as one undo step).
- **Not built:** the Before and After pictures **side by side in the window** (the window lists differences only; the MCP tool gives the Before picture), changes marked on the drawing itself, accepting part of a batch, a review that survives closing the app, and a review that starts by itself when an assistant connects (the person starts it, or the assistant calls `review_begin`).

## A file changed on disk (todo T3-12 step 5)

2026-12-16. For co-working through a shared folder or a cloud drive (Dropbox, OneDrive, Syncthing) the app now notices that the open file was changed by something else, and never writes over it without asking. Code: `layoutcraft-app/src/filewatch.rs` and `main.rs`. Nothing is merged: LayoutCraft has no way to merge two Visio files, so the person chooses.

- **How it notices:** every 2 seconds the app compares the open file's modification time and size with what it saw when it opened or last saved the file. A change that keeps both the same (the same size and the same clock tick) is not noticed. A file saved under a new name (Save as) is followed under the new name. The app's own saves are not mistaken for a change.
- **What it asks:** a window "The file changed on disk" with **Reload from disk** (when there are unsaved changes the button says **Reload and drop my changes**), **Save mine as a copy...** and **Keep mine (a Save writes over it)**. A file that is gone says so and offers the copy or keeping on working.
- **Save is guarded too:** a Save that finds the file changed since it was opened writes nothing, shows the same window and says so in the status line; after "Keep mine" the next Save writes.
- **Tests:** the stamp comparison (changed, quiet after it was seen, gone, never there) and an app test of the whole round: someone else writes the file, a Save writes nothing, Keep mine and Save writes, the own save is quiet, a second change and Reload opens their version.
- **Not built:** a merge of the two versions, watching without polling (it looks every 2 s, also while the window is in the background), a notice for a changed file that is not the open one (stencils, templates), and a hand test with a real cloud drive (a sync tool that rewrites the file in two steps may ask twice).

## Key tips (todo T3-06 step 1)

2026-12-17. Tapping Alt on its own shows a letter under each ribbon tab (File F, Home H, Insert N, Draw D, Design G, Data A, Process P, Review R,
View W, Help Y, the letters Visio uses; a tab Visio does not have takes the first free letter of its name; Q stays for the command search). A
letter picks the tab and puts the letters away; Esc or a click puts them away without choosing. An Alt used with another key (Alt+Q, Alt+letter)
is not a tap, and a tap while a text box has the keyboard does nothing. Code: `ribbon::key_tip_letters` and `App::key_tip_input`; tests in `ribbon.rs`
and the app frame test `a_tap_of_alt_shows_the_key_tips_and_a_letter_picks_its_tab`.

- **Not built:** the second level (the letters over the commands of the picked tab and over the quick access toolbar), a screen reader announcement of the
  letters, and the letters of the File page entries.
- **Spell check (F7) is not started and needs a decision:** it needs a word list per language. A list under a licence compatible with MIT OR Apache-2.0
  (AGENTS.md 20) has to be found and recorded in `THIRD-PARTY-NOTICES.txt`, or the app asks the operating system's spell checker (different on each
  platform). Which of the two is the maintainer's call.
- **Options consolidation (2026-12-19):** done per the maintainer's choices: UI color mode (renamed from Palette), Files and folders (My Shapes folder, template folder, built-in template paper, Clear recent list), Language choice, the remembered SVG choice (with Ask each time to forget it), and a This drawing section with the Snap and Attach glue settings; mirrored controls stay where they were. Still not in Options: view toggles and snap strength, wheel zoom, per-page Ruler & Grid, container settings and page setup.

## Languages: the message table (todo T3-05 step 1)

2026-12-17. The infrastructure for more than one language, with one window moved over as the pilot. Code: `layoutcraft-app/src/i18n.rs`, tables in
`layoutcraft-app/locales/<code>.json` (flat `key: text`, `{name}` for a value the program puts in).

- `i18n::tr(key)` gives the text in the language in use, else in English, else the key itself (a missing translation shows English, a missing key shows
  its name, never a blank or a crash). `trf(key, &[(name, value)])` also puts values in.
- The language comes from `language.txt` in the settings folder (one code, read at start; English when the file or the code is missing). There is no
  language choice in Options yet: it is offered once a second language has been read through.
- **The check** (a unit test, so `cargo test -p layoutcraft-app` in CI runs it): every language has every key of English and no more, each text keeps
  the same `{placeholders}` (in any order), and every `i18n::tr("key")` or `trf("key", ..)` in `main.rs` names a key English has. The checker itself is
  tested with broken tables.
- Pilot: the "The file changed on disk" window (`disk.*` keys).
- **Not done:** the other texts of the app (several thousand strings in `main.rs`, the ribbon names in `ribbon-web.json`, the help, the MCP
  descriptions and the web shell), plural forms and number or date formats (`craft-i18n` would bring ICU4X, `docs/51`), right-to-left layout, a
  language choice in Options, and any second language. The first languages named in the todo are German, French, Spanish, Simplified Chinese and
  Japanese; each needs a native-speaker review noted here before it is offered. Moving the rest is a long, mechanical job that should go a window at a
  time, with the check running.

## Built-in templates (todo T3-04 step 1)

2026-12-17. File > New from template has a "Built in" row above the folder list: **Flowchart**, **Org chart** and **Timeline**, and a check box "A4 paper
(otherwise US Letter)". Code: `layoutcraft-engine/src/builtin_templates.rs` (`BUILTIN_TEMPLATES`, `Engine::new_from_builtin(id, metric)`).

- **Provenance:** every template is built at run time from our own plain shapes (rectangles, rounded boxes, a diamond, ellipses, text boxes, a line) and
  glued connectors by the drawing functions of the engine. There is no stored template file, no stencil geometry and no artwork of anyone else, so no
  provenance entry is needed beyond this one (`AGENTS.md` 16, 21).
- The new drawing has no undo history and belongs to no file, like a drawing from a `.vstx` template.
- Tests: engine `builtin_templates.rs` (shapes, texts, connectors, saved and read again, A4 and Letter, shapes inside the page) and the app frame test
  `a_built_in_template_starts_a_drawing_of_our_own_shapes_on_the_paper_chosen`.
- 2026-12-19: **Network** (Router -> Switch -> Server, Workstation, Printer, with connectors) and **Floor plan** (Office, Meeting room, Storage
  around a Hall with a Table) added to the built-in list; the page-bounds test now covers every template on US Letter and A4.
- **Not built:** the other templates of the todo (cross-functional flowchart, basic electrical), more built-in stencils for the
  Shapes panel (and their connection points), a preview picture in the list, and a template menu in the MCP server.

## Automatic layout (todo T3-02 step 1: engine and MCP)

2026-12-17. Approved by the maintainer on 2026-12-16 for the desktop app and the MCP server. Code: `layoutcraft-engine/src/layout.rs`
(`Engine::layout_plan`, `Engine::layout_apply`, `SPACING_PRESETS`), MCP tool `layout_page` (tool 92).

- **The method** (layered, deterministic): an arrow that closes a loop is set aside by a depth first walk that starts at the shapes nothing points to
  (else at the shape highest on the page); each shape goes into the layer after its last predecessor; inside a layer the shapes are ordered by the
  average place of their neighbours (two sweeps; ties by present place, then by id); layers follow each other with a gap, each centred on the middle of the
  shapes' old box. The same drawing always gives the same layout.
- **Direction and spacing:** top to bottom or left to right; Tight 0.3 in, Normal 0.5 in or Loose 0.9 in between neighbours (layers one and a half
  times that).
- **Scope:** the whole page, or the shapes named. Locked shapes (position locked), shapes inside a group and connectors are not moved; an arrow to
  such a shape does not count. Connectors follow their shapes (the normal move). A preview returns the moves without changing anything; applying is ONE
  undo step and nothing happens (no undo step) when everything is in its place.
- **Not Visio's Re-layout Page:** it was not compared with Visio yet (the layout of Visio's own command depends on the page's layout settings; a
  measurement through the automation interface is the next step). The rules above are ours.
- **Not built:** the desktop command and its preview, tree layouts with a root choice (an org chart is laid out as layers today), radial or compact
  layouts, long arrows that skip layers (no dummy points), aligning the layers' shapes on their connectors, containers and lists as units.

### Automatic layout: the desktop command (T3-02 step 2)

2026-12-17. Right-click on the empty page > "Lay out the page..." opens a small window: direction (top to bottom, left to right), spacing (Tight,
Normal, Loose) and a live count of the shapes that would move ("Everything is in its place already" disables the button). With two or more shapes
selected the layout is limited to them. "Lay out" is ONE undo step. The window only calls `layout_plan` and `layout_apply` of the engine (AGENTS.md 8).
Test: `the_page_menu_lays_the_page_out_and_one_undo_puts_it_back`. Not built: a drawn preview of the new places on the page, a ribbon button (the
Arrange group is for the Visio parity layout of the ribbon), keyboard shortcut.

## Linking data (todo T3-03 step 2, engine and MCP)

2026-12-17. The todo's order starts with reading Visio's own data graphics; that needs Visio-made files (private, AGENTS.md 17) and a measurement
through Visio, so it is NOT started. This step is the second one: link a table to shapes by a key. Code: `layoutcraft-engine/src/data_link.rs`
(`Engine::link_data`), MCP tool `link_data` (tool 93, a table as CSV text or a file below the root).

- The first row of the table names the columns; one column is the key. A shape matches when its text, or its Shape Data field `matchField`, equals
  the key of a row (no case, no surrounding space). Every other column becomes a Shape Data row of that name (the file keeps Visio's Shape Data, so
  Visio shows it in its Shape Data window).
- **Refresh keeps hand-typed values:** a field that already holds another, non-empty value is left alone and counted (`keptHandTyped`) unless
  `overwrite` is on. The report also lists shapes that found no row and rows no shape asked for.
- ONE undo step; nothing is written (no undo step) when everything is current. Tests: `layoutcraft-engine/tests/data_link.rs`, MCP test.
- **Not built:** the data window of the desktop app, remembering which fields came from the table (so a refresh can tell "typed by hand" from
  "an older table value" - today a changed value always counts as hand-typed unless `overwrite`), live links to a file or workbook, data graphics
  (text callout, data bar, icon set, colour) and a legend, native Visio data graphics.

### Linking data: the desktop window (T3-03 step 2b)

2026-12-17. File > "Link data to shapes..." opens a window like "Diagram from a table": paste CSV or load a file, choose the key column, optionally
the Shape Data field that holds the key (empty: the shape's text), and "Overwrite values that differ". It shows the row count and columns, and
"Link the data" runs `Engine::link_data` as ONE undo step; the status line reports linked, written, kept-by-hand and unmatched counts. Test:
`the_link_window_puts_table_columns_into_the_shape_data_by_key_in_one_undo_step`. Not built: a Shape Data window to look at the result next to it
(the existing Shape Data editing shows it), a list of the unmatched shapes and rows in the window, remembered links, data graphics.

## Undo history (todo T4-02)

2026-12-17. File > "Undo history..." opens a window that lists the undo steps, newest first, as "N. name"; picking one undoes it and every step after it.
The names come from the command that made the step (`finish_edit`); a step made by another path (a drag, a nudge) shows as "Change". The list lives
in the app (the engine keeps only the saved states), so the names are lost when a drawing is opened again, which also empties the steps. Test:
`the_undo_history_names_the_steps_and_undoes_back_through_the_one_picked`. Not built: a drop-down arrow on the Undo button of the quick access bar,
the same list for Redo, names for steps made by dragging.

## Version history (todo T4-05)

2026-12-17. Before a Save writes over a file, the app keeps what the file held (`layoutcraft-app/src/versions.rs`) in the `versions/` folder of the
settings folder, one folder per file (named from a hash of its path), the newest 20 per file, none when the contents equal the newest kept, none for a
file over 64 MB. Nothing is kept beside the drawing and nothing leaves the machine. File > "Version history..." lists them (age and size, newest first);
choosing one opens it as a NEW, unsaved drawing, so a restore writes over nothing: Save as decides where it goes. It refuses while there are unsaved
changes. Tests: `versions.rs` unit tests and the frame test `a_save_keeps_the_earlier_file_and_the_version_window_opens_it_as_an_unsaved_drawing`.
Not built: a side-by-side compare with the current drawing (Review changes can compare two files already), naming or pinning a version, a limit in
the settings, versions for Save a copy and for drawings saved by other programs.

## The colour picker (2026-12-17)

`layoutcraft-app/src/colourpicker.rs`: a ring of hues with a triangle inside it (its corners the pure colour, white and black, turning with the hue, as
in Photoshop's older picker), a before and after swatch, sliders for red, green, blue, hue, saturation and brightness, and a code field (in the
swatch button's pop-up). The window colours (fill, line, text, paper, layer) and every swatch button use it instead of egui's picker; the New style form
has a swatch next to each colour code. Hue, saturation and brightness are kept between frames so a grey keeps its hue and a drag does not jump.
The ring and the triangle are pointer-only; the sliders and the code field are the keyboard and assistive-technology route to the same values (AGENTS.md
13). Tests: the colour maths and the triangle geometry (unit tests) and a frame test that the colour window shows the sliders and named swatches.
Not built: a gradient behind each slider, a list of recently used colours in the picker, an eyedropper.


## Several documents open (todo T4-06)

2026-12-19. The desktop app keeps several drawings open in tabs: File > New tab (Ctrl+T) and File > Open in new tab... (desktop; the browser build says it is not available there), with a document tab strip above the ribbon while more than one document is open. Each tab keeps its own engine, file path, baseline, dirty state, undo labels, selection, page index and page-link history; switching parks the shown document and restores the other (view reset to fit). A tab with no unsaved changes closes with its × (Ctrl+W is not bound); closing a tab with unsaved changes says so in the status line and keeps it open until it is saved (or its changes are undone). Closing the window with any tab dirty asks the existing quit question, saving or asking for each dirty tab in turn. Tests: `open_tabs_keep_their_own_documents_and_undo_history`, `a_file_opens_in_a_new_tab_and_a_tab_with_changes_is_not_closed`.

Limits: AutoRecover copies only the shown tab (a parked dirty tab has no recovery copy until it is shown again); the file-changed-on-disk check watches the shown tab and checks a tab again after switching to it; there is no tiling/cascading, moving a tab to its own window, or Ctrl+W, and the window title names the shown drawing only. Opening a file with the ordinary Open... still replaces the shown tab (asking first when it has unsaved changes).
