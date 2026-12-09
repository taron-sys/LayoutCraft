# 47 Old Visio formats (`.vsd`, `.vdx` and their stencil and template forms)

`layoutcraft_vsdx::legacy` reads a drawing in an old format and writes a **new `.vsdx` package**. The engine then treats it like any
other drawing, so rendering, editing, undo, export and saving need no second code path. The old file is never written.

| Format | Extensions | State |
|---|---|---|
| Binary, file version 11 (Visio 2003-2010) | `.vsd` `.vss` `.vst` | read |
| Binary, file version 6 (Visio 2000-2002) | `.vsd` `.vss` `.vst` | read |
| Binary, file version 5 (Visio 5) | `.vsd` `.vss` `.vst` | read: pages, shapes, outlines, pictures, line, fill and text formatting; see below |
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

Not read in version 5: shape data and some text block settings of floor plan dimension shapes.

## What is not

* Binary: **formulas** (only literal strings, curve point lists and connector glue are read), so edited shapes scale plainly;
  glue that a connector only inherits from its master, and glue of other cells (control handles, alignment); user cells, hyperlinks, controls, actions, guides' behaviour; document properties.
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

## File version 5: measured on the samples (2026-12-01)

414 files of version 5 under `examples/` (third-party, private): 412 open; refused are one damaged fuzzer file, one file
of version 4 and any stencil without masters. 39 of them are stencils with 671 masters (the number Visio reports for each),
5 of the 671 masters previewed draw nothing; 6 of the 373 drawings and templates open without shapes. Compared with
Visio (its page export and the counts it reports) on drawings of our choosing: embedded pictures, outlines, positions,
stacking order, fills and plain text agree (30 drawings picked at random: same page size and layout; parts of a few
embedded metafiles are drawn differently); hatched fills and the texts of dimension shapes on a floor plan do not yet.
The layout was worked out from the sample files; no source file of a third-party reader was opened.

## Tests

`rust/layoutcraft-vsdx/tests/it/legacy.rs` builds a small binary drawing and a small XML drawing by hand (our own work) and also runs a
mutation sweep over both. There is no test that depends on the third-party samples.
