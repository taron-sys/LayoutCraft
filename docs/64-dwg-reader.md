# Reading DWG files (stages 1 to 3: container, bit-level types, objects)

Visio can embed an AutoCAD drawing in a page and draws it itself. LayoutCraft cannot read DWG yet; this note records the first stage of a
reader, which only *frames* a file. Nothing is drawn from it yet.

## Sources
The public "Open Design Specification for .dwg files" of the Open Design Alliance (chapters 2.6 modular chars, 2.14 checks, 3 R13-R15 file
organisation, 10 class section, 23 object map). Its worked example of an empty R14 file gives the bytes of a file header, which the unit
tests use as a test vector. No other reader's source code was consulted (AGENTS rule 15).

## What `layoutcraft_vsdx::dwg` does
- `read_header`: version (`AC1012`, `AC1014`; later versions are refused with a clear error), preview position, code page, the section
  locators, and the check value of the header (a CRC-16 with the reflected polynomial 0xA001, started at 0 and combined with a constant
  that depends on the number of locators, as the specification lists).
- `header_variables_section`, `class_section`: the data of the two framed sections, after the start and end sentinels and the check value
  (started at 0xC0C1, over the size field and the data) were verified. The data is bit-coded and is read in the next stage.
- `object_map`: the table of every object's handle and file position. Measured on a real R14 drawing (22,284 objects):
  - a block is `size (big-endian, counts its own two bytes) | entries | check value (big-endian)`; the check covers the size and the entries
    and starts at 0xC0C1; a block of size 2 ends the map;
  - **every block starts again from handle 0 and position 0** (the wording of the specification can be read as one running total); with
    that reading all positions lie inside the object data, and each object's own length field leads exactly to the next object's start
    (22,283 of 22,283 neighbours);
  - handle steps are unsigned modular numbers; position steps are signed: a set 0x40 bit in the last byte negates.

## Stage 2: bit-level types and the class section
- `BitReader`: bits most significant first, at any bit position: B, BB, 3B, RC, RS, RL, RD, BS, BL, BLL, BD, DD, 2BD/3BD, MS, handle
  references (code, byte count, bytes) and text (bitshort length, bytes). Each form follows the examples in chapter 2 of the specification,
  and the unit tests run those examples (257, 0, 256, 15, 0 for bitshorts; 4,650,033 for the modular short; handle 5.2.05.E7).
- `classes`: the class table of chapter 10.1 (class number, flag, application, C++ and DXF names, entity or object). Checked on a real
  R14 drawing: all 24 classes read with their expected names (LWPOLYLINE, HATCH, OLE2FRAME and so on). Application names carry literal
  quote characters in some files; they are kept as stored.

## Stage 3: objects and the line, arc and circle entities
- `read_envelope`: the start of any object (chapter 20): length, type, handle, extended-data and graphic skipping, the object-data size in
  bits, reactors, and for entities the mode, linetype and links flags, colour, linetype scale and visibility. The check value of the whole
  object is verified. Entities and table objects differ (`builtin_entity` tells them apart; classes above 500 say it with their class).
- `read_primitive`: LINE, ARC and CIRCLE data (3BD points, BD radius and angles, thickness, extrusion).
- Checked on a real R14 drawing with 22,284 objects: every envelope reads, each object's own handle equals the object map's handle
  (22,284 of 22,284), and for all 21,469 lines, arcs and circles the entity data ends exactly where the envelope says the object data ends
  (a constant 16 bits after the size field). The specification's own LINE, ARC and CIRCLE dumps are test vectors.

## Stage 4: lightweight polylines
- `read_light_polyline` (chapter 20.4.85, R13/R14 form): flag, optional width/elevation/thickness/normal, point count, optional bulge and
  width counts, 2RD points, bulges. Its object type is the number of the class named LWPOLYLINE in the class table.
- Checked on the real R14 drawing: all 776 polylines (3,119 points) end exactly at the envelope's data size.

## Stage 5: layers and handle references
- `read_layer` (chapter 20.4.54, R13/R14): name, frozen, locked, colour index. The "on" bit is not used: it reads false in a real file whose layer
  is shown, and the specification says the sign of the colour carries the state.
- `absolute_handle` (chapter 2.13) and `entity_layer`: the handle stream of an R14 entity starts at the end of the object data and holds
  the owner (only in mode 0), the reactors, the extension dictionary (a null handle when absent), then the layer. Checked on the real drawing:
  all 22,245 entities resolve to a layer that is in the layer table.
- The specification's own DEFPOINTS layer dump is a test vector.

## What is not done
Layers and colours, the other entities (polylines, text, hatches, block inserts), header variables, a picture of the drawing, R2000 and later (other layouts, compression, encryption), anything drawn.
