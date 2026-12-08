# Visio import

> This note describes the removed JavaScript importer. The Rust core reads `.vsd` and `.vdx` as described in [47](47-legacy-formats.md).

> Historical note: the JavaScript editor described here (the `js/` folder) was removed; see [42](42-javascript-removal.md). The last commit that still has it is `c9aa852`. The Rust crates carry this work now.

## Entry points

`js/visio.js` exports `importVisioFile(file)`. It dispatches on extension:

- `.vdx` → `importVDX(text)` (single Visio 2003 XML file)
- `.vsdx`, `.vstx`, `.vsdm`, `.vstm` → `readZip(arrayBuffer)` then `importVSDX(zip)`
- everything else → error

`.vsd` is deliberately unsupported: it is a legacy binary format.

## ZIP reading

`readZip` is a small central-directory ZIP reader:

- finds the End of Central Directory (EOCD)
- reads central directory entries
- supports stored (method 0) and deflate (method 8)
- inflates deflate entries with `DecompressionStream('deflate-raw')`
- returns a `Map<path, Uint8Array>`

It does not support ZIP64, encryption, or unusual compression methods. Standard
VSDX files use deflate and work.

`VSDX` page parts are located through `visio/document.xml`, its relationships,
`visio/pages/pages.xml`, page relationships, and a sorted
`visio/pages/pageN.xml` fallback.

A page is called by its `Name`, the name its tab shows; `NameU` is used only when there is no `Name`. Checked 2026-11-29
against the page names Visio reports through automation for every drawing of the test set where the two differ.

## Master and style resolution

`VisioFile` (in `js/visio.js`) holds:

- `masters` — parsed `visio/masters/masters.xml` and each master part
- `styles` — all `StyleSheet` elements from `document.xml`
- `theme` — parsed theme and variation colour schemes

For each page shape:

- the page shape's own cells override inherited master cells
- a cell marked `F="Inh"` is skipped only if its cached `V` is not concrete
- `MasterShape` resolves nested master body shapes
- style chains are followed through `TextStyle`, `FillStyle` and `LineStyle`
- `theme` and `QuickStyle*Color` cells supply themed/quick-style colours

The model does **not** retain master references; the final appearance is
flattened into the editable shape and `parts`. Phase A/B/C save metadata retains
the page shape ID, not a reconstructable master graph.

## A 1-D master that does not run level

Measured in Visio (a hidden instance) on masters that point up, down and right to left, with and without a height: the drop puts
the pin on the drop point and keeps the master's own direction between `BeginX`/`BeginY` and `EndX`/`EndY`. The masters probed
had their pin in the middle of the line.

## Shape traversal

`buildPage` walks page `<Shape>` elements recursively for known containers.

Special handling:

- **CONNECTOR_MASTERS** and any shape with `ObjType=2` and Begin/End cells are
  imported as connectors, even when the master is a group.
- **Page-level groups** (`Type="Group"` with nested `<Shapes>` and no
  master-derived body) are traversed. Every child is imported with the group's
  origin and `group` metadata; nested groups keep `rootId`/`parentId`/`depth`.
  The group text block and text style are stored as `labelRel`/`labelStyle` so
  the editor can draw the group label behind its members.
- **Containers** are detected from `CONTAINER_MASTERS`, container categories
  (`CFF Container`, `Pool`, `Swimlane`, `Lane`, `Phase`,
  `ContainerStyleDefaults`) or `User.msvSDContainer*` rows. A bare
  `User.msvStructureType="Container"` is not enough: Azure/network icon groups
  use it but must keep their parts as one shape.
- **Inline CFF roles** are classified from the explicit Category/Structure and
  list rows: `CFF Container` → pool, `CFF List` + `Swimlane` →
  lane list, `CFF List` + `Phase` → phase list, `Swimlane` → lane, `Phase` →
  separator. A plain shape with these rows gets `containerKind`,
  `containerId` and `containerInfo` and a `page.containers` record, so
  LayoutCraft-authored swimlanes re-import as editable CFFs. Lists link to their
  pool and lanes/separators link to their list; the `Relationships` cells stay
  the writer's source of truth.
- Container bodies and titles are imported and grouped; **membership of user
  tasks is not resolved** (Visio stores it through `CONTAINERSHEETREF`/list
  formulas, not a `<Member>` tree).
- Non-container groups with a master that has a nested body are treated as one
  custom shape, using the master's body shapes as `parts` (icons, 3-D blocks).
- Rotated page-level groups are handled with the full transform chain: each
  group's `Pin`/`LocPin`/`Angle` composes onto its parent, so children import at
  their real page positions and carry the cumulative rotation. A group's text
  block is mapped through the same transform and the renderer draws the rotated
  label. `page.visio.rotatedGroups` still records the rotated group IDs; saving
  supports a whole-group move but not a rotated resize (see
  [Save](05-vsdx-save.md#group-edits)).
- Ordinary page shapes are imported as catalogue shapes or custom shapes.
- Imported `z` is assigned from source order; connectors and shapes share the
  page stack.

## `HideText` on a page shape without a master

A page shape's `HideText` hides its text whether or not it comes from a master (observed on rendered pages: a pasted rack
picture whose own text is hidden shows no caption).

## Containers and lists

Container/list shapes are identified from `User.msvSDContainer*` /
`msvSDListItemMaster` metadata (a bare `msvStructureType="Container"` is not
enough — see the Azure icon-group false positive). Membership is serialised in
each shape's `Relationships` cell:

```text
container: SUM(DEPENDSON(1,Sheet.7!SheetRef(),Sheet.6!SheetRef()))
member:    SUM(DEPENDSON(4,Sheet.1!SheetRef()))
```

`layoutcraft-vsdx/src/containers.rs` decodes types 1 (container→members), 2 (list→items),
4 (member→containers), 5 (list item→list) and 11 (list↔related list); either end of a membership is enough, and a
reference to a shape the page does not have is left out. The page gets `containers: [{ visioId, kind, members, items,
related }]` (`kind` is `list` for a record with items); members get `shape.containers` / `shape.listOf` (connectors
`containers`). A shape can belong to several containers (a CFF task is in the pool list, a lane and a phase).

Deleting a container or list deletes what it holds, and copying one copies what it holds, the copies naming each other;
a deleted shape's references leave the other shapes' cells ([45](45-containers.md)). Moving a container or list moves what it holds with it;
a shape moved wholly into a container joins it, and a member moved so that it no longer lies inside leaves it.

## Row bands in database diagrams

We paint a band behind a list row (database attribute) in its `User.BackFillColor`. Its formula falls back to the row's own
fill colour when the table gives no row colour; Visio shows the table behind such a row (measured: PNG export and the cell
read through COM). So there is no band when the colour is the row's own fill and the row's geometry has `NoFill`.

## Geometry

A line shape (one with begin and end points) may have a zero width, or a negative width or height when it runs left or
down; Visio draws it (measured 2026-11-30 through automation on stencil masters of third-party samples: a box 0 x 5.2
and boxes of negative height, each with geometry). It is drawn with the same points and a positive box.
Where its straight lines leave the box (a cable bracket on a box of zero width), `Rounding` rounds the line's own corners.
A group with begin and end points and a negative height (a connector-like group that runs down) is drawn too, with its
members where they were (checked 2026-12-01 on third-party samples). One with a negative width, or whose master
holds members of negative size, is still left out.

`Rounding` is a length of the drawing: on a scaled page it shrinks with the outline. An outline drawn inside its box (a
name tag or frame inset by its line) is rounded itself, not clipped to a rounded box (checked 2026-12-01 against the pages
Visio draws for two third-party samples).

A container is drawn member by member. An instance that writes no members of its own (a stencil's preview, a master
just dropped) is drawn from the master's members instead, as Visio shows it (checked 2026-12-01 on two third-party
sample containers).

A shape written `Del='1'` (its ID is 4294967295), on the page or in a group, was deleted from the instance: neither it
nor the master shape it names is drawn, with what that holds. Checked 2026-11-30 against Visio's export of a test drawing
with such members.

A shape or group with **no Geometry section** (none of its own and none from a master) paints no fill and no line, whatever
its cells say; its text and its member shapes still draw, and a picture is its own content. Measured 2026-11-27 in Visio
16.0 through automation: rectangles whose section was deleted, and a group, drawn for the purpose, exported to PNG with no
pixel of their fill colours. A group without geometry still shows its own text unless its `DisplayMode` is 0 (behind its members for 1,
in front for 2 or no cell), measured the same way with 0, 1 and 2.

`partsOf` builds the drawable representation:

- A shape with its own geometry is drawn from its evaluated rows.
- A shape with a master body can produce one part per nested master sub-shape.
- 3-D masters detect bevel cells and foreshorten the top face; a front face is
  shaded and a bottom lip is added.
- Page geometry merges master geometry rows with page overrides.
- `NoFill`, `NoLine` and `NoShow` flags are honored where evaluated.

Supported row types:

| Row | Handling |
| --- | --- |
| `MoveTo`, `LineTo` | Exact |
| `RelMoveTo`, `RelLineTo` | Exact relative mapping |
| `ArcTo` | Exact circular arc from the bow (`A`, sagitta) |
| `Ellipse` | Centre plus edge points converted to two arcs |
| `EllipticalArcTo` | Ellipse solved from start/end/control point plus `C` angle and `D` axis ratio, then sampled |
| `NURBSTo` | De Boor evaluation of the `E` NURBS formula, including degree, knot values, weights and `xType`/`yType` scaling; row `A`–`D` supply the surrounding knots/weights |
| `PolylineTo` | Endpoint plus the interior `POLYLINE(...)` vertices, with percentage/local coordinates |
| `SplineStart`/`SplineKnot`/`SplineEnd` | Uniform periodic splines (closed loops) from the stored knot sequence; other knot layouts fall back to a clamped uniform spline |
| `InfiniteLine` | Drawn as a long segment through the two points; the section is left unclosed |

Curves are sampled to fine polylines so the renderer, hit testing and SVG
export share one path representation. NURBSTo is what Visio's Freeform/spline
tool writes; the older SplineStart rows are supported for files that contain
them.

The importer is designed for rendering, not for reconstructing a ShapeSheet.
Unsupported geometry falls back to cached values or is approximated.

## The stored path of a turned line

Where a line's stored geometry lies away from `BeginX`/`EndX` we draw the stored path. That geometry is in the shape's own
frame: `Angle` and the flips apply. Without them every turned line looked "away" and was drawn unturned (a schematic's
vertical pin lines as long horizontal strokes; COM gives them vertical begin and end points).

## Units

`inches(cell)` returns the cell's cached `V` directly. This is intentional:

- Visio's cached values are always internal units (`IN` lengths, `DA` radians)
- the `U` attribute is only for display
- applying `U` again caused the historical 72x/25.4x scaling bugs

## Formula evaluation

`FormulaParser` is a compact recursive-descent evaluator for the formula subset
used by geometry and colour cells. It is not a Visio formula VM.

Builtins/cases include:

`abs`, `acos`, `and`, `asin`, `atan`, `atan2`, `ceiling`, `cellisthemed`,
`cos`, `deg`, `exp`, `floor`, `guard`, `if`, `index`, `int`, `isthemed`, `log`,
`lumdiff`, `max`, `min`, `mod`, `msotint`, `not`, `or`, `power`, `rad`, `rgb`,
`round`, `setatref`, `setatrefexpr`, `setf`, `shade`, `sign`, `sin`, `sqrt`,
`strsame`, `tan`, `theme`, `themeguard`, `themeval`, `tint`.

`GeometryScope` lazily resolves references used by master geometry:

- `Width`, `Height`, `PinX`, `PinY`
- `Scratch.A1` (formula 1-based → XML row IX 0-based)
- `User.*`, `Property.*`, `Prop.*`, `Controls.*`
- `Sheet.N!Cell`
- `GeometryN.Xm`

If a reference cannot be resolved, the cached `V` is used.

A full formula engine is deliberately not part of the importer: the cached `V`
values that Visio stores with each cell are used instead.

Lines may also break after a hyphen or a slash inside a word (measured 2026-11-28 in Visio 16.0 through automation:
narrow rectangles drawn for the purpose, exported to PNG).

## A white first fill style on a page that names no theme

Where the theme's first fill style is a literal white, a quick-style shape still takes its quick-style colour (activation bars
of sequence diagrams), but not on a page that names no theme: there Visio paints the white (COM: `FillForegnd` of a use-case
ellipse with matrix 1 and colour 102 is white, its line the colour 102).

## Pages with their own colours or effects

A theme part holds three numbered schemes: colours (`a:clrScheme`), the theme itself (`a:fontScheme`: fonts, variation styles)
and the fill, line and effect lists (`a:fmtScheme`, numbered in `fmtSchemeEx`). A page names them with `ColorSchemeIndex`,
`ThemeIndex` and `EffectSchemeIndex`, and one part can hold three different numbers (read from drawings Visio wrote after
`SetTheme` with a colour set of its own; one page checked against its SVG export). When pages differ, each is resolved from the
parts that hold its numbers. Drawings whose pages all name the same three keep the earlier rule (the last theme part).

The set of variation styles a page uses is its `VariationStyleIndex` (else the drawing's), not its colour variation: Visio
exports a page with colour variation 3 and style variation 0 with the fill style of the first set.

## Theme and quick styles

Theme loading parses `visio/theme/theme1.xml` and related theme parts, including:

- colour scheme
- background colour
- variation colour scheme list (`vt:variationClrSchemeLst`)
- explicit fill scoring to choose the active variation palette

The importer maps:

- `THEMEVAL`/`Theme` slots such as `AccentColor`, `AccentColor2..6`,
  `VariantColor1..7`, `BackgroundColor`, `FillColor`, `FillColor2`,
  `ConnectorColor`, `TextColor`, `Dark`, `Light`
- `MSOTINT`, `TINT`, `SHADE`, `LUMDIFF`, `RGB`, numeric arithmetic
- `QuickStyleFillColor` and `QuickStyleLineColor`: 0–8 base theme colours,
  100–106 active variation slots

Large container-like shapes get a light tint (85%) of a quick colour rather
than the raw accent, which keeps swimlanes from becoming solid colour blocks.
Explicit cached fill/stroke values take priority over quick styles.

## A theme's own grey line

A line style of the theme that is a shaded scheme colour (`lt1` at 58 percent, a pale grey) is painted as it is, whatever the
shape's `QuickStyleLineColor` says (Visio through COM: `LineColor` of a network diagram's Ethernet legs is RGB 200 200 200 with
quick-style colour 102). A plain white entry still takes the quick-style colour.

## Theme gradients on saved drawings

A themed shape of a saved drawing keeps the evaluated colour in `FillForegnd` and writes no gradient rows. `FillGradientEnabled`
1 says that the theme's gradient is painted over that colour (Visio's PNG export of icon drawings under the built-in themes; a
new `FillForegnd` on such a shape does not change what is painted either). We took the saved colour as the whole fill.

The gradient is built on the colour of an inherited `FillForegnd` (what Visio reports for a shape given a style from the
gallery can differ from the quick colour number we look up); a colour of the shape's own is not used for it.

## Styling

- `styleOf` collects fill, stroke, stroke width and dash from the shape, master
  and style chains.
- `partStyle` applies per-geometry `NoFill`/`NoLine`.
- `characterStyle` combines the shape Character row, master row and text style
  rows for font name, size, colour, bold/italic/underline and font.
- `characterRowStyle` does the same for any Character row referenced by a
  `<cp>` run.
- `paragraphAlign` reads horizontal alignment from Paragraph row 0;
  `paragraphRowStyle` reads alignment, bullet/string and indent for a `<pp>`.
- `verticalAlign` reads `VerticalAlign`.
- `textBlock` resolves the text box position/size.
- A line whose gradient is on (`LineGradientEnabled`) but has no `LineGradient`
  stops of its own is drawn white, whatever its `LineColor` and the stops of its
  style (measured 2026-12-03 in Visio, with a red `LineColor`
  and a themed style).

The editable model keeps the shape's base style plus an optional rich-text
model; ordinary single-run labels still use only `label`/style fields.

## A saved shadow pattern of 0

A page shape's saved `ShdwPattern` (formula `Inh`) is the value the theme gave when the file was saved. A master cell with a
formula of its own wins over it. When the master's cell has none, a saved 0 counts: Visio reports pattern 0 through COM and
draws no shadow, neither the flat one nor one from the theme.

## Text

`textOf` produces the plain label:

- strips `\r`
- converts Visio U+2028/U+2029 line separators to `\n`
- normalizes non-breaking spaces
- collapses spaces/tabs
- drops the last line break of the text, then trims the blanks before the first line and after the last character; empty lines stay

`richTextOf` parses the `<Text>` children into `shape.rich.paragraphs[]`:

- `<cp IX>` selects a Character row (font size/name, bold/italic/underline,
  colour)
- `<pp IX>` at the start of a paragraph (the start of the text, or after a line break) chooses its Paragraph row; in
  the middle of a line it has no effect, and the paragraphs after keep the row of the last one that began with one
  (measured 2026-11-29 in Visio through automation, rectangles drawn for the purpose). The row gives (alignment, bullet,
  bullet string, indent)
- `<fld IX>` becomes a field run with its `Field` row formula, format and
  cached value
- plain text nodes become runs; CRLF/U+2028 split paragraphs. A line break ends a paragraph even when it is empty: an empty
  paragraph takes a line's height wherever it is, and only the last line break of the text adds none (#108). Measured in
  Visio 16.0 through COM (2.2 x 3 in boxes, Arial 14 pt, page exported at 144 px per inch): `\n\n\nFOURTH` sits three lines
  below `FIRST` when top-aligned; with bottom alignment, `B` followed by 1, 2 and 3 line breaks sits 0, 1 and 2 lines above
  a plain `B`. A file we saved after an edit showed the same text and rows in Visio. A writer that makes `<Text>` from the
  model therefore adds one break to a label that ends with an empty line

Text background (`TextBkgnd`): the cell holds `#rrggbb` or a number, where 0 is none and n + 1 is colour index n (2 is white);
`TextBkgndTrans` of 100 % hides it. It is kept for a group's label, which Visio draws over the members with the whole text block
filled (measured on the HPE Aruba SFP modules), and for a line's or a connector's label, where Visio 2021 fills only the area of
the text, so the line is hidden behind the label and shows on both sides of it (#107, the reporter's Visio picture of a 5 in line
with a centred label). A plain 2-D shape gets none: a white block on its own fill changes nothing, and how far a coloured one
reaches there was not measured. Where the label of a line sits vertically is a separate gap (#109).

Rich text is retained when present (multiple runs/paragraphs, fields, bullets).
On save, an unchanged label keeps the source runs; editing the plain label
collapses that shape to one run. Fresh/rebuilt shapes write the stored runs,
paragraphs and fields back.

## Line height with several text sizes

Measured in Visio (a hidden instance, PNG export of boxes with a 40 pt first line and 10 pt lines under it): each line is as
high as its own largest characters, the line break included, so small lines under a heading stand close. We do not keep the
format of a line break on its own: an empty line takes the size of the line before it, and a larger break at the end of a line
does not raise it.

The estimate of the page's picture bounds still counts a line of a centred or bottom-aligned block at least as high as the
shape's first text: on posters with a large heading over smaller lines, Visio's picture reaches as far as that estimate.

## Connectors

Connector import:

- reads `BeginX/BeginY/EndX/EndY`
- reads `<Connects>` to find glued sheets
- uses exact local glue when the cached endpoint maps inside the target
- reads the connector's own Geometry rows as route waypoints
- skips `Del="1"` and empty rows
- imports line style, width, colour, label and arrow cells
- maps UML arrows: 12 dependency, 14 inheritance, 22 aggregation,
  38 composition; 0 none; 1/2 open; 4 filled default
- maps LinePattern: 0 none, 2 dashed, 3 dotted, 23 fine dash

UML/database relationship masters are groups but import as connectors via
`ObjType=2`/known names. Their `1`/`*` multiplicity text shapes remain separate
editable shapes.

Some connector route changes in Visio may not preserve dynamic rerouting after a
patch save; see [VSDX save](05-vsdx-save.md).

## A connector needs begin and end cells

A shape without `BeginX`/`EndX` is a 2-D shape even with `ObjType` 2. A converter that writes the ends inside an
`<XForm1D>` element (the older XML layout) gets 2-D shapes in Visio (COM: `OneD` false), drawn from their geometry. We took
them for connectors without ends and drew nothing.

## Shape Data and data graphics

Visio Shape Data is `Section N='Property'` with one `Row N='Row_N'` per property.
`Value`, `Prompt`, `Label`, `Format`, `SortKey`, `Type`, `Invisible`,
`Verify`, `DataLinked`, `LangID` and `Calendar` are imported into
`shape.data`. String values carry `U='STR'`; the cached `V` is what is read.

A LayoutCraft-authored data callout is an ordinary inline shape with a small
amount of transport metadata:

```xml
<Section N='Property'>
  <Row N='msvCalloutField'>
    <Cell N='Value' V='Alice' U='STR' F='Sheet.1!Prop.Row_1'/>
  </Row>
</Section>
<Section N='Field'>
  <Row IX='0'><Cell N='Value' V='Alice' U='STR' F='Prop.msvCalloutField'/></Row>
</Section>
<Text>Owner: <fld IX='0'>Alice</fld></Text>
<Section N='User'>
  <Row N='layoutcraftDGTarget'><Cell N='Value' V='1'/></Row>
  <Row N='layoutcraftDGField'><Cell N='Value' V='Row_1' U='STR'/></Row>
  <Row N='layoutcraftDGLabel'><Cell N='Value' V='Owner:' U='STR'/></Row>
  <Row N='layoutcraftDGPosition'><Cell N='Value' V='top' U='STR'/></Row>
</Section>
```

The `msvCalloutField` Property row is the bridge: Visio resolves a field from
a Property row, while a field whose formula is a direct cross-sheet property
reference is displayed blank. Non-free callouts also carry `PinX`/`PinY`
formulas such as `Sheet.1!PinX+(Sheet.1!Width*0.5-Sheet.1!LocPinX)` plus the
placement offset, so they follow the target in Visio.

The importer reads the `layoutcraftDG*` rows and restores `shape.callout` and
`shape.attachedTo` (resolved after every shape has its Visio ID). The callout's
own `msvCalloutField` row is hidden from the Shape Data UI. Visio's built-in
DataGraphic masters are hidden masters of `MasterType='2'`/COM type 5 with
`GraphicItems`; imported documents expose their callouts as ordinary nested
shapes, not as editable callouts in LayoutCraft.

A **data bar** is one inline shape with two Geometry sections:

- `Geometry IX='0'`: the filled body, `NoLine=1`; the right-edge `X` cells carry
  `F='Width*IF(<max>=<min>,0,MIN(1,MAX(0,(Sheet.<target>!Prop.<row>-<min>)/(<max>-<min>))))'`,
  so Visio fills the bar to the live percentage.
- `Geometry IX='1'`: the track outline, `NoFill=1`, using the shape's line
  colour/width.

The same `Property.msvCalloutField`, `Field` and text transport is used for the
value label (suppressed with `User.layoutcraftDGShowValue=0`). User rows
`layoutcraftDGBar`, `layoutcraftDGMin`, `layoutcraftDGMax` and `layoutcraftDGShowValue`
restore the kind, scale and label state; the importer takes the bar fill from
Geometry 0 and the track stroke from the last Geometry part.

A **data icon** is one inline shape with six Geometry sections:

- `Geometry IX='0'`: all five glyph outlines, `NoFill=1`, line colour/width
  from the shape.
- `Geometry IX='1'`…`'5'`: one filled glyph each, `NoLine=1`, with
  `NoShow='IF(User.layoutcraftDGLevel>=N,FALSE,TRUE)'`.
- `User.layoutcraftDGLevel` caches the current 1–5 level and carries a live
  formula over the target's property, e.g.
  `MAX(1,MIN(5,INT(((Sheet.1!Prop.Row_2-0)/(2000-0))*5)+1))`. Changing the
  property therefore hides/shows the filled glyphs in Visio.
- `layoutcraftDGIcon`, `layoutcraftDGIconSet`, `layoutcraftDGMin`, `layoutcraftDGMax` and
  the other `layoutcraftDG*` rows restore the kind, style and range. The importer
  takes the fill from the first filled part and the stroke from the outline
  part; `HideText=1` keeps the icon shape text-free.

A **data heading** is the same field-run callout transport with
`layoutcraftDGKind='heading'`. It has a filled box and shows the live value (and
optional prefix), but no leader line. `Heading 1`–`3` in Visio's `DVCALL`
stencil works the same way at runtime: a filled callout with a field, border
and fill options. LayoutCraft writes the heading as a normal text-field callout
with its own fill/line/font cells, so Visio renders and updates it live.

A **colour-by-value rule** lives on the target shape, not on a separate
callout. The importer restores it from User rows and the live fill formula:

```xml
<Cell N='FillForegnd' V='#ffeb84'
      F='IF((Prop.Row_2-0)/(2000-0)&lt;0.3333333333,RGB(248,105,107),
          IF((Prop.Row_2-0)/(2000-0)&lt;0.6666666667,RGB(255,235,132),
             RGB(99,190,123)))'/>
<Section N='User'>
  <Row N='layoutcraftDGColor'><Cell N='Value' V='1'/></Row>
  <Row N='layoutcraftDGColorField'><Cell N='Value' V='Row_2' U='STR'/></Row>
  <Row N='layoutcraftDGColorMin'><Cell N='Value' V='0'/></Row>
  <Row N='layoutcraftDGColorMax'><Cell N='Value' V='2000'/></Row>
  <Row N='layoutcraftDGColorLow'><Cell N='Value' V='#f8696b' U='STR'/></Row>
  <Row N='layoutcraftDGColorMid'><Cell N='Value' V='#ffeb84' U='STR'/></Row>
  <Row N='layoutcraftDGColorHigh'><Cell N='Value' V='#63be7b' U='STR'/></Row>
  <Row N='layoutcraftDGColorBase'><Cell N='Value' V='#ffffff' U='STR'/></Row>
</Section>
```

The formula is three equal bands from min to max. The cached `FillForegnd` is
the current band; the importer keeps it as the shape fill but derives the
visible fill from the rule. `layoutcraftDGColorBase` restores the pre-rule fill
when the rule is removed.

## Pictures and media

A Visio picture is a `<Shape Type="Foreign">` whose `<ForeignData>` names a
package media part through a relationship:

```xml
<Shape ID="1" Type="Foreign" ...>
  <Cell N="ImgOffsetX" V="0" F="ImgWidth*0"/>
  <Cell N="ImgWidth" V="5.6667" F="Width*1"/>
  ...
  <ForeignData ForeignType="Bitmap" CompressionType="PNG">
    <Rel r:id="rId1"/>
  </ForeignData>
</Shape>
```

The importer:

- resolves the page's rels part (`visio/pages/_rels/pageN.xml.rels`) and reads
  `visio/media/*` from the ZIP; a picture inherited from a master resolves
  through the master part's rels
- decodes the bytes to a data URL and shares one `doc.media` record between
  every shape that uses the same part (imported Visio packages already share a
  part, for example one PNG used on five pages)
- reads the natural pixel size from the PNG/JPEG/GIF/BMP header
- imports the picture as `shape.type = 'image'` with
  `shape.image = { mediaId, offsetX, offsetY, scaleX, scaleY, brightness,
  contrast, gamma, transparency, unsupported }`
- normalises `ImgOffsetX/ImgOffsetY/ImgWidth/ImgHeight` by the shape box, so a
  crop stays tied to the frame when the shape is resized in the editor
- uses Visio's own semantics for the adjustment cells; see
  
- keeps the text block, label, Character style, rotation, flip and group
  membership like any other shape

Supported previews are PNG, JPEG, GIF, BMP, WebP and SVG. EMF, WMF and TIFF are
kept in `doc.media` (so patch saves and fresh rebuilds preserve them) but the
editor shows a placeholder; Visio may still display the original in a patched
file.

**Transparency in 32-bit BMP pictures.** The BMP format calls the fourth byte of an uncompressed 32-bit picture with the
40-byte header unused, yet a user's `.vsdx` held such pictures with transparency in it (byte counts only: clear pixels were
black, edge pixels partial). Ignoring it drew a black background. The PNG served to renderers now treats the byte as alpha
unless it is 0 in every pixel or 255 in every pixel. If any colour is above its alpha, the colours are straight; otherwise
they are taken as premultiplied and scaled back. Some pictures of that file fitted each case. The package part is not changed.
Limits: a very dark straight-alpha picture looks premultiplied, so its soft edges come out too light; bitmaps inside EMF and
WMF pictures are not covered. This has **not been compared with Visio**.

**Indexed-colour quirk.** Visio 2021 ignores Brightness/Contrast/Gamma on
palette-indexed pictures (PNG colour type 3 and GIF). Transparency still
applies. The importer records `media.adjust = false` and the renderer skips the
filter, so the editor matches Visio; the inspector disables those three
controls with an explanation.

`.vdx` images are not resolved: VDX has no package media parts, and the VDX
path passes no rels. `.vsd` remains unsupported. OLE objects and ink are not
imported.

## EMF+ objects stored in pieces

Every record of a continued EMF+ object starts with the total object size ([MS-EMFPLUS]; seen in the bytes of an Office-written
picture: both pieces begin with it and the payloads add up to it). Only the first one was skipped, so a large embedded picture
got four stray bytes and was not drawn.

## VDX differences

`.vdx` is parsed from one XML document. The importer uses inline page shapes and
styles. Master resolution is much more limited than for `.vsdx`; no master
parts are loaded from `ctx.masters`. Treat `.vdx` as best-effort. It can still
be rebuilt into a fresh `.vsdx` from the imported model.

## Known import gaps

- `.vsd` binary
- EMF/WMF/TIFF pictures are preserved but not previewed; VDX images are not
  resolved
- OLE objects and ink
- full formula evaluation
- rich text is imported/rendered/saved, but hyperlinks in text, shape-data
  fields, autosize and some field formats are not modelled
- containers/groups: explicit groups are flat with group metadata, container
  membership is imported/editable, and inline containers plus horizontal/
  vertical CFFs can be authored; imported group lanes cannot be added/removed
- page setup UI, background editing, print settings, a layers pane (layers
  themselves import: see "Layers and guides" below)
- comments and review
- Visio-native DataGraphic masters: instances are recognised (master `User.msvCalloutType`
  = Text Callout / Heading / Data Bar / Icon Set) and tagged `nativeDataGraphic`
  (kind, master, target shape ID and field parsed from `Sheet.N!Prop.X`, label,
  cached value). They keep their cached geometry and are not editable callouts;
  only LayoutCraft-authored data graphics are managed as callouts, bars or icons.
  The JS importer also keeps native instances nested in master-composited groups.
  `visio/data` recordsets/connections are not modelled
- VBA/custom XML
- full theme/style fidelity for exotic templates

For a prioritised list see [Known gaps](07-known-gaps.md).

## Shadows and the picture's bounds

The shadow widens the picture by what is drawn. Where the drawing is much shorter than its box along an axis (a cloud in a
square box), the shadow follows the drawing, as the box itself already does (Visio's PNG export of a network diagram).

## Layers and guides

The PageSheet `Layer` section (one row per layer, `IX` = layer index) imports to
`page.layers` as `{index, name, visible, print, locked}`. A shape's `LayerMember`
cell (`"0;2"`) imports to `shape.layers`. Visio's rule, checked against
`Page.Export` on `test/corpus/layers-guides.vsdx`: a shape is drawn when it has no
layers or at least one of its layers is visible; a shape on a visible and a hidden
layer stays drawn. Shapes that fail the rule get `layerHidden`, are skipped by
both renderers and by connector hit-testing, and members of a group on a hidden
layer inherit that. Unknown layer indices count as visible.

`Print = 0` only affects printing/export (Visio's `Page.Export` omits those shapes
but they are visible on screen), so it is recorded but not applied. Locked layers
are recorded; the editor does not enforce the lock yet. Connectors are not
filtered by layer.

`Type="Guide"` shapes import to `page.guides` as `{visioId, xIn, yIn, angle}`
(inches, Visio's y-up page space). They are not drawn, no longer appear as stray
empty shapes, and a patch save leaves them in the package untouched.

## Group identity

Groups that are flattened into world-space member shapes (page groups and
containers) are listed in `page.groups` as `{visioId, parentId, rootId, depth,
kind, name, members, frame}`. `members` are the Visio IDs of the shapes directly
inside, `parentId` is the enclosing group (null at top level) and `kind` is
`group` or `container`. `frame` is the group's own oriented box in the same
convention as a shape (`x`/`y` top-left of the unrotated box around its world
centre, `w`/`h`, `rot` in degrees), so a rotated group keeps its true frame;
`bounds` is the axis-aligned box of that frame. A group with no usable
`Width`/`Height` falls back to the union of its descendants' boxes with `rot` 0.
Tests check that every member's rotated corners lie inside the group's oriented
frame and bounds. Master-backed groups are drawn as one shape and have no entry.

## An EMF whose bounds reach far outside its frame

`PlayEnhMetaFile` maps the header's frame onto the display rectangle. Some metafiles store bounds that start at the origin,
far outside the frame; showing those bounds shrank the picture into a corner. Bounds that reach more than a tenth of the frame
outside it are ignored (pen overshoot of icon metafiles stays below that). A frame that does not look like a window onto the bounds
(apart from them, or under a quarter of their size) is not trusted either: a damaged header can name any frame.

## EMF pictures

Visio stores pictures from other tools as EMF (`ForeignType='EnhMetaFile'`). The Rust
importer converts them to SVG (`layoutcraft_vsdx::emf`), so the media record becomes
`image/svg+xml` and every renderer draws them as an ordinary image. Consumers get the
renderable bytes from `media_bytes(package, record)`; the package part stays the
original EMF, so patch saves keep it byte-for-byte.

Handled: polygons, polylines, Béziers (16/32-bit), poly-polygons, lines, rectangles,
round rectangles, ellipses, paths (fill, stroke, clip), pens, brushes, world
transforms, window/viewport and fixed map modes, clip rectangles/regions, DC
save/restore and simple text. Skipped, never an error: bitmap records
(`STRETCHDIBITS`/`BITBLT`), EMF+ records, arcs/pies/chords, raster operations, hatch
brushes (drawn solid), palettes. Parsing is bounds-checked and a malformed record is
skipped.

GDI draws a pen thinner than one output pixel exactly one pixel wide, and Visio's
page export shows it: Supermicro's server panels come out dense and near black because
they are built from thousands of 1-unit outlines. The converter reproduces this by
flooring stroke width to one pixel at the picture's display width, which the importer
records on the media record (`displayWidth`, the first shape's width).

`HideText` hides a master-backed group's own label (cached value, even when the
formula reads an action row); nested `Type="Shape"` children are left alone because
Visio still shows the text their parent group carries.

## Turned text in a metafile picture

The baseline offset of an EMF text record belongs to the turned text: the rotation is about the record's reference point (a
vertical label of a rack picture, compared with the rendered page).

## A master of several shapes

Measured in Visio (a hidden instance, a stencil master of four top-level shapes): the drop writes one shape of `Type='Group'`
that names the master and no master shape, as large as the master's shapes together and centred on the drop point, with a member
for each top-level shape (`MasterShape`). The members' place and size are formulas on the group (`Sheet.1!Width*...`). The group
takes nothing from the master's first shape. A master of one shape is dropped as that shape.

## `HideText` on members of a plain group

A nested shape that comes from no master hides its text when its own `HideText` is set; there is nothing it could have
inherited the cell from. Seen on a sample drawing whose groups keep hidden sheet-number labels for debugging.
