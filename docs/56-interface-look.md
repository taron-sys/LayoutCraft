# 56. How the window looks (desktop)

Written 2026-12-07.

## Colours

`layoutcraft-app/src/appearance.rs` names every colour of the interface:

- `Chrome`, one for each UI color mode (View > UI color mode, also File > Options): neutral greys and one accent. `visuals` gives the toolkit's styling from it, so
  panels, buttons, inputs, separators and menus follow it too. The test `text_and_icons_are_readable_in_both_palettes` holds text to
  4.5:1 and icons to 3:1 (`AGENTS.md` rule 13).
- `mark`, shared by both palettes: what is drawn over the page (selection, handles, guides, connection points) and the paper under a
  shape's picture.

Colours that belong to the drawing or to a colour picker are not interface colours and stay where they are. The palette is our own.

## Shape cards

The Shapes panel lists square cards: the master's own picture (its colours are kept) over its name on up to two lines. The name is
also the tooltip and the accessible label. A card has no border at rest, is filled under the pointer, outlined with the keyboard
focus, and when picked to be placed is tinted, outlined, marked in its corner and reported as selected. Names stay visible because
vendor stencils have many devices that look alike.

## Checked

By screenshot of the release build on Windows, both palettes, with the built-in stencil and one local vendor stencil. Not checked by
hand: hover, keyboard focus, other operating systems, a screen reader.

## Font

`layoutcraft-app/src/fonts.rs` looks, after the start and off the interface thread, for an installed family with a regular and a bold
face: Segoe UI on Windows; Helvetica Neue or Arial on macOS; Inter, Noto Sans, Ubuntu, DejaVu Sans or Liberation Sans elsewhere. The
toolkit's own fonts stay behind it for signs it lacks, and stay alone when none is found or a face cannot be parsed (it is tried on a
separate context first, because the toolkit stops the program on a bad face). Headings, the chosen ribbon tab and the shown stencil
are bold. No font file is shipped (`AGENTS.md` rule 20); the face is read from the user's system. The drawing's own fonts are chosen
by the renderer and are not affected.

Checked by screenshot on Windows (Home, Design and View tabs, no label clipped). Not tried: Linux and macOS.
