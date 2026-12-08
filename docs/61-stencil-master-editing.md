# Editing a master

Stage 3 of making stencils (stage 2: `60-stencil-management.md`): a master is edited in a view of its own with the ordinary
tools: geometry, styles, text, connection points and shape data.

## How

- The view is a drawing of one page: the stencil package with its type changed, the master's shapes as the page and the
  master's `PageSheet` as the page sheet (`layoutcraft-vsdx::stencil_edit`). Nothing is converted, so what is not touched is
  written back as it was read.
- Saving puts the page back into the master part, drops the old `Icon` (Visio draws a new one) and gives the master a new
  `UniqueID`. `BaseID` stays. An edit is one undo step of the stencil.
- A master that was one shape stays one: shapes added next to it are grouped with it.
- `Engine::begin_master_edit` puts the open drawing aside, with its undo steps, until `end_master_edit`. Opening or starting
  another drawing is refused meanwhile.

## Placed shapes

Shapes already placed from a master do not change: a drawing keeps its own copy of every master it uses. Dropping the changed
master into such a drawing adds the new version next to the old one. Updating placed shapes is not offered.

## Limits

- A shape placed from a stencil, and a connector of the connector tool, refer to a master the stencil does not have; the save
  is refused until they are removed.
- Measured in Visio (a hidden instance): a stencil with edited masters opens and its masters drop.

## Where

- Desktop: "Edit shape" in the master's menu, or Ctrl+E; a bar with "Save to stencil" and "Back".
- Browser: the "Edit shape" button or Ctrl+E, with the same bar.
- MCP: `edit_stencil` with `to_drawing` and `from_drawing`.
