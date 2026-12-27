# Rules narration. IDs and arguments are preserved in saved history.
core-mod-new-card-in-your-hand = “{ $name }” goes straight into your hand.
core-mod-new-card-hand-full-shuffled-into-your-deck = Your hand’s full. “{ $name }” goes into your discard pile.
core-actions-you-play = “{ $v0 }” · { $v1 }
core-actions-you-play-bus = “{ $v0 }” · Next movement roll { $v1 }
core-actions-you-can-travel = { $msg } → you can travel { $steps } { $v0 }.
core-actions- = ▶ { $v0 }
core-actions-you-rest = You get an early night.
core-actions-call-home = “Yeah, plenty of room here, Mum.” She tells you the dog still sleeps by your door.
core-actions-chapter-cleared-choose-a-card-to-take-with-you = Chapter complete. Pick a card to keep.
core-encounter-you-play = You play “{ $v0 }”.
core-encounter-the-system-plays = The System plays “{ $v0 }” ({ $v1 }): { $v2 }
core-encounter-you-block = You block “{ $v0 }”.
core-encounter-you-say-nothing = You say nothing.
core-encounter-boss = ⚑ { $v0 } blocks the exit. Watch for a change of tactics at half health.
core-encounter-pair = ⚔ { $v0 } brought backup. You’ll have to face { $v1 } too.
core-encounter-one-down = { $fallen } backs off. { $other } hits harder now.
core-encounter-error-only-one = There’s only one opponent left.
core-encounter-boss-single = ⚑ { $v0 } blocks the way out.
core-encounter- = ⚔ { $v0 } — { $v1 }
core-encounter-you-gather-your-thoughts-card = You draw { $drawn ->
    [one] one card
   *[other] { $drawn } cards
    }.
core-encounter-hits-you = “{ $v0 }” hits you.
core-encounter-you-beat = You beat { $v0 }!
core-encounter-wins-they-always-do = { $v0 } gets the last word.
core-encounter-you-run = You get out of there.
core-exam-correct-now-say-it-convincingly-d20-grades-vs = You remember it right. d20 { $roll } { $bonus } from grades = { $total } vs { $v0 } → { $v1 }
core-exam-that-never-happened-the-jury-looks-at-each-other-it-was = The chair checks her notes. It comes back to you too late. “{ $v0 }”
core-effects-you-have-nothing-left-to-lose-literally = You’re already sleeping rough. There’s nowhere cheaper to go.
core-effects-evicted-you-lose-your-new-home = Evicted. { $old } → { $new }
core-effects-money =   Money { $amount } → €{ $v0 }
core-effects-grades-20 =   Grades { $amount } → { $g }/20
core-effects-social-10 =   Social { $amount } → { $v }/10
core-effects-you-are-depressed-everything-takes-longer = Social has dropped to zero. You can only travel half as far until you recover.
core-effects-ects =   ECTS { $amount } → { $v }
core-effects-s-resolve =   { $name }'s resolve { $amount } → { $r }
core-effects-drew-card-s = You draw { $n ->
    [one] one card
   *[other] { $n } cards
    }.
core-effects-next-bus-roll = Next movement roll { $amount }
core-effects-rent =   Rent { $amount } → €{ $r }
core-effects-you-already-have-something-at-least-as-good = You’re better off staying put.
core-effects-police-raid-on-your-squat = The police clear the building. You have to leave.
core-turn-you-ran-out-of-time = The deadline passes.
core-banner-major = ════ { $title } ════
core-banner-minor = ══ { $title } ══
core-goal = Goal: { $goal }
core-turn-round = ── Round { $v0 } ──
core-turn-rent-is-due = Rent is due: €{ $amount }.
core-turn-debt-is-due = €{ $amount } goes towards your debt.
core-effects-debt = You still owe €{ $debt }.
store-removed = You take “{ $name }” out of your deck.
store-error-deals = No more deals this round.
store-error-money = You need at least €1 left after the deal.
store-error-deck = You need to keep at least { $count } cards.
core-turn-living-on-the = Overnight · { $v0 }
core-turn-you-feel-a-bit-better-not-depressed-anymore = You feel up to going out again. Movement is back to normal.
core-turn-you-arrive-at = You arrive at { $v0 }.
core-turn-new-law-here = “{ $v0 }” applies here. { $v1 }
core-turn-the-system-s-turn = ── The System’s turn ──
core-turn-the-system-plays = The System plays “{ $v0 }”. { $v1 }
core-turn-the-police-found-you = The patrol catches up with you.
core-encounter-prepares = { $v0 } prepares “{ $v1 }”: { $v2 }
core-encounter-you-are-back-at = You’re back at { $v0 }.
core-effects-new-home-at-rent = You move in. { $v0 } at { $v1 } · Base rent €{ $v2 }
core-effects-appears-at =   { $v0 } appears at { $v1 }.
core-effects-you-end-up-at =   You end up at { $v0 }.
core-turn-the-politician-passes-a-law-at = The council approves “{ $v1 }” at { $v0 }. { $v2 }
core-turn-the-police-are-at = The patrol is at { $v0 }.
core-peek-empty = Your draw pile is empty. The next draw shuffles your discards.
core-peek-revealed = You can see the next { $count ->
    [one] card
   *[other] { $count } cards
    } until you draw.
core-movement-label = Movement
core-bus-label = Bus
core-movement-roll = { $kind }: rolled { $roll }{ $season }{ $bonus }{ $condition }
core-movement-season = , season { $bonus }
core-movement-bonus = , bonus { $bonus }
core-movement-depressed = , halved while Social recovers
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
core-jury-nods = the jury nods
core-jury-frowns = the jury looks unconvinced
core-actions-error-you-can-only-play-cards-like-this-before-rolling-the-bus = Play this card before you roll for movement.
core-actions-error-can-only-be-played-in-an-encounter = Save “{ $v0 }” for an encounter.
core-actions-error-not-the-time-to-roll-the-bus = You can’t roll for movement right now.
core-actions-error-you-can-t-reach-from-here = You can’t reach “{ $node }” from here.
core-actions-error-there-is-nothing-to-choose-right-now = There’s nothing to choose right now.
core-actions-error-you-can-t-do-that-right-now = You can’t do that right now.
core-actions-error-nothing-to-choose = Nothing to choose.
core-encounter-error-you-are-not-in-an-encounter = You can only do that during an encounter.
core-encounter-error-invalid-card-choice = Pick a card from your hand.
core-encounter-error-you-can-use-at-most-modifiers = You can use at most { $v0 } modifiers.
core-encounter-error-pick-an-action-or-help-card-first-modifiers-go-with-it = Pick your action or help card first, then add modifiers.
core-encounter-error-isn-t-a-roll-modifier = “{ $v0 }” doesn’t change your roll.
core-encounter-error-help-cards-don-t-roll-so-modifiers-would-be-wasted = Help cards skip the roll. Save your modifiers.
core-exam-error-there-is-no-exam-right-now = There’s no exam in progress.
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
core-injury-hurt = You’ll start the next battle with { $health }/{ $full } health.
core-injury-healed = You’re back up to { $health }/{ $full } health.
core-actions-hospital = After four hours in the waiting room, you get ten minutes with a doctor. You keep the receipt for the insurance.
core-status-home = { " @ " }{ $place }
core-travel-mode-error-before-travelling = Choose how you want to get there first.
core-travel-mode-error-no-transit = This map has no saved public transport routes.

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
discourse-separate-cards = Each card costs one action. Play them one at a time.
discourse-roll-first = No actions left. End your turn.
discourse-enemy-plan = They’ll play { $count ->
    [one] one card
   *[other] { $count } cards
    } when you end your turn.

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

discourse-impounded = The police will return your first card next round.
discourse-stolen = { $effect } · stole { $n } shield
discourse-phase = { $effect } · viva begins with { $n } shield
discourse-phase-appealed = { $effect } · Appeal denied the Viva shield
discourse-second-wind = { $effect } · the second phase begins
discourse-healed = { $effect } · recovers { $n }
discourse-ignored = They’ve heard that one. No effect.
discourse-hangover = { $effect } · attacker gains { $n } Weak
discourse-silence = { $effect } · inflicts { $n } Weak
twist-file = File
twist-file-rule = Keep 1 file for Appeals (max 3)
twist-appeal = Appeal
twist-appeal-rule = Spend all files for +2 each on the first hit
twist-espresso = Espresso
twist-espresso-rule = Each attack gives your next hit +1 this turn · 1 Weak next round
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
deck-mixed-hint = Try Guard or Expose first. Either makes your next hit stronger this turn.
deck-paperwork-name = Law
deck-paperwork-hint = Save up to 3 files. An Appeal spends them all for +2 damage each.
deck-caffeine-name = Computer Science
deck-caffeine-hint = Play Espresso before a Double to boost both hits. Recover clears the debt.
deck-union-name = Social Work
deck-union-hint = Recruit up to 2 classmates. Each gives you 1 shield per round and adds 1 to Rally.

core-garment-bought = You change behind the rack. You leave wearing “{ $name }”.
core-impression-good = { $enemy } approves of your outfit ({ $name }). You gain { $shield } shield.
core-impression-bad = { $enemy } frowns at your outfit ({ $name }) and gains { $shield } shield.
