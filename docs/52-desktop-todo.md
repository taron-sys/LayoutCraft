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
  check in Visio that a connector drawn this way shows those ends. Copy Format still does not copy line ends.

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
- Callouts, lists and swimlanes: `docs/45-containers.md` records them under "Not established". Measure how Visio writes
  and treats them before building.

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
  The engine writes the `TextXForm` cells (`page_op` 41, `layoutcraft-vsdx`'s `text_block_patches`). No Ctrl+Shift+4
  shortcut yet.
- [x] P2 Tools: edit points and fit curve. Built 2026-12-12: Home > Tools > Shapes > Edit Points shows a freeform's points
  (the engine's op 27 moves one, op 29 deletes the chosen one, each one undo step); Fit Curve (op 35) smooths an open
  polyline. Inserting a point (op 28) and the arc bow (op 34) are not wired to the app yet.
- [x] P2 View: page breaks. Built 2026-12-12: View > Show > Page Breaks draws dashed lines where the printer cuts the
  page into sheets. The engine's `page_breaks_json` carries the rule measured for the web shell (Visio, step 225):
  printable area over the print scale, from the page's bottom-left corner, and no cuts when the drawing fits one sheet.
- [x] P2 View: print preview. Built 2026-12-12: File > Print Preview (and Preview... in the Print dialog) shows one
  page at a time as it prints, with Previous/Next page. The picture comes from the engine's print scene
  (`Engine::print_page_rgba`), which is the same view the PDF export draws.
- [x] P2 Options: customise the ribbon and the quick toolbar. Built 2026-12-12: File > Options lists the quick access
  toolbar's commands (add, remove, move up or down, up to ten) and a checkbox per ribbon command; the choices are kept
  in `qat.txt` and `ribbon-hidden.txt` in the settings folder. No Advanced or language settings.

The ribbon tests in `rust/layoutcraft-app/src/ribbon.rs` list which commands are not built and which desktop-only
commands exist; a new button changes those lists, so say so in the pull request.

## Partly there (P0 and P1)

- Save: Ctrl+S saves a copy; saving in place is an open decision (below).
- Drawing tools: no arc, freeform or pencil.
- Dynamic grid and AutoConnect: simpler than described in 43.
- Task panes menu, comments pane (no replies, not docked), Shape Data window, New (blank pages only, no templates), help
  pane, snap and glue settings (no glue settings).
- Copy Format gives the format once and leaves out gradients, fill patterns, effects other than the shadow, and line ends.
- Shape effects are one preset each, without settings.
- Container style: one plain look.

## Open decisions for the maintainer

- Arrow keys: move to the next grid position, and Shift + arrow one screen pixel (changes today's steps)?
- Should Ctrl+S save over the opened file?
- The Home tab says **Select** twice (pointer tool and menu) and **Styles** twice (drop-down and button): rename?
- Tidy Spacing uses our own rule; compare with another product's result or keep it?
- Lock shape and reverse ends: more engine behaviour behind them?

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
