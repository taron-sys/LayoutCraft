# 56. Text on a line, and margins larger than the shape

Written 2026-12-07 (report #109).

## Measured in Visio (hidden instance of its own, Visio 16.0)

Shapes with text and no text transform, 14 pt, drawn through automation and exported as SVG. The baseline is given below the middle of
the shape (negative: above), in points. Margins are 0.0556 in unless named.

| Shape | `VerticalAlign` | Baseline |
| --- | --- | --- |
| line | middle | 4.2 |
| line | top | 16.6 |
| line | bottom | -8.2 |
| line, `TopMargin` 0.4 in, `BottomMargin` 0 | middle | 18.6 |
| box 0.05 in high | middle / top / bottom | 4.2 / 14.8 / -6.4 |
| line, three lines of text (first baseline) | middle | -12.6 |
| box 0.6 in high, top and bottom margins 0.4 in | middle | 4.2 |
| box 0.6 in high, top margin 0.5 in, bottom 0.3 in | top | 27.0 |

So the text area runs from the top margin to the bottom margin even when that leaves a negative height: top aligned text starts at the
top margin, bottom aligned text ends at the bottom margin, middle aligned text is centred between the two.

## What LayoutCraft does

`text_block` in `layoutcraft-vsdx/src/import.rs` keeps a block at least 4 px high and places it by that rule. The shapes above, saved by
Visio and rendered by LayoutCraft, were within 1.2 px of Visio's baselines. Not measured: shapes with their own text transform, and
vertical text.
