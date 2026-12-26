<h1 align="center">Gutenberg</h1>

<p align="center">
  <strong>Draw the Regular. Get the family.</strong><br>
  Open your letters from Sketch, and Gutenberg makes every weight from Extra Light to Black.
</p>

<p align="center"><img src="assets/screenshots/weight.png" width="800" alt="Gutenberg with a word in eight weights and three widths"></p>

Named after Johannes Gutenberg, who printed with movable type. This is an early version: the name, and everything else, can still change. It has nothing to do with the WordPress editor or Project Gutenberg.

- **Draw where you already draw.** Name each layer after its letter and open the `.sketch` file. Save it again in Sketch, and Gutenberg reads it again.
- **SVG and PDF too.** In an SVG, names do the same. In a PDF there are none, so Gutenberg shows its shapes in order and you type which letters they are.
- **One drawing, eight weights.** No Light or Bold to draw. Where your eye disagrees, change the stroke or width of that letter at that end, and the weights between follow.
- **A style for the whole font.** Serifs of any kind (slab, book, hairline, wedge, flare, typewriter, or your own numbers), ink traps as wide in Black as in Regular, thinner bars, narrow or wide letters, one width for all. None of it touches the drawing, so all of it can be changed back.
- **Layers.** Put boxes, ovals and guides over a letter; add, cut or cross them, hide them, or put the same one on other letters.
- **Blocks.** Start a square, monospaced font from a few numbers, from thin lines to solid blocks with slits.
- **Spaced for you.** By the white at the sides of each letter, with room to correct it.
- **Points and curves by hand.** Pull a point, a handle, the curve itself or a whole side. Smooth stays smooth, and everything snaps to the font’s lines. Black and Extra Light can be touched up on their own.
- **Kern by writing.** Write anything and pull the gaps, or work through the list of pairs. á and ã follow a, unless you say otherwise.
- **Kern once, check eight times.** Set a pair in Regular and the other weights follow, a little less in Extra Light and more in Black. See all eight under each other, and set by hand the ones your eye disagrees with.
- **Accents built.** Draw ´ \` ^ ~ ¨ ¸ once and get á, ã, ç and the others.
- **Export** one variable font or eight fonts, in one width or three, as TTF or WOFF2.

<p align="center"><img src="assets/screenshots/style.png" width="800" alt="The letters with serifs, and the numbers that make them"></p>

<p align="center"><img src="assets/screenshots/points.png" width="400" alt="Editing the points of an a"> <img src="assets/screenshots/kerning.png" width="400" alt="Kerning by pulling the gap between A and V"></p>

## Not there yet

Kerning suggestions, italics, scripts, pictures to trace, width as an axis of the variable font, and a Mac app of its own. Two-storey g and other crowded letters need the most correcting in Black, more so in narrow widths.

## Run it

Needs [Rust](https://rustup.rs) 1.95 or later. On Windows, Linux or a Mac:

```sh
cargo run --release
```

---

<sub>[Technical notes](docs/TECHNICAL.md). Free software under the [GPL-3.0](LICENSE). The interface and the sample use Inter, under the [SIL Open Font License](crates/gutenberg-app/assets/Inter-OFL.txt). Not affiliated with Sketch.</sub>
