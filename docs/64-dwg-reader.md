# Reading DWG files (stages 1 and 2: the R13/R14 container and the bit-level types)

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

## What is not done
Header variables and entities (stage 3 onwards), R2000 and later (other layouts, compression, encryption), anything drawn.
