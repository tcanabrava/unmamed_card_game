This is a Card + Dice Game.
The idea of the game is that you are a Student from a third world country that just moved to an expensive city. think about Luxembourg, Munich, London.
The game happens in 4 `Seasons`:
Summer, Autumn, Winter, Spring, the graphics should reflect that

Game Design:
The game happens within the map of the city, the only "player view" is the map.
there is a Graph that connects the city important bits, such as `Restaurant`, `University`, `Abandoned Buildings`, `Residence`, etc. 

Each 10 rounds, the game moves one `Season`, if the player manages to finish all of them, another one appears: 
`Final Exam`.

Playability:
  The student needs to handle:
    - Money
    - Grades
    - Social Life

  Each one of those are points,
  If the student lacks money, he is kicked out of the house and needs to find a cheaper place to live (or invade an abandoned place)
  If the student lacks grades, he can be expelled from university and will have to go back home.
  If the student lacks social life, he can become depressed, taking more time to do their turns.

Each level the student conquers, he gets a random card to increase his cards, the cards can be:
  Play Cards:
    - Each card has an explanation, and two possible outcomes, a good one and a bad one.
    - The Player can use modifiers to increase the dice roll and go to the good one
    - The enemy also can use modifiers to increase the dice roll.
  Help Cards:
    - Special cards without bad outcomes

Enemies:
  - Bad Professors:
    - On a Level, the professor uses "You are Late", that is refuted by "The bus was cancelled"
  - Expensive Restaurants
  - Politicians
  - Police
  - Agressive Drunks
  - etc

Humor Style:
Dark. The idea is that the person should feel how hard is to live on an expensie city being an student without money to handle life.

Jokes should be Country Specific, on this case, Luxembourg.
Cards / Jokes should be done in Json so it's easy for me to extend.

The Player has X rounds to make to the final exams before giving up and abandoning his studies.
each reason for abandonment should have a dark joke about it:
- "And is now living below the red bridge in Paffenthal"
- "And became a hipster and now sells expensive coffe for other students"
- etc.

Definitions:
A Round is a Movement (to one of the connected nodes) Plus the action that the node indicates (class, enemy, rest, etc).

A Season is 10 rounds.

A Level is the current map.

There is one map per season *but the student might be stuck on the previous map while the season advances*, he will need to try to do things faster / without getting everything.

The action is what happens on the node:
- He can invade an abandoned building
- He can try to steal food
- He can try to argue with a professor
- He can try to talk to the police to let it go

All of those actions are decided by his deck of cards, that are going to be used in a battle, pokemon style. but the cards are chats or actions, not an animal fight.

The enemies are things happening on the Nodes. they can be a University Colleague trying to boycott him, a Mean Girl being mean, a police asking him to move out because he can't live there, etc.

Cards:
 Each card has a difficulty from 1 to 20, this is where the dice comes from. Pick up a card, Roll a D20, figure out if you won or not.
 Modifiers are also cards, but they don't have an autcome, they just change the dice results.

Starting Deck: 
not decided.
Hand size: initial: 5, maximum 10.
draw: one card each round
discard: used cards are discarded, when the hand is finished, shuffle, re-draw.

Resources:
- Final Exam: if you are able to roll against all odds, you face your master's dissertation. you need to use a new deck based on new cards about things that happened in your life on the game. if you remember everything, you win.

Endings Chosen: based on a random pool divided by the type of loss.

Stats interact: maybe, I'm not sure. I need to test.

Sesons affects gameplay. 
For example: Winter means heating costs and a dice penalty for being late, Summer brings tourist prices and empty campus, Autumn is when rent is set. Also note the Luxembourg academic year starts in autumn, so starting in Summer only works if it’s an “arrival / finding a flat” season.

5. Luxembourg details worth using
The University of Luxembourg is mostly in Belval (Esch-sur-Alzette), not the city. Commuting there is good material for jokes and map connections.
Public transport has been free since 2020, so the running joke could be “the bus is free, the room costs your kidney,” and “the bus was cancelled” works well with it.
It’s spelled Pfaffenthal, and the red bridge is the Pont Grande-Duchesse Charlotte.
Possible nodes: Gare, Kirchberg (banks/EU), Grund, Cloche d’Or, Belval, the border towns (Thionville/Trier/Arlon for “cheaper housing”).
Language: jokes about three official languages plus English and Portuguese. Game text is in english, translations will come using bevy-yardspinner.

6. JSON / data
Define a schema for cards, enemies, endings, map nodes/edges, season modifiers and events, using stable ids so cards can refer to each other (e.g. "counters": "you_are_late").
Validate the files at startup with clear error messages, since you’ll be editing them by hand. Bevy asset hot-reload would let you tweak them without restarting.
7. Technical
Add the missing dependencies: serde (with derive) and serde_json, plus rand, with a fixed seed option so you can reproduce bugs and balance runs.
Add the usual Bevy dev profile ([profile.dev.package."*"] opt-level = 3) or debug builds will be very slow.
Screens you’ll need: main menu, HUD with the three stats, hand/card UI, encounter/dice screen, season transition, ending screen. Also decide on save/load, audio and seasonal art assets.
Set an MVP scope, e.g. one season, about 6 nodes, about 15 cards and 3 enemies. Then add the rest.
