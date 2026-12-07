# 55 Open and Repair

Last updated: 2026-12-07

File > Open and Repair... (desktop), the MCP tool `open_and_repair` and the wasm export `vl_open_repaired` repair a damaged package on a copy
and open the copy. The file itself is never changed; the copy has no path, so Save asks where to put it. The code is
`layoutcraft-vsdx/src/repair.rs` and `Engine::open_repaired`; the answer is `{fixed, dropped, remaining}` (what was put right, what could
not be kept, and the package check of docs/53 on the result).

## Evidence (rule 14, 26)

Measured through Visio's automation interface on 2026-12-07, in a hidden instance, on copies of a drawing Visio had saved, each damaged in one way:

| Damage | Visio opens it? | Repair here |
|---|---|---|
| `[Content_Types].xml` missing | no, "corrupt" | rebuilt from part names (types of our own writers) |
| `_rels/.rels` missing | no, "some parts are missing or invalid" | file written again with the relationship to `visio/document.xml` |
| relationship to a part that is not there | yes | relationship taken out |
| Override for a part that is not there | yes | Override taken out |
| page XML that is not well formed | yes, the page is empty | not repaired: nothing is guessed; the check reports it |
| ZIP with a wrong checksum or an entry that cannot be read | not measured | entries read one by one; a wrong checksum is kept and said so |

After repair, Visio opened every repaired copy: the three drawings that had opened before showed the same 17 shapes, the two that had been refused
now open with 17 shapes, and a stencil without content types opens as a stencil.

## What is not repaired

Anything that would mean guessing at drawing content: malformed page XML, missing masters, bad shape data. These stay in `remaining`.
A file in an old format is refused (it is converted when opened normally). A file whose ZIP directory cannot be read gives
"nothing can be recovered".

## Tests

`layoutcraft-vsdx/tests/repair.rs` (each repair on a package our writer made and broke in one way; healthy package untouched; repairing twice
changes nothing), `layoutcraft-engine/tests/open_repaired.rs`, the MCP test, and the app test of the File page and the report window.