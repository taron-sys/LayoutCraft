# SVG as editable shapes

Stage 2 of SVG import (stage 1: `58-svg-pictures.md`): an SVG file can become native shapes, one for each path, grouped when
there are several (`Engine::insert_svg_shapes`, MCP `insert_picture` with `"as": "shapes"`).

## The question (stage 3)

Dropping an SVG file, or choosing one with Insert > Picture, asks: picture or editable shapes, with a preview and what would be
left out. "Remember my choice" is used by later drops and pastes; Insert > Picture always asks, which is where the answer is
changed or forgotten. Several dropped files get one question. With no drawing open a blank one is made. The question comes from
`Engine::svg_choice`, so both hosts say the same.

## What is carried over

The cleaned SVG of stage 1 is read with `usvg`, which has already turned basic shapes into paths, text into outlines and
resolved styles and transforms.

- Paths with straight and Bezier segments (`RelMoveTo`, `RelLineTo`, `RelCubBezTo`); several runs of one path cut holes.
- Solid and linear-gradient fills, line colour, width, transparency, round or flat caps.
- Dash patterns become the nearest of the drawing's patterns (dashed, dotted, dash-dot).
- Radial gradients are filled with their middle colour and gradient lines are drawn in one colour. Filters, masks, clipping,
  patterns, blend modes and pictures inside the SVG are not carried over. All of this is named to the user, who can insert the
  picture instead.
- More than 2000 paths or 100000 segments are refused: the picture is the better form.

The members' position and size are formulas of the group's size, so the group resizes as one.

## Stencils (stage 4)

"New stencil from SVG files" and SVG files dropped on the Shapes panel make one master for each file, named after it; the import
question offers the same and chooses it for several files. A master is the converted shapes, or the picture when the file cannot
become shapes (`Engine::stencil_add_svg`; MCP `save_to_stencil` with `svg`). The stencil is then saved as `.vssx` (see
`57-stencil-writing.md`). In Visio the saved masters open and drop as the files look; a picture master shows its PNG.

## draw.io and Excalidraw

Both exports turned a freely drawn outline into lines, which lost its fill. Now:

- draw.io: a filled outline that is not one of draw.io's own shapes goes as an SVG picture of exactly what is drawn here.
- Excalidraw: a filled outline stays a filled line. With holes, several colours or a gradient it goes as an SVG picture.

This applies to all drawings, not only to converted SVG files, and the export says how many shapes became pictures. It changes
output that the export comparison tests record.

## Visio

A drawing with converted files (curves, a path with a hole, a linear gradient, a dashed line, text) was opened in the installed
Visio over COM (a hidden instance). Each file is a group (`Type` 2) with one member for each path, and the page export looks as
the file does. Setting a member's `FillForegnd` recolours it, and setting the group's `Width` and `Height` resizes the members with
it.
