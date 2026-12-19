# 69. Accessibility review of the desktop app

Written 2026-12-16 (todo T2-09). What was checked, what was found, what was fixed and what is filed. A review by tests and by reading the code, not by a person using a screen reader: that still has to be done (the last rows say so).

| Area | How checked | Result |
|---|---|---|
| Names of controls | New test `every_control_of_the_main_screens_has_a_name_for_assistive_technology`: runs the app on a drawing in four states (start, inspector open, Shape Fields window open, New from template window open), reads the accessibility tree and lists every button, check box, text field, combo box, slider, tab, menu item and link without a name | Found 5 controls without one: the shape search field and the layer name field (a hint text is not a name), the icon-only ribbon buttons, and the two fields of the New from template window (our own, one day old). All fixed: each now carries a name; the test fails if one is added without |
| Contrast of text and icons | Existing tests in `appearance.rs` (text on panels and fills 4.5:1, icons 3:1, light and dark) | Covered for the palette; text drawn by the page itself (the drawing's colours) is the user's own and is not checked |
| Tab and Shift+Tab between shapes, Enter | `take_shape_tab`, `next_in_cycle` and their tests, `docs/67` | Works: Tab selects the next shape, Shift+Tab the previous, F2 edits its text |
| Keyboard-only path: save, edit text | `docs/67`, Ctrl+S, F2 | Works |
| Keyboard-only path: create a shape, connect two shapes | Reading `docs/67` and the draw and connector tools | **Gap, filed (#327).** Draw tools (Ctrl+4..9) and the connector tool (Ctrl+3) need a pointer drag |
| Shapes on the page for a screen reader | Automated test `shapes_of_the_page_are_in_the_accessibility_tree_with_text_and_selection` over the accesskit tree | **Partly fixed (#328).** Shapes and connectors are published as nodes beside the page picture (text or alt text, bounds, selected state, connector named from its ends); Tab selection updates the selected state. Real screen reader reading (Narrator/NVDA) is still unverified |
| Focus visible | Not examined | Unverified: the toolkit draws a focus outline on its own controls; the canvas and the shape selection by Tab show the selection handles. Not measured |
| Colour as the only signal | Not examined beyond the existing rule in `AGENTS.md` | Unverified: toggles show a box (`ribbon::is_check`), the Draw tools show their state to assistive technology |
| Dialogs (File page, Options, Print Preview, export, Check a file, Open and Repair, Link to page, menus and ribbon popups) | Extended 2026-12-19: the control-name test now opens the File page, Options, Print Preview, Export, Check a file, Open and Repair (with synthetic reports) and Link to page windows as well | Every control in those windows has a name; menus and ribbon popups are still not reached by the test |
| Real screen reader (Narrator, NVDA) | Not done | Open: the tree is checked, how it reads is not |

How to extend: add a state to the test (open the window, call `look`). A control that cannot have a visible label gets its name with `ctx.accesskit_node_builder(response.id, |node| node.set_label(...))`; one with a visible label next to it with `.labelled_by(label.id)`.
