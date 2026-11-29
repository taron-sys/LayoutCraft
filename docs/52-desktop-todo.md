# 52 Desktop parity: what is left

Written 2026-11-29, when the desktop parity work moved to another machine and the work here turned to drawings and stencils
that open badly. [43](43-ui-parity.md) is the full comparison, with sources and priorities; this note is the working list.
Check the code first: parts of 43 are older than the app.

## Asked for by the maintainer

1. **Connector line ends before drawing** (2026-11-29, for drawings with many connectors of one non-default kind, such as
   network diagrams). With the Connector tool in hand, or with nothing selected, the Line ends menu should set the ends and
   sizes that new connectors get; the setting stays until changed, is visible, and has a way back to the default. It
   applies to every way of making a connector (Connector tool, connect arrows, a shape dropped on an arrow). The rule
   belongs in the engine, one undo step per connector. Check in Visio that a connector drawn this way shows those ends.
   Today: ends can only be changed on what is already selected (Home > Select > All connectors, then Line ends, changes
   them all at once); Copy Format does not copy line ends.

## Containers, callouts and lists ([45](45-containers.md))

- Fit to contents in LayoutCraft.
- A container grows to hold what is dropped on it (measure in Visio first).
- Align, distribute and rotate containers (measure first).
- A container tools tab or menu: margins, resize setting, styles.
- Callouts.
- Lists and swimlanes.

## Missing in the desktop app

| Priority | Feature |
| --- | --- |
| P1 | Shape Styles: quick style gallery |
| P2 | Lock a shape from the ribbon |
| P2 | Backgrounds as background pages from the Design tab |
| P2 | Layout: connector style; re-layout page (a large engine feature, agree on it first) |
| P2 | Tools: text block (move the text inside a shape; engine work); edit points and fit curve |
| P2 | View: page breaks; print preview |
| P2 | Options: customise the ribbon and the quick toolbar |

The ribbon tests in `rust/layoutcraft-app/src/ribbon.rs` list which commands are not built and which desktop-only
commands exist; a new button changes those lists, so say so in the pull request.

## Partly there (P0 and P1)

- Save: Ctrl+S saves a copy; saving in place is an open decision (below).
- Drawing tools: no arc, freeform or pencil.
- Dynamic grid and AutoConnect: simpler than described in 43.
- Task panes menu, comments pane (no replies, not docked), Shape Data window, New (blank pages only, no templates), help
  pane, snap and glue settings (no glue settings).
- Copy Format gives the format once and leaves out gradients, fill patterns and effects other than the shadow.
- Shape effects are one preset each, without settings.
- Command search: Enter does not run the first match.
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
