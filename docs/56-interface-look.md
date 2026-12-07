# 56. How the window looks (desktop)

Written 2026-12-07.

## Colours

`layoutcraft-app/src/appearance.rs` names every colour of the interface:

- `Chrome`, one for each palette (View > Palette): neutral greys and one accent. `visuals` gives the toolkit's styling from it, so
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
