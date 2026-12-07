# 54. My Shapes folder and empty stencils

Written 2026-12-07.

## Measured in Visio (hidden instance of its own, Visio 16.0 build 14332, copies in a scratch folder)

| What | Result |
| --- | --- |
| `Application.MyShapesPath` | `Documents\My Shapes` of the user |
| `Documents.OpenEx` on a 0-byte `.vssx` | opens: `Type` 2 (stencil), 0 masters, no error |
| the same on a 0-byte `.vss` | the same |
| a `.vssx` cut in half | error: "Visio cannot open the file or a component in the file because it is corrupt." |
| a text file named `.vssx` | the same error |
| a healthy stencil | opens as `Type` 2 |

A real My Shapes folder on the measuring machine holds a 0-byte `Favorites.vssx` (what Visio keeps when nothing was favoured), a
`desktop.ini` and a folder `_private` with an icon only. Not measured: how Visio's own menu lists subfolders (listing one level down as a
submenu is our choice, taken from how the folder is used, and has not been compared with Visio's menu).

## What LayoutCraft does

- `layoutcraft-app/src/myshapes.rs`: `scan` lists the stencils (`.vssx`, `.vssm`, `.vss`, `.vsx`) directly in the folder and one level
  down in each subfolder (a subfolder with no stencil is left out), by name without regard to case, never failing (a missing or unreadable
  folder is an empty list). Only names are read. At most 500 are listed and the rest are counted in the menu.
- More shapes > My Shapes shows the list. The folder is read when the menu is open (not again within two seconds), never at start-up.
  The folder is `Documents\My Shapes`, or the first line of `myshapes.txt` in the app's own settings folder (no dialog for it yet).
- Choosing a stencil opens it like Open stencil file...; one that is open already is shown, not opened again.
- An empty stencil opens (Visio does) and the pane says "This stencil has no shapes."
- The browser build has no folder access and has no My Shapes menu.

## Not done

- A dialog to choose another My Shapes folder (the Windows file dialogs of the app are hand-written and have no folder picker).
- Search in stencils that are not open (decide after using the menu).

## Added later

- Ctrl+click on a stencil in the list opens it without collapsing the one that is shown.
- Probe 2 (2026-12-07, hidden Visio instance): Visio opens a file with a relationship or Override to a part that is not there, and a page that is not
  well formed opens empty; a missing `[Content_Types].xml` or `_rels/.rels` is refused. See docs/55.