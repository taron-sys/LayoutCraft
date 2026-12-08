# SVG pictures

Stage 1 of SVG import: an `.svg` file can be inserted as a picture (Insert > Picture, dropping a file, pasting in the browser,
the MCP tool `insert_picture`, and draw.io or Excalidraw files that hold SVG pictures).

## What Visio does with SVG

Measured on the installed Visio over COM (a hidden instance):

- Visio's own import of an SVG file (`Page.Import`) does not keep a picture: it makes a group of native shapes.
- A `.vsdx` picture is a bitmap or metafile. A PNG picture whose page also relates to an `.svg` part opens without a message
  and shows the PNG. Saving the drawing in Visio drops the `.svg` part.

## What we write

- The PNG is the picture of the shape (what other programs show), at most 2048 pixels on the long side.
- The SVG is kept beside it (`visio/media/layoutcraft<n>-<hash of the PNG>.svg`). LayoutCraft shows it and gives it to
  draw.io and Excalidraw. After a save in Visio only the PNG is left.

## Files from outside

`layoutcraft-render/src/svgfile.rs` parses the file and writes it out again with `usvg`, so what is stored has no scripts,
style sheets or references: nothing outside the file is read, not by path and not by address. SVG files inside the SVG are left
out. Refused: more than 5 MB, 50,000 elements or 64 levels, a document type with its own entities, `.svgz`. Whatever is left
out is reported (status line, MCP `notes`). Text becomes outlines with the fonts of the computer; the browser build has none
and says so.

## Not yet

Editable shapes from an SVG, the choice between picture and shapes, and stencils from SVG files are later stages.
