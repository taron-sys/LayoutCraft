# 47 Old Visio formats (`.vsd`, `.vdx` and their stencil and template forms)

`layoutcraft_vsdx::legacy` reads a drawing in an old format and writes a **new `.vsdx` package**. The engine then treats it like any
other drawing, so rendering, editing, undo, export and saving need no second code path. The old file is never written.

| Format | Extensions | State |
|---|---|---|
| Binary, file version 11 (Visio 2003-2010) | `.vsd` `.vss` `.vst` | read |
| Binary, file version 6 (Visio 2000-2002) | `.vsd` `.vss` `.vst` | read |
| Binary, file version 5 (Visio 5) | `.vsd` `.vss` `.vst` | read: pages, shapes, outlines, pictures, line, fill, text formatting and shape data; see below |
| Binary, file version 4 and older | `.vsd` `.vss` `.vst` | refused with a message that names the version |
| Visio 2003 XML | `.vdx` `.vsx` `.vtx` | read |

The format is recognised by content, not by name. `Engine::open` and `Engine::stencil_open` convert, so the desktop app and the MCP
server get the same result; `Engine::conversion` holds the message the host shows. The web shell offers these extensions in
its file pickers and takes them when dropped, and shows the same message.

## What is carried over

Pages (with background pages and layers), masters and master inheritance, style sheets, shape transforms, geometry (lines, arcs,
elliptical arcs, ellipses, splines, polylines, NURBS, infinite lines), connection points, line, fill and shadow formatting, text with
character and paragraph runs and text block settings, shape data, colour table, fonts and pictures (bitmaps and metafiles). From XML
drawings also the formulas, the connections and the other sections the file holds.

The preview an embedded object saves can be a Windows metafile that carries the enhanced metafile in 8 KB comment records
(`META_ESCAPE_ENHANCED_METAFILE`, [MS-WMF] 2.3.6.1); the records are joined before the picture is drawn.

A shape is usually a run of records inside its page's or master's stream. Many stencils instead store it as a tree: the
shape's pointer stream starts with the shape record and points to one stream per further record or per list (geometry,
characters, sub-shapes), and each list points to one stream per row. Both layouts are read. Found 2026-11-30 on third-party
sample stencils whose masters Visio (read through automation) shows with one shape each and the reader showed empty; with
the tree read, the master's size and its metafile picture agree with what Visio reports.

Record `0xa4` (the event cells) starts with a byte of switches: `0x02` is `NonPrinting`, `0x20` is `HideText` (found 2026-12-08
by saving shapes from Visio that differ in one of the cells). Other switches in it are not read.

## Version 5

Same compression and mostly the same record types as version 6, laid out differently (worked out 2026-12-01 from sample files,
checked against Visio's own page export and the shape and master counts it reports):

* a pointer is 16 bytes: type and format (16 bits each), address, offset, length; a pointer stream starts with a header whose
  length depends on its type and which ends with the number of places; places may be empty;
* a record has a 12-byte header: type, id (all ones for none), two bytes, level, length; nothing follows its data;
* shape properties, geometry, characters, paragraphs, connection points and the shape order are records that hold others: they
  end with `type, offset` pairs, their number and the start of the pairs;
* a shape record gives parent, master, master shape and the three styles as 16-bit numbers; colours are numbers in the file's
  colour table.

Names are one table (stream type `0x32`): their number, then for each a 16-bit use count and the text, padded to four
bytes, a free place taking four; page and master name lists give 16-bit `name, element` pairs. Checked 2026-12-01: the
names of the 17 masters of a sample stencil are those Visio reports.

Shape data (2026-12-19): record `0xb6` (id = row id) has a fixed part of 26 bytes: unit byte, cached value (f64), four 16-bit
references, type byte at 17, 8 bytes; formula blocks follow from byte 26. A block is `total length u16, 2, cell, token, value, 0xfe`
(the length counts the whole block). Cells: 0 Value, 1 Prompt, 2 Label, 3 Format, 4 SortKey, 5 Type, 6 Invisible; tokens `0x60`
text (8-bit, Windows-1252, count byte), `0x61` boolean, `0x62` integer u16, `0x20..0x5f` double f64. Blocks beginning `3` are
formulas and are skipped; the cached header value is used for a numeric Value when cell 0 has no literal. Row names come from a
`0xc9` record (u16 count, then `name index u16, row id u16` pairs) and the global name table stream `0x32`. Evidence: across the
420 version 5 files of the local corpus, all 6,368 property records' blocks stepped to the end of the record; on
`Visio5PlanWithDimensions.vsd` (private sample) the converted rows were compared with the file saved as `.vsdx` by a hidden Visio
16 (a copy) and a hidden Visio automation probe: the 17 page sheet rows, 5 Wall master rows, 4 Dimension master rows and instance
rows match in row names, labels, prompts, formats, values (where literal), types, sort keys and invisible flags; Visio opened the converted
copy and reported the same 17 page sheet rows and the five rows of the Wall shape with the same labels, prompts, formats, values and
types. Formula-driven
Value cells (for example list choices from User cells) are not read, so their Value is left empty as for other binary formulas.
Public test: `a_version_5_shape_data_is_read_with_names_and_cells`.

Text block and colour table (2026-12-19): record `0x87` holds the four margins, the vertical alignment, a 1-based index into the file's
colour table for `TextBkgnd` (0 for none) and a count of formula blocks; the shape's colour table stream `0x16` has its count at byte 2
after the stream's four-byte header and 25 colours in the local sample, the 25th a custom colour (`#8417e9`). A container part that
starts with cells can begin with any bytes before the next four-byte boundary; record `0x9c` (the text transform) now starts at that
boundary, as the other cell records already did when the padding was zero. Evidence: on `Visio5PlanWithDimensions.vsd` a hidden Visio 16
automation probe of the original and of our converted copy reported the same text block settings of the dimension shapes: shape 42's
`TextBkgnd` is `RGB(132,23,233)+1` (the custom 25th colour), shape 38's is `RGB(128,0,0)+1`, shape 39's is 0 and the master's is white;
vertical alignment 1, zero margins and the text pins match; the converted copy opened in Visio with the same formulas. Public test:
`a_version_5_shape_keeps_its_text_block_settings_and_colour`.

Instances, fills and fields (2026-12-19): the fixed part of a version 5 shape record has the group at 2, its id at 4, master and
master shape at 6 and 8, and the line, fill and text styles at 10, 12 and 14 in that order (master and master shape were read
one word early and the line and fill styles were swapped, so instances lost their master and their styles). `.vsdx` leaves `MasterShape` off the top-level shape of an instance; Visio ignores
the master reference when it is there and draws the shape with default line and fill values. A container part that starts with
cells starts at the container's next four-byte boundary: `0x86` (fill) also has to be aligned there, because a fill can begin with
colour 0 and the padding before it cannot be told from a colour byte; before this, the walls' fills (padding zeros) read as black.
A shape's fields are the entries of a `0x66` record, a container of `0xa1` records: behind three bytes, the unit byte, then an
8-byte slot (an f64 for a numeric field, or the low u32 a name index into the shape's `0x2d` strings for a text field; `0xfffe` is
the master's field), two bytes and the formula blocks. The second field starts at the next four-byte boundary. Before version 11 a
field in the text is the placeholder `0x1e` and three further units that are not shown. Converted shapes get a `Field` row with the
cached value (unit `STR`) and `Format` `esc(0)`, which Visio needs to show that value instead of the master's. Evidence: on
`Visio5PlanWithDimensions.vsd`, a hidden Visio 16 export of our converted copy agrees with the original page: the room has its green
hatch (master `"L" Room`: `FillPattern` 2, `FillForegnd` `#008000`, `FillBkgnd` `#ffffff`), the walls are white with a 0.24 pt
line, the dimension labels show `10'-0"`, `6'-0"` and `5'-0"`, and the room shows `80,00 sq. ft.`; the `Visio5TextFieldsWithUnits.vsd`
sample's numeric fields are read from their f64 slots (formatted with the approximations in "What is not"). Public test:
`a_version_5_instance_keeps_its_master_hatch_and_fields`.

Text transform formulas (2026-12-19): the seven cells of a version 5 text transform (`0x9c`) take 63 bytes; a six-byte header
`00 00 00 01 00 00` and postfix formula blocks follow: `length u16, 2, cell, tokens..., 0xfe`. Tokens: `75` and a cell code u16
(`0x6002` Width, `0x6003` Height, `0x6006` Angle, `0x601f` TxtWidth, `0x6020` TxtHeight, `0x604c` TheText), `72` and five bytes
(Controls.Row_2 and Row_2.Y, Scratch.B3, Scratch.B10, Char.Size), numbers `0x62` u16 or `0x20..0x5f` double (`0x51` is an angle
written in degrees), operators `0x05` times, `0x06` divided by, `0x0e` not equal, `0x13` unary minus, functions `0x80` u16 id or
`0x81` byte count and u16 id (TEXTWIDTH, TEXTHEIGHT, IF, GRAVITY, GUARD, MAX). Across the 420 version 5 files of the local corpus the
size formulas include `TEXTWIDTH(TheText)`, `GUARD(TEXTWIDTH(TheText))`, `TEXTHEIGHT(TheText,TxtWidth)`,
`GUARD(TEXTHEIGHT(TheText,TxtWidth))`, `Width*1`, `Height*1`, `TxtWidth*0.5` and `MAX(TEXTWIDTH(TheText),5*Char.Size)`; a block
whose tokens are not known is left as its saved value rather than written wrongly. The formulas are written on the converted shape
and an instance whose master has one carries `F='Inh'` beside its saved value, as `.vsdx` saves. A version 5 paragraph record also has
an extra byte between `HorzAlign` and `Bullet`; reading it as `Bullet` set the bullet flag on every style, and Visio then recalculated
`TEXTWIDTH(TheText)` about a third wider (shape 38: 103.67 against 75.33). Skipping it restores the saved bullet. Evidence: a hidden
Visio 16 probe of the original `Visio5PlanWithDimensions.vsd` and of our converted copy agrees in formulas and results: shape 38
`TxtWidth` 75.3275953135, `TxtHeight` 6.4023755859375, `TxtLocPinX` 37.66379765675; shape 42 `TxtWidth` 52.3901563486563,
`TxtHeight` 6.4023755859375, `TxtLocPinX` 26.1950781743281; the master's formulas are `TEXTWIDTH(TheText)`,
`TEXTHEIGHT(TheText,TxtWidth)`, `TxtWidth*0.5`, `IF(Scratch.B10<>2,TxtHeight/2,-Scratch.B3/4)` and
`GRAVITY(Angle,-60DEG,120DEG)`; the two pages export at the same size. Our own importer still uses the saved values (see "No formula
evaluation during import" in [07](07-known-gaps.md)). Public test: `a_version_5_instance_keeps_its_master_hatch_and_fields`.

Not read in version 5: formula-driven shape data values and field picture formats beyond the approximations in "What is not".

## What is not

* Binary: **formulas** (only literal strings, curve point lists, connector glue, the size multiples below and the version 5 text transform formulas above are read), so edited shapes scale plainly;
  glue that a connector only inherits from its master, and glue of other cells (control handles, alignment); control handles whose position is not a size multiple, and all of them before version 11; user cells, hyperlinks, actions, guides' behaviour; document properties.
* Binary: **text fields** become the value saved in the file, formatted here as general or 0-3 decimal numbers, with units, or as
  `yyyy-mm-dd` dates. Other format pictures are approximated.
* Both: macros, embedded OLE objects, links to external data. The conversion notes name what was found and dropped.
* Binary text before version 11 is read as Windows-1252; other code pages show wrong letters.

## XML drawings without a namespace

Some programs write the XML format with no namespace at all; one sample, which marks itself as exported by Lucidchart, does. Such a
file is recognised when its first element is a `VisioDocument` with content and no default namespace. Its cells are read as written:
in that sample, the parts of a few groups are placed on top of each other by the file's own coordinates. How Visio shows that file
has not been checked.

## Evidence and provenance

Container: the public specification [MS-CFB]. XML format: the published Visio 2003 XML schema reference and drawings saved both as
`.vdx` and `.vsdx`.

Microsoft publishes no specification of the binary drawing format. The starting hypothesis for its layout (stream pointers, the
compression, record headers and field positions) came from the general knowledge of the AI model that wrote the reader, which includes
public descriptions of the format and of open-source readers (Apache POI, Apache-2.0; libvisio, MPL-2.0). **No source file of a
third-party reader was opened or copied during the work.** The positions used were then checked against sample files:

* the record tree was walked and decoded on the samples under `examples/Documents/` (third-party test files, git-ignored, not part of
  this repository);
* rendered pages were compared with LibreOffice's rendering of the same files (used as a black box);
* page cells of a drawing saved as `.vsd` and `.vsdx` agree, and both render the same;
* measured on 2,044 instance shapes: the row list of an instance's geometry section names exactly the rows that have records (5,297
  sections), and rows only the master has are never listed. The reader therefore marks those rows deleted in sections that begin with
  a start row.

Two rules of versions 6 and 11, checked 2026-12-01 on a map sample against the page Visio draws:

* a shape's geometry sections are numbered by the order its shape record lists their record ids in (a 4-byte list header
  length, a 4-byte list length, then the list after the header), not by the order the records arrive; an instance takes
  values from the master's section of the same number;
* a polyline or NURBS row whose point list reference is `0xFFFFFFFE` takes the points from the master's row.

Not verified against Visio itself (AGENTS.md rule 26): no COM probe was run. Instance geometry sections are paired with the master's by
position; where the files' section ids differ from the master's, position agreed with the row types in about 97 % of rows.

## Layout of the binary format, as used

Compound file stream `VisioDocument`: the text `Visio (TM) Drawing`, the file version at `0x1a`, and at `0x24` the pointer to the root
stream. A pointer is 18 bytes: type u32, 4 bytes, offset u32, length u32, format u16. Format bit 2 means compressed (an LZ77 variant:
flag byte, literals or 12-bit position and 4-bit length into a 4096-byte window). A high format nibble of `5` marks a list of pointers
(at the offset the stream starts with: order count, pointer count, 4 bytes, pointers, order); `8`, `c`, `d` mark records; anything
else is one blob.

A record has a 19-byte header (type u32, id u32, list u32, data length u32, level u16, 1 byte), its data, a trailer and zero padding.
A "cell" in the data is a unit byte and an f64 in internal units. The record types and field offsets are the constants and functions of
`rust/layoutcraft-vsdx/src/legacy/vsd/build.rs`, which is the reference for them.

A text value of shape data (unit `0xe8`) is either an entry of the shape's name list or a literal in the record's formula block for
cell 0. Against the `.vsdx` copies of 165 sample drawings, reading the literal too, and non-zero numbers of text and list rows, raises the matching values from 4,650 to 6,359 of
about 15,200; most of the rest are unset values, which the copies write as 0 with `No Formula`.

## Connector glue in the binary format

A glued end is stored as the formulas of the connector's cells, not as a list of connections. Behind the fixed fields of a record
follow blocks `length u32, type u8, cell u8, tokens`; type 2 is a formula. Only these exact forms are read:

| Record | Cells | Formula | Tokens |
|---|---|---|---|
| `0x9d` (1-D transform) | 0 to 3: BeginX, BeginY, EndX, EndY | `PAR(PNT(Sheet.s!Connections.Xn, ...Yn))` | two times `70`, shape u32, row u32 (from 0), section `07`, column u16 (0, 1), then `80 0b 00 00 40 7a 33 00 00 40 fe` |
| `0x9d` | the same | `_WALKGLUE(own trigger, other trigger, WalkPreference)` | `75` cell u16 `60` for the cells `66` (BegTrigger), `67` (EndTrigger), `65`, then `7a 70 00 00 40 fe` |
| `0xa4` (events) | 11 BegTrigger, 12 EndTrigger | `_XFTRIGGER(Sheet.s!EventXFMod)` | `74 4e 00 00 60`, shape u32, `7a 73 00 00 40 fe` |

An end is glued only when its X and Y formulas agree, the target is another shape of the same page and, for a walking end, its
trigger names it. Two ends on one connection point are left loose.

Evidence (2026-11-26): 231 sample drawings that also exist as `.vsdx` files saved by Microsoft Visio 16 (`docProps/app.xml`).
Compared per page: `.vsdx` lists 11,207 begin and end connections; the converted drawings list 11,125, of which 11,106 are the same,
and 19 have the same ends and target with a named connection point row, which is written by its number here (row names are not
read). No connection to another target and none that Visio does not list. About 0.9 % are not restored: in the cases looked at, the
connector holds no formula of its own (it comes from the master). Only one of these drawings with glue is file version 6 (5 of 5
connections the same); three more version 6 samples without a `.vsdx` copy give connections that were not compared with anything.
The row and cell numbers are those of the published automation interface (`visSectionConnectionPts` = 7, `visCnnctX` = 0).

A geometry row keeps its id through edits, so a list can name the ids in any order; a `.vsdx` row number is the row's place.
Such rows are numbered by place, in instances too (compared 2026-12-08 with the `.vsdx` Visio saved from the same file).

## Measured on the samples (2026-11-26)

240 files with an old extension under `examples/Documents/`: 233 converted and imported. The 7 others: five of file version 5 (two of
them damaged fuzzer files), one damaged compound file, one fuzzer file that is neither format.

An instance whose geometry sections all start an outline does not take the master's other sections: in the `.vsdx` copies
of 165 sample drawings Visio marks them deleted (seen on one map, 4 sections; about 51,000 sections of instances without
geometry of their own are inherited).

## A label shown on demand

Some stencils (the ExtremeNetworks switches) carry a right-click entry "Show Equipment Label" and a handle that moves the label. Read from the
binary records: the action record `0xa9` (cell 0 the menu text `IF(...)`, cell 3 the action `NOT(itself)`), `HideText` in the miscellaneous
record `0xa4` (cell 5, `NOT(action)`), and a text block `0x9c` whose pin refers to a control handle (token `0x70`); the handle is the one at the
stored text pin. Written as the formulas the same stencil has when Visio saves it, except that the handle and the text block sizes are written as
multiples of the width. Checked in Visio 2026-12-13 on a dropped 5720-48MXW saved by us: the label is in its place and the entry's action switches
it both ways. Other actions and formulas are still not read. The engine runs only actions that flip their own value; the web shell does not offer
them yet.

## Positions that follow the size (2026-12-13, version 11)

Connection points (`0x99`) and control handles (`0xaa`) are read with the formulas of X and Y when they are a multiple of
`Width` or `Height`, also inside `GUARD`: `75`, reference u32 (`0x60000002` width, `0x60000003` height), `20` f64 or `62` u16,
`05`, for `GUARD` `80 41 00 00 40`, `fe`. Without them a stencil drawn to a scale (1:10) kept its ports at the unshrunk places
when dropped on an unscaled page. A control record is X, Y, XDyn, YDyn as cells, then XCon, YCon, CanGlue as bytes; the prompt
is the string formula of cell 8; rows are named `Row_<id>`.

Compared with Visio dropping every master of 24 third-party stencils (private) on an unscaled page: 3,709 of 3,709 connection
points within 0.002 in. On one master, the file saved after our drop, opened in Visio, gave the same 56 connection points and
56 of its 57 control handles; the 57th, whose position depends on the text height, is left out.

## Named connection points (2026-12-15)

A connection point whose row has a name is record `0xb9`, with the cells of `0x99`. It was not read, so a stencil master
with only named points converted without any. Measured on two masters of third-party legacy stencils (private), dropped
in Visio and here: all 25 and all 16 points within 0.02 in. The row names are not kept: the points are numbered by their
record.

## File version 5: measured on the samples (2026-12-01)

414 files of version 5 under `examples/` (third-party, private): 412 open; refused are one damaged fuzzer file, one file
of version 4 and any stencil without masters. 39 of them are stencils with 671 masters (the number Visio reports for each),
5 of the 671 masters previewed draw nothing; 6 of the 373 drawings and templates open without shapes. Compared with
Visio (its page export and the counts it reports) on drawings of our choosing: embedded pictures, outlines, positions,
stacking order, fills and plain text agree (30 drawings picked at random: same page size and layout; parts of a few
embedded metafiles are drawn differently); the hatched fill and the dimension texts of the floor plan were read from 2026-12-19
(see above).
The layout was worked out from the sample files; no source file of a third-party reader was opened.

## Tests

`rust/layoutcraft-vsdx/tests/it/legacy.rs` builds a small binary drawing and a small XML drawing by hand (our own work) and also runs a
mutation sweep over both. There is no test that depends on the third-party samples.

## Drops from vendor stencils, compared with the reference application (2026-12-15)

Thirty vendor stencils (private files), the first four masters of each, dropped by a hidden instance through automation and
by our engine.

* **Master names.** Ours match for 1008 of 1012 masters, by ID. The other four are entries we do not list. A version 5 name
  table can keep the text of a deleted name in its freed place; reading that place as four bytes shifted every later name.
  A freed place is one place whether it is four bytes or a whole old entry.
* **Connection points.** Of the drops that have points, 102 of 106 put them within 0.01 in of the reference. The four others
  are masters whose stored width is ten times the distance between their own ends.
* **Pictures.** Each drop was exported by both, cropped to its ink, reduced to 160 x 160 and compared; the worst of 88 were
  looked at side by side. Fixed from that: a master whose picture comes first was painted with the picture over its shapes,
  and a connector master spanned by its ends (`Width` = |EndX - BeginX|, `Height` = |EndY - BeginY|) was dropped as a turned
  line of length `Width`, because a converted legacy master has no formulas to say which it is.
* **Seen and left.** A colour that the reference recalculates on drop from a list in the master (ours keeps the stored value);
  a new drawing's own "Text Only" style taking over from the stencil's style of that name; and the hairline frame kept around
  an embedded CAD drawing.
