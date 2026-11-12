# Card catalog

The catalog has 72 student cards: 43 Actions, 18 Help cards and 11 Modifiers.
Enemies use 40 intent cards. Card text stays in `assets/data/cards.json` and
`enemy_cards.json`; Fluent translations override the same stable content IDs
used by existing cards. No card text is embedded in Rust.

## How new cards enter a run

Starting decks remain twelve cards, with the four fictional countries' support
and funding differences preserved. Winning encounters awards a random card from
that enemy's themed reward pool. Clearing a chapter still offers three cards
from the full student catalog.

Every student card has a starting-deck or encounter-reward source; none requires
waiting for a chapter draft to become available. Every enemy intent is used in
an encounter deck and has at least one specialist Action counter. These are
checked by `ht_core/tests/card_catalog.rs`.

## New choices

| Situation | Examples | Decisions |
| --- | --- | --- |
| Housing and paperwork | The Entire Email Chain, Photos from Moving Day, Apply Together, Put That in Writing | Counter document/deposit demands; choose small reliable answers or stronger replies with money/social risks. |
| Class and group work | Open Version History, Send the Minutes, Show Your Working, Rehearse in the Empty Room | Counter stolen work or changed deadlines; earn small academic benefits while answering. |
| Thesis | The Signed Proposal, Agree on the Next Revision, One Specific Question | Trade safer small replies for stronger, riskier resolve damage. |
| Food and money | Keep the Receipt, Just Tap Water, Separate Bills, Please, Trade, Do Not Buy | Challenge specific charges, recover small amounts, or risk a bigger bill. |
| Social encounters | Ask About the Dog, That Was Not the Agreement, Save a Place in the Queue | Deflect, draw another option, or make a difficult strong reply. |
| Support | There Is Enough Soup, Someone Comes With You, The Spare Charger, A Student One Year Ahead | Guaranteed outcomes: recovery, card draw, help with resolve, or a peek at the next two cards. Some cost money. |
| Preparation | You Know the Way on Foot, A Practised Commute, The Folder with the Coloured Tabs | Choose movement-only strength or a flexible bonus that could be saved for an encounter. |

The expansion adds 39 student cards (26 Actions, 10 Help, 3 Modifiers) and twelve
intents, including a local-salary guarantor demand, a changed deadline, a wrong
form, an unannounced quiz, a broken projector, printer trouble and thesis scope
creep. Existing enemy resolve, patience, victory/loss rewards and starting decks
are unchanged. The new intents vary what must be answered, not the number of
exchanges allowed.

Adding card and enemy data changes the save compatibility signature. Start a new
run for this catalog; existing campaign unlocks remain available. Developer
playtest fixtures should be regenerated with `--prepare-playtests`.

Card names and types stay visible while the body scrolls, so longer outcomes and
counter lists fit the playing-card frame. This also accommodates translations
that need more space.

Peek effects preserve the largest prefix already revealed, without adding their
counts together. A two-card peek after a three-card peek keeps those three visible;
an actual draw still ends the reveal.

## Regression sample

A Smart-bot comparison on Normal, using the same seeds 0–999 and the unchanged
baseline starting deck, completed all 1,000 runs before and after this expansion.
Graduations were 54 before and 39 after; broke endings fell from 168 to 122, while
burnout rose from 343 to 382. The bot does not play the GUI nationality campaigns
or model player discovery through fog. These are regression measurements, not
human win-rate or enjoyment estimates. The expanded pools still need human
playtesting; starting resources were not retuned to fit this sample.
