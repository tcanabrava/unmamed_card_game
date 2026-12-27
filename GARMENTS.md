# Drawing new clothes and hair

This file is written for an image-generating AI, or for the agent that runs
one. Follow it from top to bottom. No game code has to change: a look appears
in the game as soon as its pictures are in place.

All 16 looks below are drawn, with a masculine body. For the same looks with a
feminine body, follow [FEMININE.md](FEMININE.md) instead. This file is for new
garments and hairstyles, and for repairs.

## What is needed

The student can wear 4 garments with 4 hairstyles. Each combination is one
**look** with two pictures:

| File | What it shows |
|---|---|
| `art/student/<garment>-<hair>.png` | A sheet with the same student in nine poses |
| `art/student/<garment>-<hair>-tired.png` | One large picture, nearly beaten |

- Garments: `hoodie`, `suit`, `coat`, `sweater`
- Hair: `messy`, `neat`, `curls`, `long`

`hoodie-messy` is the first student and comes from the battle pictures. The
other 15 were made in this order, so that every garment and hairstyle appeared
early:

1. `hoodie-neat`, `hoodie-curls`, `hoodie-long`
2. `suit-messy`, `coat-messy`, `sweater-messy`
3. `suit-neat`, `suit-curls`, `suit-long`
4. `coat-neat`, `coat-curls`, `coat-long`
5. `sweater-neat`, `sweater-curls`, `sweater-long`

The game may be missing any of them. It offers what exists.

## The key colours

**Never draw natural skin or hair colours.** The player picks those, and the
game paints them in. Draw these colours instead, with normal shading (darker
folds, lighter highlights):

| Part | Draw it in | Hex |
|---|---|---|
| All skin: face, ears, neck, hands | Bright magenta | `#FF28FF` |
| All hair, not the eyebrows | Bright green | `#1EE632` |
| The main cloth of the garment | Golden yellow | `#FFD21E` |
| Background | Flat cyan, no shadow, no gradient | `#00FFFF` |

Green, magenta and cyan must not appear anywhere else. Yellow must not appear
on anything that should keep its own colour, such as a shirt, tie or scarf.

## Input pictures

Give these to the image generator as reference images:

- `art/student/reference.png` for the sheet (1254 × 1254)
- `art/student/reference-tired.png` for the tired picture (1254 × 1254)

They show the first student in the key colours. Use **image editing** (image
to image) if the generator has it: it keeps the poses in place. Asking for a
picture from text alone gives poses that do not match.

## Prompt for the sheet

Replace `{GARMENT}` and `{HAIR}` with a description from the lists below.

```text
Edit the reference image. Keep everything the same except the student's upper-body clothing and hairstyle.

CHANGE THE CLOTHING TO: {GARMENT}
CHANGE THE HAIR TO: {HAIR}

KEEP EXACTLY: the 3 by 3 layout, all nine poses, their positions and their sizes. The face and expression in each pose, the teal backpack with books, the blue jeans with rolled cuffs, the brown boots, the paper coffee cup, the stack of papers, the blue folder. The student always faces RIGHT.

THE NINE POSES, left to right, top to bottom: 1 holding out a coffee cup; 2 pulling the cup closer; 3 drinking with closed eyes; 4 throwing a stack of papers; 5 shouting with an open hand stretched out; 6 crouching behind a blue folder; 7 knocked back, coffee splashing; 8 cheering with one fist up; 9 kneeling, defeated, head down over the backpack.

COLOUR RULES, very important: these are flat key colours that software will replace later. ALL skin is bright magenta #FF28FF with darker and lighter magenta shading. ALL hair is bright green #1EE632 with darker and lighter green shading. The main cloth of the garment is golden yellow #FFD21E with darker and lighter yellow shading. The background is perfectly flat cyan #00FFFF. Do not use magenta, green or cyan for anything else. Do not use natural skin or hair colours.

STYLE: crisp 16-bit pixel art, chunky pixels, thick near-black outline around the whole figure and between skin, hair and cloth, cel shading in three steps, no soft edges, no blur, no glow, no drop shadow, no ground.

LAYOUT: square image, nine separate full-body figures, clear cyan space between them. No figure, hair, coat or prop touches another figure or the edge of the image. The same hairstyle, garment and body size in all nine poses.

No text, no letters, no logos, no watermark, no frames, no grid lines.
```

## Prompt for the tired picture

Use `reference-tired.png`, and also give the finished sheet of the same look
as a second reference, so that clothes and hair match.

```text
Edit the reference image. Keep everything the same except the student's upper-body clothing and hairstyle.

CHANGE THE CLOTHING TO: {GARMENT}
CHANGE THE HAIR TO: {HAIR}
They must match the second reference image exactly. Both look a little worse for wear: creased cloth, a few loose strands.

KEEP EXACTLY: the pose, position and size of the figure. The exhausted face with bags under the eyes, open mouth and one drop of sweat, one hand on the knee, the other holding a paper coffee cup, the teal backpack with books, the blue jeans with rolled cuffs, the brown boots. The student faces RIGHT.

COLOUR RULES, very important: these are flat key colours that software will replace later. ALL skin is bright magenta #FF28FF with darker and lighter magenta shading. ALL hair is bright green #1EE632 with darker and lighter green shading. The main cloth of the garment is golden yellow #FFD21E with darker and lighter yellow shading. The background is perfectly flat cyan #00FFFF. Do not use magenta, green or cyan for anything else. Do not use natural skin or hair colours.

STYLE: crisp 16-bit pixel art, chunky pixels, thick near-black outline around the whole figure and between skin, hair and cloth, cel shading in three steps, no soft edges, no blur, no glow, no drop shadow, no ground.

Square image, one full-body figure that does not touch the edges. No text, no letters, no logos, no watermark, no frame.
```

## `{GARMENT}`

| Name | Description to paste |
|---|---|
| `hoodie` | `the same yellow hoodie as in the reference, unchanged, with white drawstrings` |
| `suit` | `a second-hand suit jacket in golden yellow, one size too big, padded shoulders, sleeves slightly too long, one button closed, wide lapels. Under it a white shirt with an open collar and a loose dark red tie. The backpack straps go over the jacket. The blue jeans stay` |
| `coat` | `a puffy quilted winter jacket in golden yellow, hip length, zipped up, with thick horizontal padding, a high collar and dark grey cuffs, and a chunky dark red knitted scarf around the neck. No hat, so the hair stays visible` |
| `sweater` | `a thick college sweater in golden yellow with a round neck, ribbed hem and cuffs, two white stripes on each upper arm and a plain white shield-shaped patch without any letters on the chest. A white shirt collar shows at the neck` |

## `{HAIR}`

| Name | Description to paste |
|---|---|
| `messy` | `the same short, tousled, spiky hair as in the reference, unchanged, in bright green` |
| `neat` | `short, neatly combed hair with a clear side parting, tidy around the ears, in bright green` |
| `curls` | `a big, round, voluminous head of tight curls, about a hand's width around the head, in bright green` |
| `long` | `long straight hair that falls just past the shoulders, tucked behind the visible ear and swinging with the movement, in front of the backpack straps, in bright green` |

## Before you save a picture

Check each one, and generate it again if any answer is no:

- Are there exactly nine figures, each in the right place, all facing right?
- Is there cyan all around every figure?
- Is every hand, ear, face and neck magenta in all nine poses?
- Is all the hair green, and the garment yellow, in all nine poses?
- Is it the same garment and the same hairstyle nine times?
- Are the jeans, boots, backpack and cup still there?

Save as PNG, square, at least 1254 × 1254. A transparent background is fine
instead of cyan. Do not resize, blur or compress the pictures (no JPEG).

## Put them in the game

1. Save the pictures under the exact names, for example:

   ```text
   art/student/suit-curls.png
   art/student/suit-curls-tired.png
   ```

2. From the project folder, run (needs Python with Pillow, NumPy and SciPy):

   ```sh
   python3 tools/make_looks.py suit-curls   # or without a name, for all of them
   ```

   It removes the background, finds the nine figures, brings them to the right
   size, separates skin, hair and cloth, and writes everything the game needs
   to `assets/battle/looks/suit-curls/`. Do not edit that folder by hand.

3. Open `target/looks/suit-curls.png`. It shows the look in four colourings.
   Skin, hair and cloth must have changed everywhere, and nothing else.

4. Check the files and see the look in the game:

   ```sh
   cargo test --release -p ht_gui student_look
   cargo run --release      # New Game, "Who are you?"
   ```

### If something is wrong

| Message or problem | What to do |
|---|---|
| `no separate figure for ...` | Two figures touch, or one is missing. Generate the sheet again. |
| `it is 130% of the usual height` | That pose has the wrong size. Generate again, or accept it if the preview looks right. |
| `hardly any green hair` (or magenta, yellow) | The generator ignored the key colours. Repeat the colour rules in the prompt. |
| `no ...-tired.png` | Only a note. The look works; the student does not look exhausted when nearly beaten. |
| A hand keeps a natural colour | It was not drawn in magenta. Repaint it, or generate again. |
| A coloured rim around the figure | The background was not flat. Ask for "perfectly flat cyan, no shadow". |

## Adding another garment or hairstyle

Add its id to `garments` or `hairs` in `assets/battle/looks/looks.json`, and
its name to `assets/locales/en-US/ui.ftl` as `look-garment-<id>` or
`look-hair-<id>`. Then draw it as above. A garment also needs an entry in
`assets/data/garments.json`: its price, and who it helps or hurts against (both
lists may be empty). Without one it cannot be bought and nobody notices it. The colours to choose from are in
`looks.json`, too: a dark, a usual and a light shade each.

`python3 tools/make_looks.py --original` makes the two reference pictures
again from `assets/battle/characters`. Run it only if the first student
changes.
