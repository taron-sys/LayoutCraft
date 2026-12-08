# Managing the masters of a stencil

Stage 2 of making stencils (stage 1: `57-stencil-writing.md`): rename, delete, duplicate and reorder masters, with undo.

## Measured in Visio

A stencil made in the installed Visio over COM (a hidden instance), saved before and after the changes:

- The order of the masters is the order of the `Master` elements in `masters.xml`. Setting `Master.IndexInStencil` moves the
  element; the IDs stay.
- Renaming changes `Name` (with `IsCustomName` 1) and `UniqueID`. `NameU` and `BaseID` stay.

A stencil changed here (moved, renamed, duplicated, deleted) opens in Visio with that order and those names, and its masters drop.

## Rules (`layoutcraft-vsdx::stencil_manage`, `Engine::stencil_change`)

- Only the master list, its relationships and the content types are rewritten. Other parts are copied unchanged; deleting a
  master also removes its pictures when no other part uses them.
- A name that is taken gets a number. A copy has an identity of its own.
- The Shapes panel now lists masters in the stencil's order and by their shown name, as Visio does. It used the order of the IDs
  and the universal name.
- Each stencil has its own undo and redo (30 steps), apart from the drawing's.

## Where

- Desktop: the master's context menu; F2, Ctrl+D, Delete and Alt+Left or Right on a focused master; "Undo in stencil".
- Browser: the same keys and buttons on a stencil that takes shapes; "Download stencil" saves it.
- MCP: `edit_stencil` changes a `.vssx` below the root.
