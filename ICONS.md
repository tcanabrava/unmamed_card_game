# Drawing the icons on the map

This file is written for an image-generating AI, or for the agent that runs
one. Follow it from top to bottom. No game code has to change.

## What is needed

Every place on the map has a coloured pin with an icon in it. The pins are
fine. The **icons** in them are still made of 13 × 13 blocks and look jagged.
Draw 18 new ones, on two sheets of nine:

- `art/places/sheet-1.png`
- `art/places/sheet-2.png`

Draw **only the icons**, never the pin or a circle around them. A program cuts
them out, scales them and puts them on the pins, all in the same way.

**They are tiny in the game: about 25 pixels wide.** One object, a bold
silhouette, two or three colours, no small details. If you cannot recognise it
when you squint, it is too detailed.

## Colours

| Use | Hex |
|---|---|
| Outline, all around the object and between its parts | Ink `#100E22` |
| Main colour of nearly every object | Cream `#FFF6DC` |
| Accent | Yellow `#FFC832` |
| Accent, sparingly | Red `#E23E4A` |
| Glass and water | Light blue `#78CDFF` |
| Background, flat, nothing else | Magenta `#FF00FF` |

No magenta, purple or pink inside an icon: the program would cut it out.

## Prompt for sheet 1

```text
A sheet of nine separate game map icons in a 3 by 3 grid, on a perfectly flat magenta #FF00FF background.

THE NINE ICONS, left to right, top to bottom:
1 a full beer mug with a thick handle on the right, yellow beer, cream foam
2 a fork and a knife standing upright side by side, cream
3 a closed briefcase seen from the front, cream, with a yellow lock
4 a graduation cap, cream, with a yellow tassel hanging on the right
5 a cream house with a pitched roof, one door and two yellow lit windows
6 a simple single bed seen from the side, cream frame and pillow, yellow blanket
7 a cream sofa seen from the front with one red heart floating just above its middle, touching the sofa
8 the front of a tram, cream, with one big light blue windscreen, a red stripe and two yellow headlights
9 a stone bridge with two round arches, cream, above one light blue wave

STYLE: bold cartoon sticker icons for a video game. Very thick, even, dark ink outline #100E22 around each object and between its parts. Flat colours with one simple darker shade on the lower right. Smooth clean curves. Rounded, chunky, slightly exaggerated shapes. Not pixel art, no thin lines, no small details, no texture, no gradients.

COLOURS: only ink #100E22, cream #FFF6DC, yellow #FFC832, red #E23E4A, light blue #78CDFF, and one darker shade of each. No magenta, purple or pink in the icons.

LAYOUT: square image, nine equal cells, one object in the middle of each cell. Every object is about as wide as it is tall and fills about two thirds of its cell. All nine have the same visual size and the same outline thickness. Every object is one connected shape. Clear magenta space between them; nothing touches a neighbour or the edge.

No circles, badges, pins or frames around the icons. No glow, no drop shadow, no ground, no text, no letters, no numbers, no grid lines, no watermark.
```

## Prompt for sheet 2

Give the finished sheet 1 as a reference image, so that both match.

```text
A second sheet of nine separate game map icons in a 3 by 3 grid, on a perfectly flat magenta #FF00FF background. Match the reference image exactly in style, outline thickness, size and colours.

THE NINE ICONS, left to right, top to bottom:
1 a run-down cream house with a crooked roof, its door and window boarded up with two crossed yellow planks
2 a cream street lamp with one round yellow light, short and thick
3 a big bold question mark, cream
4 a cream house with a pitched roof and one big red heart on its front, no door, no windows
5 a big five-pointed star with rounded points, yellow
6 an upright playing card, cream, with a big bold plus sign on it in ink
7 an upright playing card, cream, with a big bold minus sign on it in ink
8 a short-sleeved T-shirt seen from the front, cream
9 the capital letter H, very bold, cream, like on a hospital road sign

STYLE: bold cartoon sticker icons for a video game. Very thick, even, dark ink outline #100E22 around each object and between its parts. Flat colours with one simple darker shade on the lower right. Smooth clean curves. Rounded, chunky, slightly exaggerated shapes. Not pixel art, no thin lines, no small details, no texture, no gradients.

COLOURS: only ink #100E22, cream #FFF6DC, yellow #FFC832, red #E23E4A, light blue #78CDFF, and one darker shade of each. No magenta, purple or pink in the icons.

LAYOUT: square image, nine equal cells, one object in the middle of each cell. Every object is about as wide as it is tall and fills about two thirds of its cell. All nine have the same visual size and the same outline thickness. Every object is one shape; only the question mark has two parts. Clear magenta space between them; nothing touches a neighbour or the edge.

No circles, badges, pins or frames around the icons. No glow, no drop shadow, no ground, no grid lines, no watermark. No letters or signs except the question mark, the plus, the minus and the H.
```

Save both as PNG, square, at least 1024 × 1024. A transparent background is
fine instead of magenta.

## What each one means

| Sheet, place | Name | In the game |
|---|---|---|
| 1, 1 | `bar` | Bars |
| 1, 2 | `restaurant` | Restaurants: eat, or wash dishes |
| 1, 3 | `job` | Business district: work |
| 1, 4 | `university` | Classes and the library |
| 1, 5 | `residence` | A room to rent |
| 1, 6 | `cheap_residence` | A cheaper room, far away |
| 1, 7 | `friend` | The friend's couch |
| 1, 8 | `hub` | Station and tram stops |
| 1, 9 | `bridge` | Under the bridge: the last resort |
| 2, 1 | `abandoned` | An empty building to squat in |
| 2, 2 | `street` | An ordinary street |
| 2, 3 | `unknown` | Not explored yet |
| 2, 4 | `home` | Where the student lives now |
| 2, 5 | `goal` | Where the chapter ends |
| 2, 6 | `store_buy` | Small tag: buy a card here |
| 2, 7 | `store_remove` | Small tag: get rid of a card here |
| 2, 8 | `clothes` | Small tag: buy clothes here |
| 2, 9 | `hospital` | Small tag: a hospital |

`residence`, `home` and `abandoned` are all houses. They must be easy to tell
apart by what is on them: lit windows, a heart, planks.

## Put them in the game

From the project folder (needs Python with Pillow, NumPy and SciPy):

```sh
python3 tools/make_badges.py
cargo test --release -p ht_gui pawns
cargo run --release
```

Then open `target/places.png`. It shows every pin large and, below, at its size
in the game, on the green of the map. Judge the **small** ones.

- To redo a single icon, save it alone on magenta under its name from the
  table, for example `art/places/hub.png` for the tram. It replaces the one
  from the sheet.
- `FAILED ...: nothing drawn there` means that a cell is empty or that an icon
  sits across two cells.
- Do not edit `assets/ui/places` by hand. The program writes it.
