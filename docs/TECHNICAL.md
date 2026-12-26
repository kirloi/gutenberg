# Technical notes

| Where | What |
|---|---|
| `crates/gutenberg-core` | Reading drawings, weights, spacing, font files. No interface; tested |
| `crates/gutenberg-app` | The window, for Windows, Linux, the web, and a Mac meanwhile |
| `web` | The page around the web version, and `build.sh` |
| `tools/font-to-sketch.py` | Lays a font out as a .sketch file, to test with |

```sh
cargo test --release
cargo run --release --example gutenberg -p gutenberg-core -- drawing.sketch folder "Font Name"
web/build.sh   # dist/web
```

## The window

`window.rs` lays it out: files, pages and settings along the top; what the page is made of on the left, the page in the middle, the inspector on the right, with the weight ruler under the page when the family has more than one weight. On a phone they are stacked. `tabs.rs` has what each page shows, `layers.rs` one letter, its layers and the style of the font. The ruler sets the weight for everything: what is shown, and which weight a change belongs to.

`start.rs` is the start window and the three steps of a new family. `settings.rs` has the settings and the family's own window. Settings are kept by eframe, in the user's app data or the browser's storage, never in a project. `tools.rs` has the tools of the page and their keys.

`shots.rs` goes through the app without opening a window. It can also take the pictures of every page, the README's among them:

```sh
GUTENBERG_SHOTS=folder cargo test --release -p gutenberg-app pictures -- --ignored
```

## From drawing to family

`family.rs`, in this order: the drawings lined up; points moved by hand; letters from numbers (`blocks.rs`) where nothing is drawn; layers, on the drawing or, for letters in `bare`, on nothing; width and bars; the two outer weights; points moved in those; serifs and ink traps (`details.rs`); spacing. Everything after the drawing is a setting in the project file, so nothing is baked in until someone makes several layers one shape, or a letter one drawing. Extra Light, Regular and Black always have the same points, and the weights between are interpolation.

## Layers

- A letter's layers are combined from the bottom up, each with what is under it (`Mode`), by the same code that reads combined shapes from Sketch. The result is what gets its weights.
- `edit.rs` holds what is in hand: the drawing, or any number of layers, with which contour is from which. The rest of the letter is there to see, to stop at and to pick. A click on the page only asks for another choice of layers (`Ask`); `layers.rs` makes it.
- A shape goes when too few points are left to hold it, a layer with its last shape, and a drawing with its last contour.

## Weights

- A project says which of the eight weights it has. The three masters are always made, since the others are read between them; the files hold only the chosen ones. The variable font runs from the lightest to the heaviest chosen, and a family of one weight is a plain font.

- `weight.rs` solves each letter as one least squares system. Every stroke asks for its new thickness from side to side, white asks to stay open, straight sides keep their direction, and heights hold still. Strokes that meet therefore agree about their corner.
- The numbers were measured on open sans-serif families: how much stems, lying strokes and widths change. `GROWTH` says how much each letter widens.
- Thin places, as where an arch leaves its stem, lose less in Extra Light and gain less in Black.
- Given only Inter's Regular, the Black made here covers the same area as the one drawn by hand by 91% on average (shared area over total area, 62 letters and digits). Fira Sans: 89%. Poppins Bold: 87%. Inter and Fira Sans were also among the families measured, so expect a little less from others.
- `outline.rs` joins a round that comes in many pieces back into one curve per quarter, within 1.75 units, or it would go lumpy.
- Width uses the same system with the stems held, in steps of 9%, because slanted strokes turn as they widen.

## Details

- Where a serif or an ink trap goes is decided once, on the Regular. Each master then gets the same points at its own places.
- Beside a stem a trap follows the stem and takes only from the other stroke. Its width is the same from Regular to Black; below Regular there is less to cut, so it shrinks.
- A trap that bends runs beside the curve instead of the stem, on an arc as sharp as that curve is near the join. It stops where less than about a fifth of a stem would be left.
- `own` holds the serifs or traps of single letters, `without` the letters that go without. `Project::traps_of` and `serifs_of` say what a letter ends up with.
- In blocks every measure is a straight line between a thin letter and a solid one, so interpolation is exact.

## Reading Sketch

- Pages are JSON in a zip. A layer, group or artboard named after a letter is that letter.
- Rotation, flips, corner radius and the four ways of combining shapes are read. Text, symbols, pictures and borders are not, and the Letters page says so.
- Tested with files made to Sketch's published format, not yet with files saved by Sketch itself.
- Rows are found by the feet of letters that stand on the line. Capitals become 700 units of 1000.

## SVG and PDF

- `sheet.rs` reads both. In an SVG, an `id` works like a layer name in Sketch, also as Illustrator writes it (`_x41_`).
- Shapes without a name are put together into letters (an i and its dot), sorted into rows, and named by a person.
- Text, pictures and lines with only a border are skipped, and the Letters page says so.

## Changes by hand

- Moved points in the Regular are kept as a path in font units (`edits`), and every weight follows. In Extra Light and Black only the distances are kept (`thin_fixes`, `heavy_fixes`), so they survive changes of weight, as long as the Regular keeps its points.
- When a letter changes in the drawing, the drawing wins and those moves are dropped, with a note.
- Kerning is kept for the Regular, plus any weights set by hand (`kerning.rs`). The others take a share of the Regular's value, sliding from Extra Light to Black. A variable font carries the values of all eight weights, so it matches the single fonts exactly.
- The default shares, 94% and 115%, are the average of Inter and Source Sans. Most other open families measured keep one value for every weight, which "All the same" does.
- A pair of plain letters also stands for their accented ones; a pair with an accent overrides it.

## The Mac app

Meant to be SwiftUI, like Taboret and Shekel, over the same `gutenberg-core` through a small C interface, so that every system makes identical fonts.
