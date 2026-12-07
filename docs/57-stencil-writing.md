# Writing stencils

Stage 1 of "create and edit stencils": a new stencil, the selected shapes added to it as a master, saved as `.vssx`.
The code is `rust/layoutcraft-vsdx/src/stencil_write.rs`; the engine calls are `stencil_new`, `stencil_add_master`,
`stencil_export`, used by the desktop app, the MCP tool `save_to_stencil` and the wasm exports. The browser shell has no
buttons for it yet.

## What Visio needs in a stencil

Measured on the installed Visio over COM (a hidden instance), by opening variants of our files and by letting Visio save
an empty stencil of its own:

- Without `visio/windows.xml` or without `visio/pages/pages.xml` Visio refuses the file ("some parts are missing or
  invalid"). Visio's own stencil has an empty window list and one page element that has a page sheet and no page part.
- The master's top shape must not have ID 1 (see `builtin.rs`); we use 5.

## How a master is made

- Several shapes are grouped in a copy of the drawing, so a master has one top shape. The drawing is not changed.
- A shape that is an instance of a drawing master is written out with what it inherits: cells (`F='Inh'` keeps the
  master's formula), section rows (`Del='1'` removes one), text, pictures and sub-shapes.
- IDs are renumbered from 5 and `Sheet.N!` formulas follow. A formula that speaks of a shape outside the master keeps its
  value and loses the formula. Layer membership is dropped.
- The master goes into the stencil through the same code that carries a master into a drawing (`stencil::import_master`),
  so styles, palette colours, fonts and pictures come along. Other parts of an existing stencil are copied as they are.
- Files that are not stencil packages (drawings, templates) cannot be added to. The MCP tool refuses to write over an old
  binary or XML stencil.

## Checked in Visio

Stencils made here, and a stencil made by Visio with a master added here, open without a message, and their masters drop
with the size, text, fill and picture of the source shapes. For 28 masters of vendor stencils (local examples, not in the
repository) each was dropped into a drawing, added to a new stencil and dropped from it again, and Visio's picture of the
result was compared with its picture of the drawing.

Differences found that come from dropping a master into a drawing, not from writing the stencil (not fixed here):

- A master made of several top shapes places only its first shape.
- A 1-D master that stands upright is placed lying down (its cached angle still says upright, until Visio recalculates).
