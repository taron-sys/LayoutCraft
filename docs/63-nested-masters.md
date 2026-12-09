# How a shape that is an instance of a master is resolved, and what happens inside groups

This note describes the rules the importer (`layoutcraft-vsdx`, `shapes.rs` and `import.rs`) applies. The behaviours were observed on
files the application saves and on its rendered pages (see `docs/14-v1-scope-provenance.md`); the cells named here are the ones in the
published file format.

## 1. One shape, three sources

A shape on a page takes each cell from, in this order:
1. the cell the shape itself carries, when it has a concrete value;
2. otherwise the cell of the master shape it points at (`Master` names the master, `MasterShape` the shape inside it);
3. otherwise the style sheets it names, and then the theme.

Two cases need care:
- A cell whose formula is `Inh` is "inherit", but a concrete cached value next to it wins over the master's value. The exception is
  `ShdwPattern`, where the master's formula wins.
- Colour numbers 100 to 106 are theme variation slots, not fixed colours; they are resolved through the theme in force for the shape.

## 2. Who carries the master reference

`ResolvedShape` records two different things; mixing them up caused a regression while fixing pull request 233.
- `master_id` is set for a shape that is an instance of a master **and** for its members that only inherit that master from their group.
- `master_explicit` is true only when the shape's own record has a `Master` attribute: it is an instance of a master of its own.

Code that asks "is this member a separate instance placed inside the group?" must use `master_explicit`. Code that asks "does this
shape's look come from a master?" uses `master_id`.

## 3. Groups: body, members, and the master's own sub-shapes

`flatten_node` turns a shape tree into the flat list the renderer draws.
- A group may draw a body of its own: its geometry (and its text), behind or in front of the members, by its `DisplayMode` cell
  (0: not drawn, 1: behind, 2 or absent: in front). An instance of a master with geometry always draws that body.
- When the body was drawn, it already contains the master's own sub-shapes, so the members that come from the master
  (`MasterShape` set, no `Master` of their own) are not drawn again.
- A member with its own `Master` is different: it is placed content of the page that happens to sit inside the group. It is flattened
  and drawn, with its own text. Data graphic callouts inside a data-linked seat are of this kind.
- The group's label collects field text from its members (`field_label`). Members with their own `Master` are left out there, because
  they draw their own text.

## 4. A frame is not ink

A group that has no geometry, text, picture or effect only spans its members. The page bounds (the picture of the exported page) ignore
such a frame (`holds_nothing_to_paint` in `layoutcraft-render/src/scene.rs`); a page made of nothing but such frames keeps them so the
picture is not empty.

## Evidence and tests

- `rust/layoutcraft-vsdx/tests/nested_instance_in_group.rs`: a group with a body and an instance of a master of its own; both are drawn.
- `rust/layoutcraft-render/tests/empty_group_frame.rs`: the frame of an empty group does not widen the picture.
- A drawing of a poker room (private fixture, not in this repository) scored 9.99 against the application's own export before and 1.25
  after; no page of the 690-page comparison set changed.
