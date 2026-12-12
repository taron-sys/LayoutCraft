# 45 Containers: what was measured

Measured 2026-11-27 on a maintainer's machine through Visio's published automation interface (version 16.0, a hidden instance
of its own, nothing kept): containers dropped from the built-in container stencil around plain rectangles drawn for the
purpose. Only cell values and formulas read through that interface are recorded here. How files are read is in
[04](04-visio-import.md).

## What marks a container

A dropped container states `User.msvStructureType = "Container"` and `User.msvShapeCategories = "ContainerStyleDefaults"`,
and its settings in `User.msvSDContainer*` cells: margin (3 mm times the drop scale), resize (1, "as needed", on the one
dropped), locked (`FALSE`), and others for its look.

## Membership

Membership is in the `Relationships` cell of both ends:

| Shape | Formula |
| --- | --- |
| container | `SUM(DEPENDSON(1,<member>,<member>))`, the newest member first |
| member | `SUM(DEPENDSON(4,<container>))` |

A shape that lost its last container, or a container that lost its last member, keeps an empty term (`DEPENDSON(4)`,
`DEPENDSON(1)`). A shape that never belonged to one has no such formula.

| Operation (through automation) | Seen |
| --- | --- |
| Drop a container around two selected shapes | both become members; the container encloses them |
| Add an outside shape as a member, "expand as needed" | both cells updated; the container grows to enclose it |
| Remove that member | both cells updated; the size stays |
| Fit to contents | the container shrinks around its members |
| Delete a member | the container's term no longer names it |
| A member's position changed so that it sticks out (cell write; container set to resize as needed) | it is no longer a member; the container does not grow |
| Duplicate the container (shape or selection) | the members are duplicated with it; the copy and its members name each other; the originals are unchanged |
| Delete the container as a selection | its members are deleted with it |
| Delete the container as a single shape | the members stay, with `DEPENDSON(4)` |
| Disband | the container goes; the members stay, with `DEPENDSON(4)` |
| Container dropped around a container | the outer one lists the inner container and the inner one's members; each of those members names both (outer first) |

## What LayoutCraft does with it

A move (one shape or several) that takes a shape wholly into a container adds it, and one that takes a member from inside
to not wholly inside removes it, as part of the same undo step; locked containers are left alone. When the container is
set to resize as needed (`msvSDContainerResize`), a new member also makes the container grow: it takes the room its
margin and heading need for all its members and never gives any back, in the same undo step as the move. Not done: lists. The desktop app frames the container a drag would add to and says so in the
status bar. A container's right-click menu offers Select contents, Fit to contents, Container settings... and Disband
container (the container goes, its contents stay and stop being members). Fit to contents puts the frame round its
members: the container's own margin on every side, and the heading member's height on the side its edge names; the
members stay where they are, and the fit is one undo step. Container settings... shows the margin it leaves and whether
it grows as needed (`msvSDContainerResize`), each change one undo step, and a Styles... button for the drawing's styles.

Insert > Container puts a new container, in LayoutCraft's own plain look, behind the selected shapes: a margin of 3 mm, a
heading above (see Heading room below), `msvStructureType`, the margin, resize and lock cells, and membership on both ends. Reading it back in
LayoutCraft is tested. A container's right-click menu also locks and unlocks its membership (`msvSDContainerLocked`).

Checked by hand in Visio on 2026-11-29 by a maintainer, with a drawing LayoutCraft made (a container holding two of three
rectangles), all as expected:

| In the application | Seen |
| --- | --- |
| Open the file | no error or repair message |
| Select the container | the container tools tab appears in the ribbon |
| Drag the container | its two members move with it, the third shape stays |
| Select Contents from the container's menu | the two members only are selected |
| Drag the third shape in, then move the container | it moves along |
| Drag a member out, then move the container | it stays behind |

Not covered by this check: locking, disbanding, saving from Visio and reading the result back. Those were measured the
same day through the automation interface on a copy of that drawing:

| Operation | Seen |
| --- | --- |
| Read the written file | one container, both members, margin 0.1181 in (3 mm), unlocked, resize "as needed"; the third shape outside |
| Lock and unlock | the lock setting changes; membership unchanged |
| Fit to contents | the container becomes its members' box plus the margin on every side: the room LayoutCraft leaves above for the heading goes |
| Save in Visio, open in LayoutCraft | no notice; same shapes and members, unlocked; moving the container moves its members |
| Disband | the container goes; the members stay, with `DEPENDSON(4)` |

That showed a fault: after fitting, the heading had no room of its own.

### Heading room

Measured the same day (cell values through the automation interface, containers dropped from the built-in stencil and
copies of ours):

- Visio's container is a group; one member states `User.msvStructureType = "Heading"` and
  `User.msvSDContainerHeadingEdge`, the edge of the heading that faces the contents (`"Bottom"` for a heading at the top).
- Fit to contents keeps room equal to that member's height. With the heading style 0 or an empty edge cell it keeps none.
- Naming the wrong edge (`"Top"` for a heading at the top) made Fit to contents not return.

LayoutCraft therefore writes the container as a group with one such member, 0.3 in high along the top, with neither
geometry nor text (the title stays the container's own text). Resizing a container in LayoutCraft keeps the member's
height and its place at the top. Checked in Visio on a drawing written this way: it reads one container with both
members, and lock, fit to contents (the size stays, room included), save and disband work.

## Not established

- Moving through automation: moving a selection that holds only the container (a page selection or the window's selection) did **not** move the
  members through automation, and they stopped being members. Selecting container and members together moved all and kept the
  membership. Dragging a container in the application is documented to take its contents along (source S20 of
  [43](43-ui-parity.md)), and the hand check above showed that; automation did not.
- Automation moves added no member, unlike dragging in the application.
- Copy and paste: pasting after copying a selection of only the container through automation gave one shape whose term held
  unresolved references. What the application's own copy does was not measured.
- Lists, swimlanes and callouts.
