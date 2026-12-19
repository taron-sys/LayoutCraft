# Keyboard shortcuts and key bindings

The desktop app's keyboard commands. The table is the app's own list (Help > Keyboard shortcuts, `SHORTCUTS` in `rust/layoutcraft-app/src/help.rs`); a test fails when this page and that list drift apart. Where a Visio key exists the app uses it (`43-ui-parity.md` section 4.1 compares them one by one).

## How keys are read

- **Plain letters are never commands.** With one shape selected, typing starts editing its text; that is why flip and turn are Ctrl+H, Ctrl+J, Ctrl+L and Ctrl+R and not the plain letters `H`, `V`, `[` and `]` of the browser shell.
- **Ctrl on Windows and Linux is Cmd on a Mac** in the rows below that name Ctrl.
- **While you edit text, typing is text.** Press F2 or Ctrl+Enter (or Esc, as in Visio) to return to the shape before using a command key.
- **Command search** (Alt+Q) finds any ribbon command by name when you do not know its key, and tolerates a one-letter typo.

## Editing

| Keys | What it does |
|---|---|
| Ctrl+Z | Undo |
| Ctrl+Y or Ctrl+Shift+Z | Redo |
| Ctrl+X / Ctrl+C / Ctrl+V | Cut / copy / paste |
| Ctrl+D | Duplicate |
| Delete or Backspace | Delete the selection |
| F2 or Ctrl+E | Edit the text of the selected shape |
| Type | Add to the text of the one selected shape |
| F2 or Ctrl+Enter while editing | Keep the text and return to the shape |
| Ctrl+S | Save (over the opened file) |
| Ctrl+T | New tab (another drawing in the same window) |
| Ctrl+P | Print |
| Ctrl+B / Ctrl+I / Ctrl+U | Bold / italic / underline |
| Ctrl+Shift+> / Ctrl+Shift+< | Larger / smaller font |
| Ctrl+Shift+L / C / R / J | Align text left / centre / right / justify |

## Shapes

| Keys | What it does |
|---|---|
| Click, Shift+click | Select, add to or remove from the selection |
| Ctrl+click | Add to or remove from the selection; follow a page link on the shape |
| Drag a shape | Move it |
| Shift while dragging | Move straight, across or up and down |
| Drag a corner handle | Resize it |
| Ctrl+A | Select all |
| Tab / Shift+Tab | Next / previous shape (a shape selected on the page) |
| Arrow keys, with Shift | Move the selection a small or a large step |

## Arrange

| Keys | What it does |
|---|---|
| Ctrl+G or Ctrl+Shift+G | Group |
| Ctrl+Shift+U | Ungroup |
| Ctrl+Shift+F / Ctrl+Shift+B | Bring to front / send to back |
| Ctrl+L / Ctrl+R | Turn left / right |
| Ctrl+H / Ctrl+J | Flip horizontally / vertically |

## Tools

| Keys | What it does |
|---|---|
| Ctrl+1 | Pointer tool |
| Ctrl+2 | Text tool (draw a text box) |
| Ctrl+Shift+1 | Connection point tool |
| Ctrl+3 | Connector tool |
| Ctrl+Shift+4 | Text block tool (move the text inside a shape) |
| Ctrl+4 / Ctrl+5 / Ctrl+6 / Ctrl+7 / Ctrl+8 / Ctrl+9 | Draw with the pencil / freeform / line / arc / rectangle / ellipse |
| Enter with a draw tool | Place the chosen shape at the centre of the view (next to the selected shape and connected when one is selected) |
| Ctrl+Shift+Enter | Connect the selected shape to the next shape, or two selected shapes |

## View

| Keys | What it does |
|---|---|
| Ctrl+F | Find text on the page |
| Ctrl+Tab / Ctrl+F6 | Next open tab |
| Ctrl+Shift+Tab | Previous open tab |
| Alt+Q | Search the commands |
| Ctrl+K | Hyperlinks of the selected shape |
| Alt+Left | Back to the page a page link came from |
| F5, Esc | Full screen, and leave it |
| Page Down / Page Up (full screen) | Next / previous page |
| Alt+F9 | Snap and Attach |
| F3 | Style settings of the selected shape, in the inspector |
| F8 | Align buttons for the selected shapes, in the inspector |
| F1 | This list of shortcuts |
| Alt+F6 / Alt+Shift+F6 | Zoom in / out |
| Ctrl+Shift+W | Fit the page to the window |
| Ctrl+Page Down / Ctrl+Page Up | Next / previous page |
| Ctrl+Plus / Ctrl+Minus | Zoom in / out |
| Mouse wheel, with Shift | Scroll up and down, or sideways |
| Ctrl+mouse wheel | Zoom at the pointer |
| Ctrl+Shift+click / right click | Zoom in / out at the pointer |
| Ctrl+Shift+drag | Zoom into the box; with the right button, pan |
| Drag the empty page | Pan the page |

## Changing the keys

The keys are fixed in this version: there is no setting to rebind a command, and no import or export of a key map. What is planned, in order:

1. **A key map as data.** Every command already has a name in the ribbon lists (`rust/layoutcraft-app/src/ribbon.rs`); the keys move from code (`ARRANGE_KEYS` and the tool keys in `main.rs`) into one table of command name to key, so that the help table, this page and the handlers read the same list.
2. **A Keys page in Options**: the list of commands with their keys, a box to press a new key, a warning when the key is taken or is a plain letter (those would take typing away), and a button to restore the defaults.
3. **A key map file** in the user's settings folder that holds only the differences from the defaults, so that a new release can add keys without overwriting a person's own.

Not yet decided: whether to offer a Visio-keys / LayoutCraft-keys switch, and Alt key tips for the ribbon (`43-ui-parity.md` 4.3; the key-tip letters need a public source or letters of our own).

## Keys that Visio has and the desktop app does not

Crop tool (Ctrl+Shift+2), Format Painter (Ctrl+Shift+P), the Text dialog (F11), page setup (Shift+F4) and page reordering (Ctrl+Alt+P), the next drawing (Ctrl+Tab), moving to a task pane (F6), key tips (Alt) and the context menu from the keyboard (Shift+F10). See `43-ui-parity.md` 4.1.
