# Rounded corners against VS Code 1.147.0

Fixture `port/fixtures/ui-pair/corners/workbench.json` (dark, `FILE=src/main.ts`), 2x. Each corner is a 24x24 device px
crop that starts 2 px outside the box's outer edges. Port and reference crops are aligned on each app's own corner, so a
layout offset of the whole box does not count. AE: pixels whose RGB differs in any channel. Max: the largest channel
difference. Reference noise: the same crop in two reference runs (different runs and lanes, the hover, caret and list
states differ between runs).

Before: the binary before these fixes (runs b1, b2; sliders run b3). After: `port-corners` with the workbench fixes
(run a2, gui-vm1). Vendored GPUI: `port-corners` at c06e08aa0c0, GPUI from `native/vendor/wu` (run a14). Sum over all
72 corners: AE 9088 after, 8923 vendored; max 1839 and 1872.

Causes:
- **G**: GPUI paints a rounded box differently from Chromium. The `corner_lab` test measures this
  (`port/tools/corner-lab`, `port/fixtures/corners/lab.json`, `cargo test -p app corner_lab`, fails past 32 levels).
  The vendored GPUI now follows Chromium's rules (`port/notes.md`, Rounded corners): the background shrinks behind an
  opaque border, painted values round .5 device px up, elliptical inner edges use Skia's implicit function,
  translucent and uneven borders take 4x MSAA inner coverage, translucent fills quantize to 8-bit premultiplied.
  Left, in the lab: one-sided borders (up to 17 levels on a few arc pixels, the tab strip's connected tabs),
  translucent borders (up to 8), white-on-black arcs near 45 degrees (up to 14), box shadows (1). In the fixture these
  show as a few pixels moving by 1 to 5 levels: sidebar-tr, tab-tr, paletteinput-br, searchinput-br and the hover
  corners got a few levels worse, cc, find, suggest and palette-br better; the 8x crops (z3.sh) look the same.
- **C**: the crop differs for a reason other than the corner (color, state, text, caret, layout).

| corner | before AE / max | after AE / max | vendored GPUI AE / max | reference noise AE / max | cause |
|---|---|---|---|---|---|
| sidebar-tl | 86 / 2 | 86 / 2 | 86 / 3 | 0 / 0 | G |
| sidebar-tr | 6 / 1 | 6 / 1 | 16 / 3 | 0 / 0 | G |
| sidebar-bl | 2 / 1 | 2 / 1 | 2 / 1 | 0 / 0 | G |
| sidebar-br | 37 / 4 | 37 / 4 | 39 / 7 | 0 / 0 | G |
| editor-tl | 66 / 19 | 56 / 6 | 56 / 6 | 0 / 0 | fixed: tab strip and first tab clipped to the part content's 8px corners; rest G |
| editor-tr | 68 / 19 | 39 / 5 | 39 / 3 | 0 / 0 | fixed: tab strip and first tab clipped to the part content's 8px corners; rest G |
| editor-bl | 41 / 5 | 41 / 5 | 41 / 3 | 0 / 0 | G |
| editor-br | 53 / 7 | 53 / 7 | 53 / 7 | 0 / 0 | G |
| tab-tr | 13 / 6 | 13 / 6 | 24 / 6 | 0 / 0 | G |
| tab-shoulder | 48 / 12 | 48 / 12 | 48 / 12 | 0 / 0 | G |
| cc-tl | 91 / 25 | 91 / 25 | 78 / 25 | 0 / 0 | C: content in the crop (row text, menu item, title); edges G |
| cc-tr | 82 / 6 | 82 / 6 | 69 / 9 | 0 / 0 | C: content in the crop (row text, menu item, title); edges G |
| cc-bl | 89 / 16 | 89 / 16 | 76 / 16 | 0 / 0 | C: content in the crop (row text, menu item, title); edges G |
| cc-br | 82 / 6 | 82 / 6 | 69 / 9 | 0 / 0 | C: content in the crop (row text, menu item, title); edges G |
| actitem-tl | 418 / 40 | 418 / 40 | 418 / 40 | 0 / 0 | C: active item fill color, shape equal |
| actitem-br | 444 / 22 | 444 / 22 | 445 / 22 | 0 / 0 | C: active item fill color, shape equal |
| row-tl | 4 / 1 | 4 / 1 | 4 / 1 | 2 / 1 | G |
| row-br | 4 / 1 | 4 / 1 | 4 / 1 | 2 / 1 | G |
| panel-tl | 389 / 19 | 389 / 19 | 389 / 19 | 0 / 0 | C: port panel shows a tab bar where the reference shows a title |
| panel-tr | 57 / 19 | 57 / 19 | 57 / 19 | 0 / 0 | C: port panel shows a tab bar where the reference shows a title |
| panel-bl | 27 / 4 | 27 / 4 | 27 / 4 | 1 / 1 | G |
| panel-br | 67 / 23 | 67 / 23 | 67 / 23 | 1 / 1 | G |
| editor-br-panel | 53 / 7 | 53 / 7 | 53 / 7 | 0 / 0 | G |
| aux-tl | 56 / 19 | 56 / 19 | 56 / 19 | 0 / 0 | G |
| aux-tr | 57 / 19 | 57 / 19 | 57 / 19 | 0 / 0 | G |
| aux-bl | 39 / 4 | 39 / 4 | 39 / 4 | 2 / 1 | G |
| aux-br | 39 / 4 | 39 / 4 | 39 / 4 | 2 / 1 | G |
| hover-tl | 481 / 10 | 481 / 10 | 479 / 13 | 115 / 35 | C: hover background and beak differ over the whole crop, shape equal |
| hover-bl | 349 / 16 | 376 / 15 | 461 / 17 | 145 / 33 | C: hover background and beak differ over the whole crop, shape equal |
| hover-tr | 481 / 9 | 481 / 9 | 480 / 13 | 160 / 38 | C: hover background and beak differ over the whole crop, shape equal |
| hover-br | 439 / 10 | 437 / 10 | 439 / 14 | 183 / 33 | C: hover background and beak differ over the whole crop, shape equal |
| tooltip-tl | 489 / 38 | 489 / 38 | 487 / 38 | 0 / 0 | C: hover background and beak differ over the whole crop, shape equal |
| tooltip-bl | 500 / 38 | 500 / 38 | 496 / 38 | 0 / 0 | C: hover background and beak differ over the whole crop, shape equal |
| find-br | 23 / 10 | 23 / 10 | 16 / 10 | 0 / 0 | G |
| findinput-tr | 43 / 10 | 43 / 10 | 43 / 10 | 10 / 3 | G |
| findinput-br | 20 / 5 | 20 / 4 | 20 / 7 | 10 / 3 | G |
| suggest-tl | 194 / 66 | 163 / 25 | 157 / 26 | 298 / 5 | fixed: first row takes the list's 8px clip; rest G |
| suggest-tr | 131 / 66 | 100 / 16 | 94 / 17 | 354 / 5 | fixed: first row takes the list's 8px clip; rest G |
| suggest-bl | 131 / 23 | 130 / 23 | 120 / 23 | 56 / 2 | G |
| suggest-br | 63 / 9 | 63 / 9 | 52 / 9 | 0 / 0 | G |
| suggestrow-tl | 170 / 66 | 139 / 26 | 133 / 27 | 360 / 5 | fixed: first row takes the list's 8px clip; rest G |
| suggestrow-tr | 79 / 66 | 48 / 32 | 42 / 32 | 438 / 5 | fixed: first row takes the list's 8px clip; rest G |
| palette-tl | 362 / 179 | 343 / 7 | 343 / 7 | 8 / 3 | fixed: input box 4px (was 6); rest G |
| palette-tr | 362 / 179 | 343 / 7 | 343 / 7 | 8 / 3 | fixed: input box 4px (was 6); rest G |
| palette-bl | 377 / 7 | 377 / 7 | 377 / 6 | 0 / 0 | G |
| palette-br | 316 / 5 | 316 / 5 | 125 / 4 | 0 / 0 | G |
| paletteinput-tl | 164 / 179 | 129 / 34 | 129 / 34 | 8 / 3 | fixed: input box 4px (was 6); rest G |
| paletteinput-br | 69 / 178 | 34 / 4 | 75 / 9 | 3 / 3 | fixed: input box 4px (was 6); rest G |
| paletterow-tl | 121 / 50 | 121 / 50 | 121 / 50 | 450 / 1 | C: content in the crop (row text, menu item, title); edges G |
| paletterow-br | 131 / 47 | 131 / 47 | 131 / 47 | 449 / 1 | C: content in the crop (row text, menu item, title); edges G |
| menu-tl | 59 / 8 | 59 / 8 | 57 / 8 | 228 / 38 | C: content in the crop (row text, menu item, title); edges G |
| menu-tr | 59 / 8 | 59 / 8 | 57 / 8 | 228 / 38 | C: content in the crop (row text, menu item, title); edges G |
| notif-tl | 46 / 7 | 35 / 7 | 39 / 7 | 0 / 0 | fixed: header and last row take the 7px inner clip; rest G |
| notif-tr | 46 / 7 | 35 / 7 | 39 / 7 | 0 / 0 | fixed: header and last row take the 7px inner clip; rest G |
| notif-bl | 46 / 7 | 35 / 7 | 39 / 7 | 0 / 0 | fixed: header and last row take the 7px inner clip; rest G |
| notif-br | 46 / 7 | 35 / 7 | 39 / 7 | 0 / 0 | fixed: header and last row take the 7px inner clip; rest G |
| searchinput-tl | 23 / 33 | 23 / 33 | 23 / 33 | 6 / 3 | C: text, caret or half-point layout offset inside the crop |
| searchinput-br | 20 / 5 | 20 / 4 | 20 / 9 | 6 / 3 | C: text, caret or half-point layout offset inside the crop |
| badge-tl | 159 / 151 | 159 / 151 | 159 / 151 | 140 / 151 | C: text, caret or half-point layout offset inside the crop |
| badge-br | 166 / 151 | 166 / 151 | 166 / 151 | 194 / 151 | C: text, caret or half-point layout offset inside the crop |
| button-tl | 17 / 15 | 20 / 15 | 16 / 15 | 126 / 192 | C: text, caret or half-point layout offset inside the crop |
| button-br | 17 / 9 | 20 / 8 | 16 / 6 | 130 / 192 | C: text, caret or half-point layout offset inside the crop |
| modal-tl | 174 / 86 | 120 / 86 | 118 / 86 | 145 / 85 | fixed: border editor.border (was editorWidget.border); rest G |
| modal-tr | 225 / 29 | 168 / 9 | 170 / 9 | 83 / 23 | fixed: border editor.border (was editorWidget.border); rest G |
| settingsinput-tl | 70 / 155 | 44 / 155 | 70 / 155 | 107 / 181 | C: text, caret or half-point layout offset inside the crop |
| settingsinput-br | 44 / 155 | 44 / 155 | 44 / 155 | 89 / 181 | C: text, caret or half-point layout offset inside the crop |
| numberinput-tl | 95 / 155 | 95 / 155 | 95 / 155 | 164 / 173 | C: text, caret or half-point layout offset inside the crop |
| checkbox-tl | 150 / 29 | 150 / 29 | 152 / 29 | 479 / 26 | C: text, caret or half-point layout offset inside the crop |
| dropdown-tl | 61 / 53 | 61 / 53 | 61 / 53 | 442 / 71 | C: text, caret or half-point layout offset inside the crop |
| editor-slider-bl | 33 / 69 | 22 / 69 | 19 / 69 | 11 / 1 | fixed: sliders 4px (were square); rest is minimap content |
| editor-slider-br | 20 / 36 | 7 / 1 | 6 / 1 | 0 / 0 | fixed: sliders 4px (were square); rest is minimap content |
| minimap-slider-bl | 51 / 18 | 45 / 1 | 4 / 1 | 115 / 109 | fixed: sliders 4px (were square); rest is minimap content |

Not measured: toasts (the formatter message is a native dialog in both apps), peek (square in 1.147), dialogs (native),
the horizontal editor scrollbar (judged not a gap in an earlier session, reason not recorded). The settings list's scrollbar shows its
slider on hover since 277de49704a.
