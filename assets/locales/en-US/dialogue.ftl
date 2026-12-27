# Story prose. Variables are Fluent arguments, not string replacements.
arrival-0-speaker = Gare Centrale
arrival-0-title = Last stop.
arrival-0-body = The driver helps you down with your suitcase. You pat your coat pocket for the university letter. Still there.
arrival-0-action = Find the student desk
arrival-1-speaker = Student services
arrival-1-title = “May I see your admission letter?”
arrival-1-body = { $barriers }
arrival-1-action = Check my phone
arrival-1-note = The four countries in this story are fictional.
arrival-2-speaker = A text from your friend
arrival-2-title = “You here yet?”
arrival-2-body = “I’ve made up the couch. Try to see a couple of rooms today. They go fast.”

    You’ve got €{ $money }. Roll the die to see how far you can go.
arrival-2-action = Look for a room
opening-rooms-speaker = A text from your friend
opening-rooms-title = “Go on, have a look.”
opening-rooms-body = A gold ring marks a room you can visit today. Click the pin, then Travel here to go to the viewing.
opening-far-speaker = A text from your friend
opening-far-title = “Bit of a hike, isn’t it?”
opening-far-body = You can’t reach a viewing today. Pick a stop with a ring to get closer, then try again next turn.
opening-skip = Press Esc to skip the intro
moment-0-speaker = Your room
moment-0-title = A key of your own
moment-0-body = You unpack the suitcase. It takes about three minutes. You spend a good ten deciding where to put the empty case.
moment-0-action = Head to class
moment-1-speaker = Outside the lecture hall
moment-1-title = The exam timetable
moment-1-body = Someone’s written “Good luck” in the margin. Underneath, in your friend’s handwriting, “Especially on Thursday.”
moment-1-action = Check Thursday
moment-2-speaker = From your supervisor
moment-2-title = Re: Chapter two
moment-2-body = “How sensitive are your results to the choice of sample? Please include the figures in your next draft.”
moment-2-action = Open final_final_7
moment-3-speaker = Your first encounter
moment-3-title = What do you say?
moment-3-body = Check the next move from { $enemy } before you answer.

    Click a card to read it, then click again to play. You normally get three actions per round.
moment-3-action = Take a look
moment-4-speaker = Dissertation defence
moment-4-title = “Whenever you’re ready.”
moment-4-body = The chair sets a glass of water in front of you. Pick the answer you remember. Each correct answer earns a d20 roll to convince the jury.
moment-4-action = Take a sip

# In Routes these three decks belong to people offering a place to sleep.
# The flatmate
route-intent-steal-credit-name = My Couch
route-intent-steal-credit-text = I carried that thing up four flights of stairs. I get a say in who sleeps on it.
route-intent-skip-meeting-name = Missed Calls
route-intent-skip-meeting-text = I rang you three times. I thought you’d found somewhere else.
route-intent-group-ignores-you-name = House Chat
route-intent-group-ignores-you-text = I put it to the others. So far I’ve got two thumbs down and a picture of a cat.
route-intent-deadline-changed-name = Early Start
route-intent-deadline-changed-text = I’m on at six tomorrow. You’ll have to be out when I leave.
route-intent-firm-reply-name = House Rules
route-intent-firm-reply-text = Last time you said one night, you were here long enough to get post.

# Hostel reception
route-intent-missing-document-name = Booking Number
route-intent-missing-document-text = That’s your payment receipt. The booking number starts with an H.
route-intent-come-back-monday-name = Late Check-in
route-intent-come-back-monday-text = Reception closes at ten. After that you’ll need the door code.
route-intent-waiting-list-name = No Vacancies
route-intent-waiting-list-text = There’s a school trip in tonight. Even the teachers are in bunks.
route-intent-renewal-pending-name = One Night Only
route-intent-renewal-pending-text = I can put you down for tonight. You’ll need to check out again by nine.
route-intent-wrong-form-name = Wrong Hostel
route-intent-wrong-form-text = Look at the address on your booking. That’s our place in Vianden.

# The hotel manager
route-intent-bank-guarantor-name = Card on File
route-intent-bank-guarantor-text = We require a credit card in the guest’s own name.
route-intent-damp-is-normal-name = Garden View
route-intent-damp-is-normal-text = The window does open. You’ll need to move the wardrobe a little.
route-intent-three-months-deposit-name = Payment in Advance
route-intent-three-months-deposit-text = I’m afraid the full amount is due at check-in.
route-intent-forty-in-the-queue-name = Last Room
route-intent-forty-in-the-queue-text = We have one suite left. I have another guest on hold for it.
route-intent-only-luxembourgish-name = Local Rate
route-intent-only-luxembourgish-text = That rate is reserved for residents. May I see proof of your address?
