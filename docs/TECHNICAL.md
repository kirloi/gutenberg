# Technical notes

| Where | What |
|---|---|
| `crates/gutenberg-core` | Reading drawings, weights, spacing, font files. No interface; tested |
| `crates/gutenberg-app` | The window, for Windows, Linux, the web, and a Mac meanwhile |
| `packaging` | The icon, and what makes the installers |
| `web` | The page around the web version, and `build.sh` |
| `tools/font-to-sketch.py` | Lays a font out as a .sketch file, to test with |

```sh
cargo test --release
cargo run --release --example gutenberg -p gutenberg-core -- drawing.sketch folder "Font Name"
web/build.sh   # dist/web
```

## Releases

Raise the version in `Cargo.toml`, commit, and push main together with an annotated tag `v` and the version. `build.yml` tests and builds main on the three systems, and packs them with `packaging/pack.sh` (`.msi` and `.zip`, `.dmg`, `.tar.gz`), installing the `.msi` once to see that it goes on and off; `release.yml` then takes those same files and makes the release, with what the tag says as its notes. Nothing is compiled a second time. The icon is drawn by the test `the_icon`, from `packaging/logo.svg`, which has the paths of `gutenberg.figcraft`. kirloi's mark and name under it are the ones Shekel's installer has.

`update.rs` finds the new one: it asks GitHub for the last release when the app opens, by the system’s curl. Only an app that the `.msi` put in place fetches the next `.msi`, by the name `pack.sh` gives it, so that name can’t change. The installer is started as the window closes and waits for the app to be gone, because a file in use can’t be replaced and closing asks nobody about unsaved work. Everywhere else it only says there is a new one.

## The window

`window.rs` lays it out: files, pages and settings along the top; what the page is made of on the left, the page in the middle, the inspector on the right, with the weight ruler under the page when the family has more than one weight. While drawing, the tools are in a row over the page and both sides can be put away. On a phone they are stacked. `tabs.rs` has what each page shows, `layers.rs` one letter and its layers, `inspect.rs` the inspector and the style of the font. The ruler sets the weight for everything: what is shown, and which weight a change belongs to.

`start.rs` is the start window and the three steps of a new family. `settings.rs` has the settings and the family's own window. Settings are kept by eframe, in the user's app data or the browser's storage, never in a project. `tools.rs` has the tools of the page and their keys.

Every button that changes points is a `Do` in `edit.rs`. With the pointer on one, it is done to a copy of the editor and the page shows the result in red (`App.trial`), so a new button has its preview for free. Parts of the panels fold (`parts::fold`), and which are shut is kept with the settings.

The inspector (`inspect.rs`) shows one part at a time. The switch on top says whether it is about what is in hand or about everything, and in a logotype it follows what is clicked (`App.held` is where someone turned it by hand). The tabs under it are `Part`s; a red dot marks one that has something turned on. What is needed less stands under More (`parts::more`).

`shots.rs` goes through the app without opening a window. It can also take the pictures of every page, the README's among them:

```sh
GUTENBERG_SHOTS=folder cargo test --release -p gutenberg-app pictures -- --ignored
GUTENBERG_SHOTS=folder cargo test --release -p gutenberg-app logotypes -- --ignored
```

and say how long a frame takes while something is pulled:

```sh
cargo test --release -p gutenberg-app speed -- --ignored --nocapture
```

## Assistants

`gutenberg mcp` is a server for the Model Context Protocol on standard input and output, without a window (`mcp.rs`). It holds nothing itself: every tool is asked of the app that is open.

- **The door.** While the setting is on, the app listens on 127.0.0.1, on a port the system picks. The port and a random key are in `door.json` beside the settings, which on Linux and the Mac only its owner can read. A visitor says the key first or is dropped without a word, so a page in a browser, which can reach local ports too, gets nothing. Turned off or closed, the file is emptied.
- **The hands.** `App::outside` does one request a frame, never while something is being pulled, so each is one step of Undo and the next finds the letters built. `App::hand` checks what was asked against `tools.json`, the same list the assistant is given, then does it, and puts everything back if it fails halfway. A request nobody waits for any more is not done.
- **A new tool** is an entry in `tools.json` and an arm in `App::do_it`. None may delete a file or write over one.

`a_door_to_try` keeps an app without a window open for 20 seconds, to try the real program against:

```sh
GUTENBERG_DOOR=/tmp/door.json cargo test --release -p gutenberg-app a_door_to_try -- --ignored
echo '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_project"}}' | GUTENBERG_DOOR=/tmp/door.json target/release/gutenberg mcp
```

## From drawing to family

`family.rs`, in this order: the drawings lined up; points moved by hand; letters from numbers (`blocks.rs`) where nothing is drawn; layers, on the drawing or, for letters in `bare`, on nothing; width and bars; the two outer weights; points moved in those; serifs, ink traps and corners (`details.rs`); spacing. Everything after the drawing is a setting in the project file, so nothing is baked in until someone makes several layers one shape, or a letter one drawing. Extra Light, Regular and Black always have the same points, and the weights between are interpolation.

A pull makes a new family in every frame. `rebuild` takes over whatever nothing changed about (`Work`), down to whole letters. The test `nothing_kept_is_out_of_date` compares it with a family made from nothing after each kind of change, so a new setting that shapes letters belongs in that test.

## Layers

- A letter's layers are combined from the bottom up, each with what is under it (`Mode`), by the same code that reads combined shapes from Sketch. The result is what gets its weights.
- `edit.rs` holds what is in hand: the drawing, or any number of layers, with which contour is from which. The rest of the letter is there to see, to stop at and to pick. A click on the page only asks for another choice of layers (`Ask`); `layers.rs` makes it.
- A shape goes when too few points are left to hold it, a layer with its last shape, and a drawing with its last contour.

## Shared parts

`share.rs`. A layer with a `tie` is a whole copy of a part in `Project::parts`, moved and perhaps flipped, so drawing, building and exporting need to know nothing about parts. `Project::follow` runs once a frame, before the undo step is made: it finds the layers that changed, and when a change is more than a move or a flip it becomes the part’s and is written to all the others. Turning a layer changes its shape, so that is handed on too. Contours are compared whatever point they begin at.

## Corners, lines and growing

- A layer keeps the points as drawn. Beside them are its `corners` (contour, point, size, kind), a `line` and `grow`. `Layer::shape` puts them on, before the layer meets the others. Files without them open as before.
- A corner is cut by length along both sides, so it follows curves. Two corners on one side share it when they are too large for it (`outline::softened`).
- How a point's two handles go together (`hands`: contour, point, kind) is kept in the same way. Without one, handles are together while they are in one line.
- `curve.rs` works handles out. Automatic points take the direction of the circle through them and their neighbours, and lengths after Hobby (1986). A curve whose end moves keeps each handle's share of the way to where the two handle lines meet; an S goes by how far it runs each handle's way.
- A line is stroked by kurbo and joined by its winding, so it has no holes where it crosses itself. A broad pen is a round one seen from the side: the path is turned and stretched, stroked, and put back.
- The pencil fits as few curves as stay near the hand, after Schneider (1990), with a corner where it turns sharply. The knife crosses the shape with each half of the plane.

## Weights

- A project says which of the eight weights it has. The three masters are always made, since the others are read between them; the files hold only the chosen ones. The variable font runs from the lightest to the heaviest chosen, and a family of one weight is a plain font.

- `weight.rs` solves each letter as one least squares system. Every stroke asks for its new thickness from side to side, white asks to stay open, straight sides keep their direction, and heights hold still. Strokes that meet therefore agree about their corner.
- The numbers were measured on open sans-serif families: how much stems, lying strokes and widths change. `GROWTH` says how much each letter widens.
- Thin places, as where an arch leaves its stem, lose less in Extra Light and gain less in Black.
- Given only Inter's Regular, the Black made here covers the same area as the one drawn by hand by 91% on average (shared area over total area, 62 letters and digits). Fira Sans: 89%. Poppins Bold: 87%. Inter and Fira Sans were also among the families measured, so expect a little less from others.
- `outline.rs` joins a round that comes in many pieces back into one curve per quarter, within 1.75 units, or it would go lumpy.
- Width uses the same system with the stems held, in steps of 9%, because slanted strokes turn as they widen.

## Heights

- Heights are measured from the letters until one is set by hand (`heights`). Then letters from a file are refitted each time they are read, and points and layers changed here once, when the height changes, so the page always shows the points as they are.
- A refit moves what is at a line with it, as deep as a lying stroke, and stretches only what is between. Dots and dashes keep their shape. Points stay the same ones in the same order.

## Ligatures and alternates

A joined letter or another form of a letter is kept under a character like every letter is, from the two planes that Unicode leaves free for own use. The character is worked out from what it stands for (`names::joined`, `names::another`), and back, so no list has to be kept, and layers, weights, kerning and undo need to know nothing of them. In a font these characters never appear. `font::forms` writes rules instead: `liga` for the joined ones, `ss01` to `ss20` and `swsh` for the other forms, and `salt` with all forms of a letter. The five usual ligatures also get the old characters U+FB00 to U+FB04. `Family::write` does in the app what the rules do elsewhere.

Joined letters begin as a layer for each letter. In the other weights they are made as wide as their letters are there side by side, and at their sides they are spaced and kerned like the letter that stands there.

## Italics

`italic.rs` slants each of the three masters and then corrects it. Where an edge runs along a way that the slant stretches, the stroke there gets thinner, and where it is pressed together, thicker. How much is known from the direction alone, and how thick the stroke was is measured across it. Each edge goes back by half of the difference, points move with the edges at both sides of them, and handles get longer or shorter so that the middle of a curve gets there too. No point is added, so italics can vary like the upright letters. Room and kerning stay as they are. In the font they are a family of their own that names itself as the italic of the other: name table, OS/2, head, post, caret and STAT.

## Suggested kerning

`suggest.rs` measures the white between two letters in rows of 20 units, where white close by counts for more and white farther off than a room inside n counts no more. A pair is moved until it has the white its letters have beside a straight one, some of the way, and never nearer than about three quarters of that room. The four numbers in it were fitted to the kerning of fourteen open families. On the pairs that matter no kerning is 24 units off, this is 14, and the designers are 10 off from their own middle. Inter wasn’t among them, and comes out at AV −64 for its −68, To −73 for −78, LT −88 for −96. Hyphens and colons came out worse than without, so they are left alone. Only what is set by hand is in the project; the rest is worked out again when a letter changes, for its own pairs.

## Photos

`photo.rs` divides a picture by how bright the paper is around each place, so shade doesn’t count, and finds where ink and paper part best. The edge between them is followed to a part of a pixel. Each edge is then cut in its corners, straight sides are found by their middle, and a side that is nearly level or upright is made so. What is left are curves, with a point wherever they turn, fitted as the pencil’s are. All of it is measured with a letter 700 units tall, so it does the same for a large and a small photo. The test prints the sample, photographs it badly and compares: with letters of 300 pixels an edge is about one unit of 1000 off on the whole. What touches the side of the picture is left out, which takes care of the table under the paper.

## Checks

`check.rs` compares letters with each other and not with a rule: a value is only wrong where more than half of its kind agree on another one, and it is close enough to have been meant the same. Joins, letters with many strokes and anything far off are left alone. Room is only looked at where it was set by hand. `mend_all` puts one thing right in each set of points, builds the family and looks again, until there is nothing left or it has tried everything once. What is left as it is, is kept in the project by its own words, so it comes back when its numbers change.

## The Test page

`proof.rs` lays a page out as rows of letters with a place each, in points on A4. The window draws those rows, and `proof::pdf` writes the same ones, each letter once as a form that is used wherever it stands. The letters are shapes there and not text, so nothing has to be installed or embedded, and nothing can be selected. Labels are set in the sample.

## Versions

`effect.rs` makes the outline, inline, shadow, 3D and stencil versions from finished letters by cutting and joining shapes, so the points differ from weight to weight. That is why only the plain version can be a variable font, and why `Family::at` works them out one weight at a time and remembers them: a letter is made again only when its plain outline or the numbers changed. `Family::advance` says how wide a letter is without making it. Kerning is the plain family’s, since the room a version needs is added to both sides of the white between letters.

## Logotypes and patterns

A logotype is a project with `mark` on. It has one drawing, kept under a character of its own (`names::MARK`), so layers, points, undo and the file work as they do for a letter. `Family::rebuild` sends it to `rebuild_mark`, which makes no weights, space or kerning, and keeps small shapes that a letter would lose as specks (`FINE`). `App::keep_to_mark` runs every frame and after undo, so a logotype is never seen on a page for fonts, or the other way round. `logo.rs` has what only it has in the window, and `mark.rs` writes the artwork.

`pattern.rs` fills a layer. The layer keeps its solid shape (`Layer::solid`), which is what is edited and picked, and `Layer::shape` puts the pattern on. It is measured from the middle of the layer, so it goes along when the layer is moved. A whole fade ends in solid ink: rows from `SOLID` on are one piece, and dots that grow into each other are joined before they are cut, since cutting takes an overlap for a hole. `position` moves a fade along: one end takes more of the shape, and the whole fade goes into the rest. Weave, honeycomb, crosses, scales and mosaic are tiles that fill the plane (`tile`), each made smaller around its own middle, so they hold exactly as much ink as asked and never touch. Patterns are only for logotypes, because the many small shapes would not match from weight to weight. Versions of a very fine pattern take from seconds to a minute, so `Family::takes` refuses those and the window says why. Those that only take a moment wait until a pull on the page ends (`Family::quick`).

Serifs in a logotype go on each layer before its pattern, and before anything is cut (`details::serifed`). A layer remembers the letter it was written as, so they go where that letter has them. Any other shape gets them at its straight ends. The layer's own height is the measure, so it can be moved and scaled. There is no spacing to make room for them, as there is in a font.

Joining shapes can fail inside linesweeper on some nearly upright edges. `sketch::cross` catches that and tries again on a grid and then turned a little, where the same edges are no longer a problem.

## Details

- Where a serif or an ink trap goes is decided once, on the Regular. Each master then gets the same points at its own places.
- Beside a stem a trap follows the stem and takes only from the other stroke. Its width is the same from Regular to Black; below Regular there is less to cut, so it shrinks.
- A trap that bends runs beside the curve instead of the stem, on an arc as sharp as that curve is near the join. It stops where less than about a fifth of a stem would be left.
- `edge` comes last and changes every corner, those of serifs and traps too. Which points are corners is also seen on the Regular, and each gets its points in every master, even where next to nothing is left to round. Where a stroke turns, as in L, no corner is larger than the stroke is thick; only its ends go rounder. A letter's room is measured before its corners are taken off, so nothing moves.
- `own` holds the serifs, traps or corners of single letters, `without` the letters that go without. `Project::traps_of`, `serifs_of` and `edges_of` say what a letter ends up with.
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
