# Rules narration. IDs and arguments are preserved in saved history.
core-mod-new-card-in-your-hand = New card: “{ $name }” (in your hand).
core-mod-new-card-hand-full-shuffled-into-your-deck = New card: “{ $name }” (hand full, shuffled into your deck).
core-actions-you-play = You play “{ $v0 }”. { $v1 }
core-actions-you-play-bus = You play “{ $v0 }”: bus { $v1 }.
core-actions-you-can-travel = { $msg } → you can travel { $steps } { $v0 }.
core-actions- = ▶ { $v0 }
core-actions-you-rest = You rest.
core-actions-call-home = You tell them the flat is huge. They tell you the dog still sleeps by your door.
core-actions-chapter-cleared-choose-a-card-to-take-with-you = Chapter cleared! Choose a card to take with you.
core-encounter-you-play = You play “{ $v0 }”.
core-encounter-the-system-plays = The System plays “{ $v0 }” ({ $v1 }): { $v2 }
core-encounter-you-block = You block “{ $v0 }”.
core-encounter-you-say-nothing = You say nothing.
core-encounter-boss = ⚑ { $v0 } blocks the way out. At half health the rules change.
core-encounter-pair = ⚔ { $v0 } and { $v1 } are in this together.
core-encounter-one-down = { $fallen } has had enough. { $other } takes it personally.
core-encounter-error-only-one = There is nobody else to aim at.
core-encounter-boss-single = ⚑ { $v0 } blocks the way out.
core-encounter- = ⚔ { $v0 } — { $v1 }
core-encounter-you-gather-your-thoughts-card = You gather your thoughts (+{ $drawn } { $drawn ->
    [one] card
   *[other] cards
    }).
core-encounter-hits-you = “{ $v0 }” hits you.
core-encounter-you-beat = You beat { $v0 }!
core-encounter-wins-they-always-do = { $v0 } wins. They always do.
core-encounter-you-run = You run.
core-exam-correct-now-say-it-convincingly-d20-grades-vs = Correct. Now say it convincingly — d20: { $roll } { $bonus } grades = { $total } vs { $v0 } → { $v1 }
core-exam-that-never-happened-the-jury-looks-at-each-other-it-was = That never happened. The Jury looks at each other. (It was: “{ $v0 }”)
core-effects-you-have-nothing-left-to-lose-literally = You have nothing left to lose. Literally.
core-effects-evicted-you-lose-your-new-home = EVICTED. You lose your { $old }. New home: { $new }.
core-effects-money =   Money { $amount } → €{ $v0 }
core-effects-grades-20 =   Grades { $amount } → { $g }/20
core-effects-social-10 =   Social { $amount } → { $v }/10
core-effects-you-are-depressed-everything-takes-longer =   Social hit zero. Bus movement is halved until you recover.
core-effects-ects =   ECTS { $amount } → { $v }
core-effects-s-resolve =   { $name }'s resolve { $amount } → { $r }
core-effects-drew-card-s =   Drew { $n } card(s).
core-effects-next-bus-roll =   Next bus roll { $amount }
core-effects-rent =   Rent { $amount } → €{ $r }
core-effects-you-already-have-something-at-least-as-good =   You already have something at least as good.
core-effects-police-raid-on-your-squat =   Police raid on your squat!
core-turn-you-ran-out-of-time = You ran out of time.
core-banner-major = ════ { $title } ════
core-banner-minor = ══ { $title } ══
core-goal = Goal: { $goal }
core-turn-round = ── Round { $v0 } ──
core-turn-rent-is-due = Rent is due: €{ $amount }.
core-turn-debt-is-due = The debt collector takes €{ $amount }.
core-effects-debt = What you couldn’t pay is now debt: €{ $debt }.
store-removed = Gone for good: “{ $name }”.
store-error-deals = No more deals this round.
store-error-money = You can’t afford that and stay housed.
store-error-deck = You need more than { $count } cards to throw one away.
core-turn-living-on-the = Living on the { $v0 }:
core-turn-you-feel-a-bit-better-not-depressed-anymore = You feel a bit better. Not depressed anymore.
core-turn-you-arrive-at = You arrive at { $v0 }.
core-turn-new-law-here = New law here: “{ $v0 }”. { $v1 }
core-turn-the-system-s-turn = ── The System's turn ──
core-turn-the-system-plays = The System plays “{ $v0 }”: { $v1 }
core-turn-the-police-found-you = The Police found you.
core-encounter-prepares = { $v0 } prepares “{ $v1 }”: { $v2 }
core-encounter-you-are-back-at = You are back at { $v0 }.
core-effects-new-home-at-rent =   New home: { $v0 } at { $v1 } (rent €{ $v2 }).
core-effects-appears-at =   { $v0 } appears at { $v1 }.
core-effects-you-end-up-at =   You end up at { $v0 }.
core-turn-the-politician-passes-a-law-at = The Politician passes a law at { $v0 }: “{ $v1 }”. { $v2 }
core-turn-the-police-are-at = The Police are at { $v0 }.
core-peek-empty = Nothing left to peek at. The discard will be shuffled when you draw.
core-peek-revealed = You can look at the next { $count } cards until your next draw.
core-movement-label = Movement
core-bus-label = Bus
core-movement-roll = { $kind }: rolled { $roll }{ $season }{ $bonus }{ $condition }
core-movement-season = , season { $bonus }
core-movement-bonus = , bonus { $bonus }
core-movement-depressed = , halved (depressed)
core-movement-travel = { $roll } → you can travel { $count } { $unit }.
core-movement-points = { $roll } → { $count } movement points
core-movement-unit = { $count ->
    [one] movement point
   *[other] movement points
    }
core-stop-unit = { $count ->
    [one] stop
   *[other] stops
    }
core-action-roll = d20: { $roll }{ $modifiers }{ $counter }{ $system } = { $total } vs { $difficulty } → { $result }{ $natural }
core-roll-success = SUCCESS
core-roll-fail = FAIL
core-natural-twenty = { " " }(natural 20!)
core-natural-one = { " " }(natural 1)
core-exam-roll = { $roll } { $bonus } from grades = { $total }. Needed { $target }: { $reaction }.
core-jury-nods = the Jury nods
core-jury-frowns = the Jury frowns
core-actions-error-you-can-only-play-cards-like-this-before-rolling-the-bus = You can only play cards like this before rolling the bus.
core-actions-error-can-only-be-played-in-an-encounter = “{ $v0 }” can only be played in an encounter.
core-actions-error-not-the-time-to-roll-the-bus = Not the time to roll the bus.
core-actions-error-you-can-t-reach-from-here = You can't reach '{ $node }' from here.
core-actions-error-there-is-nothing-to-choose-right-now = There is nothing to choose right now.
core-actions-error-you-can-t-do-that-right-now = You can't do that right now.
core-actions-error-nothing-to-choose = Nothing to choose.
core-encounter-error-you-are-not-in-an-encounter = You are not in an encounter.
core-encounter-error-invalid-card-choice = Invalid card choice.
core-encounter-error-you-can-use-at-most-modifiers = You can use at most { $v0 } modifiers.
core-encounter-error-pick-an-action-or-help-card-first-modifiers-go-with-it = Pick an action or help card first; modifiers go with it.
core-encounter-error-isn-t-a-roll-modifier = “{ $v0 }” isn't a roll modifier.
core-encounter-error-help-cards-don-t-roll-so-modifiers-would-be-wasted = Help cards don't roll, so modifiers would be wasted.
core-exam-error-there-is-no-exam-right-now = There is no exam right now.
core-exam-error-no-such-answer = No such answer.
core-actions-error-no-such-card = No such card.
core-actions-error-no-such-option = No such option.
core-do-nothing = Do nothing
core-card-action = { $name } [d20 ≥ { $difficulty }]
core-card-help = { $name } [help]
core-card-modifier = { $name } [roll { $roll }, bus { $bus }]
core-card-modifier-roll = { $name } [roll { $roll }]
core-card-modifier-bus = { $name } [bus { $bus }]
core-status = Round { $round }/{ $deadline } · { $season } · €{ $money }{ $debt } · Grades { $grades }/20 · Social { $social }/10{ $injury } · ECTS { $ects } · { $housing }{ $home }{ $condition }
core-status-debt = { " (debt €" }{ $debt })
core-status-injury = {" "}· Health { $health }/{ $full }
core-injury-hurt = That will hurt for a while: { $health }/{ $full } health in the next battle.
core-injury-healed = You feel better: { $health }/{ $full } health.
core-actions-hospital = Four hours in the waiting room, ten minutes with a doctor. The insurance will pay it back. Eventually.
core-status-home = { " @ " }{ $place }
core-travel-mode-error-before-travelling = Choose travel mode before travelling.
core-travel-mode-error-no-transit = No cached transit connections for this map.

discourse-hit = { $damage } HP lost · { $blocked } blocked
discourse-shield = Shield +{ $power }
discourse-chain = { $effect } · Next hit +{ $bonus } this turn
discourse-bonus-shield = { $effect } · Shield +{ $shield }
discourse-surcharge = { $effect } · Surcharge included
discourse-first-hit = { $effect } · includes +{ $bonus } on first hit
discourse-growth = Grit +{ $power } attack each future round
discourse-search = Rush +{ $power } attack this turn
discourse-roll = D4 · { $count ->
    [one] 1 action this turn
   *[other] { $count } actions this turn
    }
discourse-separate-cards = Play each card separately for one action.
discourse-roll-first = No actions left. End your turn.
discourse-enemy-plan = The opponent is preparing { $count } cards. Defend before ending your turn.

discourse-card-label = { $name } · { $kind } { $power }
discourse-kind-attack = Attack
discourse-kind-defense = Guard
discourse-kind-power-trip = Grit
discourse-kind-web-search = Rush

discourse-you = You
discourse-play = { $actor }: { $card } · { $effect }
discourse-kind-expose = Expose
discourse-expose = Next opposing hit −{ $power }
discourse-kind-double = Double strike ×2 at
discourse-kind-cash = Cash in all shield plus

discourse-impounded = Police return the first card next round.
discourse-stolen = { $effect } · stole { $n } shield
discourse-phase = { $effect } · viva begins with { $n } shield
discourse-phase-appealed = { $effect } · Appeal denied the Viva shield
discourse-second-wind = { $effect } · the second phase begins
discourse-healed = { $effect } · recovers { $n }
discourse-ignored = Said already. Nothing happens.
discourse-hangover = { $effect } · attacker gains { $n } Weak
discourse-silence = { $effect } · inflicts { $n } Weak
twist-file = File
twist-file-rule = Keep 1 file for Appeals (max 3)
twist-appeal = Appeal
twist-appeal-rule = Spend all files for +2 each on the first hit
twist-espresso = Espresso
twist-espresso-rule = Attacks bank +1 this turn · 1 Weak next round
twist-recover = Recover
twist-recover-rule = Clear Weak and all pending debt
twist-credit = Credit
twist-credit-rule = +2 shield now · 1 Weak next round
twist-plagiarise = Plagiarise
twist-plagiarise-rule = Steal up to 2 shield before this move
twist-recruit = Recruit
twist-recruit-rule = Gain 1 ally (max 2) · 1 shield each round per ally
twist-rally = Rally
twist-rally-rule = +1 on the first hit per ally · keep allies

deck-mixed-name = Liberal Arts
deck-mixed-hint = Guard or Expose before attacking. Keep your options open.
deck-paperwork-name = Law
deck-paperwork-hint = File up to 3 documents. Appeal spends them for +2 damage each.
deck-caffeine-name = Computer Science
deck-caffeine-hint = Espresso boosts both hits of a Double. Recover clears the debt.
deck-union-name = Social Work
deck-union-hint = Recruit up to 2 classmates. Each adds 1 to Rally and 1 shield per round.

core-garment-bought = You change behind the rack and leave your old clothes in the box. New: { $name }.
core-impression-good = { $enemy } looks at your { $name } and takes you seriously. { $shield } shield for you.
core-impression-bad = { $enemy } looks at your { $name } and stops listening. { $shield } shield for them.
