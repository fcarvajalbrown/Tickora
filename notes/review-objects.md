# Review of the working objects, steps 10 to 13

Range 14d0e71..a8befe9. Each claim was then checked by a second reader. Nothing was run.

## What was done with each

Each mend has a test that failed before it. The pinned hashes of the levels with a door changed, for two reasons. This was measured by taking each change out again and running the tests:

- A door now also remembers who shuts it (`shut_by`), and that is hashed. This alone explains `SAME_WANDER`, `SAME_WALK` and `SAME_SCRIPTS`: without it in the hash their old values come back.
- Use now turns a waiting door back, where it did nothing before. Both hashes of `SAME_WALKERS` changed for this reason too: their old values come back only when both changes are taken out.

A second review then found two more faults, both mended with no pinned hash changed:

| Fault | Cause | Mended |
| --- | --- | --- |
| A sound played again or stopped in the tick after its last one never raised `finished` | `finished` came only from `step`, and `act` had set the ticks back to 0 before it ran | `act` raises it for a sound that is over. `a_sound_played_again_the_moment_it_is_over_has_finished_each_time` |
| A slow door jams on a player who leans on the side it turns away from | He comes to rest 0.503 cm deep in the leaf, a little more than the 0.5 cm of `TOUCHING`. A slow leaf turns less than that difference in a tick, so its next step still met him and it waited for good | Somebody holds a leaf only when the step brings it nearer to him. `a_slow_door_opens_before_a_player_who_leans_on_it`, `a_slow_door_goes_on_when_a_player_stops_leaning_on_it` |

| Claim | Done |
| --- | --- |
| doors 0 | Mended: Use turns a waiting door back. `use_turns_a_waiting_door_back_so_nobody_is_shut_in` |
| doors 1 | Not so, nothing changed in the code. Played instead of read: the door waits and the player keeps his place to the last digit. Why the push that was read from the code does not happen was not traced. `a_slow_door_waits_for_a_player_who_stands_still_and_never_pushes_him`: 75 cases with 2, 10 and 60 seconds, he is not moved at all |
| doors 2 | Mended as suggested. `a_wide_leaf_does_not_jump_over_a_small_loose_thing_at_its_tip` |
| state 0 | Mended: noises are kept, hashed and saved while a note stops the world. The README says when to pour the oil. `a_noise_made_just_before_a_note_opens_is_heard_once_it_is_closed` |
| state 1, promises 2 | One fault, mended with one guard in `use_object`. `an_ending_closes_the_note_and_none_opens_after_it` |
| promises 0 | Mended: `shut_by` in the state of a door. `the_event_of_a_shut_door_says_who_shut_it` |
| promises 1 | The test now has a trigger and a door that swings. It fails when the guard of `look_around` is taken away |
| promises 3 | The test runs both ways and looks at the events |
| promises 4 | Mended: `is_shut_now`. `a_door_told_to_open_and_shut_at_once_is_heard_twice` |
| promises 5 | Mended: `finished` comes one tick later. `a_sound_is_listed_for_as_many_ticks_as_it_lasts` |

## doors 0: confirmed, blocks

`crates/tickora-objects/src/door.rs:364`

A door that waits for something in its way refuses Use, so it can never be turned back by hand. If whatever blocks it cannot leave, the door is jammed for good and the player can be shut in. notes/overnight-decisions.md line 1099 logs 'nothing until it is free' as an open choice, but does not record that it can make a level unwinnable. The script actions `shut` and `toggle` do turn a waiting door back; only the player cannot.

**Scenario.** Case 1, the player: a closet 130 cm wide and 175 cm deep. The door is default except opens_to 90, and swings into the closet. Doorway at x=0, hinge at y=+65, back wall at x=-175. The player walks in, stands at (-140,-30) outside the sweep and shuts the door. He moves to (-125,30), behind where the leaf will swing, looks at the door and presses Use (it is within 130 cm). The leaf turns to about 56 degrees, meets him and waits. A flood search of the geometry (player radius 35, 3 cm grid, 2 degree steps) shows he can only let it reach about 60 degrees. The gap from the leaf tip to the back wall is then about 62 cm and he needs 70. Every further Use only logs 'cannot be used: something is in the doorway', so he is trapped for good. Case 2, a loose thing: a door is being shut and a loose crate is in the sweep near the frame. The leaf stops with a gap under 70 cm. meets_a_loose_thing stays true every tick and Use cannot reopen it. Neither the player nor the crate can be reached through the gap, so the door is stuck half shut.

**Checked.** door.rs:350 refuses Use whenever before.waits is true, and offer() (line 293) shows only a notice. step() retries towards the same goal every tick, so waits stays true while the obstacle stays. The script actions in act() (lines 401-419) have no such check, and swing_to clears waits. I recomputed the closet case: the player at (-140,-30) stays 39 cm from the leaf all through the shutting, so he can shut it. At (-125,30) the opening leaf meets him at about 58 degrees. The furthest corner behind it, (-140,30), only lets it reach about 61 degrees. The gap from leaf tip to back wall is then about 62 to 65 cm, and he needs 70. One nuance: when he first backs into the corner the leaf advances for a tick or two with waits false, and a Use on exactly that tick would turn it. Once he is in the corner there is no way out. The loose-crate case follows from the same code: meets_a_loose_thing stays true and Use stays refused. The decisions log lists 'nothing until it is free' against 'turns the door back' as open, but does not mention that the player can be trapped. The test at doors.rs:192-206 only covers an obstacle that leaves.

**Mend.** Remove the before.waits entry from why_not in act_used, so Use falls through to swing_to(!before.opening), which already clears waits. In offer(), drop the waits branch so the prompt offers 'shut the door' or 'open the door'. Update the notice assertion in a_door_waits_for_whoever_is_in_the_way_and_then_goes_on and the prompt row in objects.md. Add a test that Use turns a waiting door back. The walking test with recorded hashes presses Use at random, so SAME_WALKERS and SAME_WANDER will probably need recording again. Update the open row in notes/overnight-decisions.md with the new choice and the trapping reason; it stays open for Felipe.

## doors 1: confirmed, should-fix

`crates/tickora-objects/src/door.rs:149`

A slow door does not wait for the player; it pushes him along. `meets` allows 0.5 cm of overlap (TOUCHING). In the same tick the character mover pushes him out of the leaf and leaves linear_slop (0.5 cm) of clearance. While the leaf moves less than about 0.5 cm a tick at the contact point, the overlap never passes the allowance, so `waits` never becomes true. The design (line 207) says a step that would push into the player waits.

**Scenario.** A gate with width 130, opens_to 96 and swing_time 10 (allowed up to 60). At 100 cm from the hinge the leaf moves at most about 0.42 cm a tick. A player stands still in the sweep with no input. Each tick the leaf enters him by less than 0.5 cm, solve_planes moves him out, and the leaf advances again. He is carried across the room until a wall pins him, and only then does the door wait. With a shaft or ledge beside the gate he is pushed over it without touching a key: CharacterMovement::fence returns None when his velocity is zero, so the ledge check does not hold him. The existing tests only use fast doors, which step more than 0.5 cm near the player. Found by reading the code, not by running it.

**Checked.** meets() (line 153) only reports a player whose distance to the leaf is under radius - 0.5 cm. move_things then places the solid leaf, and the character steps afterwards (Walker::step in tests/doors.rs shows this order). collide_mover_and_hull gives a plane when distance <= radius, and solve_planes adds linear_slop (0.005 m), so he is moved out to about 0.5 cm of clearance even with no input. The leaf therefore starts each tick with 0.5 cm of clearance plus 0.5 cm of allowance. The pushing happens up to about 1 cm a tick at the contact point, twice what the claim says. For width 130, opens_to 96, swing_time 10 I computed at most 0.42 cm a tick at 100 cm from the hinge, so waits never becomes true until something pins him. A default door also does this in its first ticks (0.31 and 0.91 cm at 100 cm). CharacterMovement::fence returns None at zero velocity, and the push does not add velocity, so the ledge check gives no protection. objects.md says a step that would push into the player waits. No test covers a slow door against a real CharacterMovement. Established by reading; not run.

**Mend.** In is_free_between, make a standing one block the step when the new leaf is nearer than his full radius AND nearer than the leaf was at the start of the step. Keep the existing radius - TOUCHING check as well. The leaf then stops before the mover has any overlap to push out, while a leaf turning away from someone leaning on it is still free to move. Add a Walker test with swing_time 10 and no input that asserts the feet do not move and waits becomes true. The recorded walker hashes will probably change.

## doors 2: confirmed, minor

`crates/tickora-objects/src/door.rs:257`

The sweep is checked every 2 degrees whatever the leaf's width. On a wide single leaf the tip moves up to 14 cm between checks, while the checked box is only 5 cm thick (6 minus 0.5 on each side). A small loose thing near the tip fits between two checks, and the solid leaf jumps over it. The design says the 2 degree check prevents jumping over anybody; that holds for people but not for small loose things.

**Scenario.** A single-leaf door with width 400, opens_to 170 and swing_time 0.05 (all allowed). A loose bottle 6 cm across lies about 390 cm from the hinge, midway between two checked angles. The checked boxes there are about 13.6 cm apart, which leaves about 8.6 cm free, so neither check overlaps the bottle. The door never waits, and the bottle ends up on the other side of the solid leaf. At the default width of 130 the checks are about 4.5 cm apart and this cannot happen.

**Checked.** is_free_between (line 256) picks the number of checks from degrees only, never from leaf width. The checked box is 6 - 2*0.5 = 5 cm thick. For width 400, opens_to 170, swing_time 0.05 (3 ticks, all within the allowed ranges) the ticks end at 0, 44, 126 and 170 degrees. The checks are then 1.92 to 1.99 degrees apart, which is 13.0 to 13.6 cm at 390 cm from the hinge. That leaves about 8 to 8.6 cm free between checked boxes, so a 6 cm thing midway is missed by every check. The leaf is removed and spawned again at its new angle in stand(), so nothing sweeps the bottle along either. At width 130 the checks are at most 4.4 cm apart, under the 5 cm thickness, so the default is safe, as claimed. The test a_fast_wide_door_does_not_jump_over_anybody only uses a person of radius 35. No object kind makes loose things yet, so today this needs a body spawned by the game.

**Mend.** In is_free_between, also bound the travel of the leaf tip: take turns as the larger of the present value and floor(angle in radians * leaf width / (THICKNESS_CM - 2*TOUCHING)) + 1, with leaf width = 2 * leaf_half.y. The default door keeps its present checks, so its hashes do not change. Add a test with a 6 cm loose body near the tip of a 400 cm leaf.

## state 0: confirmed, should-fix

`crates/tickora-objects/src/stages.rs:149`

When reading is `stops`, noises raised in stage 1 or 2 of the tick in which a note opens are lost. The creature stage is skipped for that tick, and the next begin_tick clears told.noises before any creature hears them. They are not held back like events, late calls and waiting calls. The same applies to told.oil_ticks if the game fills its Charge in the lamp stage (stage 5), which is also skipped.

**Scenario.** Project with reading = "stops". A script function on a trigger does `door.open()` (loudness 80) and then `note.show()`. door::swing_to pushes the noise and raises `opened`; note::open then sets open_note, so stands_still() is true. move_things returns early and the game leaves creatures out, as the README tells it to. On the next tick begin_tick runs `self.told.noises.clear()`. When the player closes the note the door swings, but the creature never hears it open. With `goes_on` the same script is heard. The same happens when the player takes a key (loudness 5) or oil (15) with Use in the tick in which a waiting call shows a note. In the oil case OilState.taken is already true, so the flask is gone and the light it gave is lost too unless the game pours it before stage 2. If noises are carried over instead, they become state and have to be hashed and saved, because the note can be open when the game is saved.

**Checked.** All read at a8befe9, not run. begin_tick (stages.rs) clears told.noises and sets told.oil_ticks = 0 unconditionally. run_functions, move_things and look_around return early on stands_still(), and the README tells the game to leave out physics, player and creatures then.

Noises can be raised before a note opens in the same tick. door::swing_to calls objects.noise at once from the script action, key::take and oil::act_used do so at once on Use in stage 1, and Room::run_functions checks stands_still only between calls. So one function doing door.open() then note.show(), or Use on a key or oil followed by a function that shows a note in stage 2, leaves noises in `told` in a tick with no creature stage. The next begin_tick wipes them.

`told` is neither hashed nor saved, and load resets it, so nothing carries the noises over. Events, late calls and waiting calls are carried over because they are in State. No test covers this: notes.rs never looks at noises, and oil.rs never opens a note.

Two limits. The oil half depends on when the game fills its Charge: the README only says 'in this tick', and the oil test fills after the tick's stages without skipping. It is lost only if the game fills inside the skipped player and lamp stage. Also, the design says literally that stage 1 clears the noises of the last tick and that only stages 1 and 9 run while a note is open, so the design has the same gap.

**Mend.** Noises: move `noises` from Told to State, and in begin_tick clear them only when `!self.stands_still()`. On the tick that closes the note, begin_tick still sees it open, so the noises survive, Use then closes it, and the creature stage hears them once. Hash them in hash_into and add them to save and load (Noise already derives Serialize and Deserialize). To keep the recorded hashes, write them to the hash only while stands_still(); otherwise the pinned hashes such as SAME_NOTES must be recorded anew. The README should say that noises() stays filled while a note stands open and is only for creatures.

Oil: do not hold oil_ticks the same way, because a game that fills every tick would pour it repeatedly. State in the README that the game fills its Charge right after Use in stage 1, also in a tick that ends with stands_still().

Add a test with `stops`: a function opens a door and shows a note, save and load while it is open, close it, and the noise is there in the closing tick and gone in the next.

## state 1: confirmed, minor

`crates/tickora-objects/src/note.rs:88`

A note can still be opened after the game has ended through the public `use_object`. The script path (`show`) checks has_ended() and in_hand does too, but use_object and note::act_used do not. The design says that none opens after an ending and that nothing can be used once the game has ended.

**Scenario.** The level has ended (a function called win or lose). A caller that uses objects by id, as the README documents for `use_object` and as the tests do, calls `objects.use_object(world, "note-a")`. NoteState.read becomes true, open_note is set, `read` is raised, and all of it goes into the hash and the save. With `stops`, stands_still() is then true, so functions and moving things freeze after the ending until Use is pressed again. An exit used the same way raises `used` a second time. A player pressing Use through use_looked_at cannot reach this, because in_hand returns None after an ending.

**Checked.** All read at a8befe9, not run. Objects::use_object (stages.rs) checks only note::close, the row and is_on, never has_ended(). note::act_used calls open() when the note is there, and open() has no ending check either: it sets read, sets open_note, raises `read` and plays the sound. The guards exist only in Objects::act (`Body::Note(_) if self.has_ended()`), in_hand and exit::look.

exit::act_used goes to try_it, which raises `used` and plays the sound a second time; end() then only leaves a trace. Doors, keys, lamps, oil and triggers can be used after the ending in the same way.

The design says 'Nothing can be used once the game has ended' and that no note opens after an ending. With `stops`, the opened note makes stands_still() true, so the stages freeze until the next Use. The test an_ending_closes_the_note_and_none_opens_after_it covers only `show`.

Reach is small: use_object is public and documented in the README, but the only callers are the tests and use_looked_at, which in_hand stops after an ending (end() has closed any open note). So a player pressing Use cannot get here, and minor is the right severity.

**Mend.** Put one guard in Objects::use_object, after the row is found and before the is_on check: `if self.has_ended() { self.note(row, None, "cannot be used: the game has ended"); return; }`. This covers notes, exits and every other kind, so note::act_used needs no check of its own. Extend an_ending_closes_the_note_and_none_opens_after_it with a step that uses note-a by id after the ending and checks that no note is open and no new event is raised.

## promises 0: confirmed, should-fix

`crates/tickora-objects/src/door.rs:447`

The door event `shut` nearly always carries nobody as `who`, even when the player or a creature shut the door. The design says `who` is the one who did it, and `()` only when nobody did. The code also disagrees with itself: `opened` carries `who`, and `shut` raised from swing_to at swing 0 carries `who` (line 327), but the normal end of a swing raises `shut` with None. DoorState keeps nothing about who shut it, and no test looks at the `who` of a door event.

**Scenario.** A door has the line {when: shut, run: trapped} and the script `fn trapped(me, who) { if who.is_player { say("...") } }`. The player opens the door and shuts it with Use. 40 ticks later `trapped` runs with who = (), so reading `is_player` fails as the running mistake "who is nobody", the function ends and the text never shows. The same line on `opened` works.

**Checked.** door.rs step() raises `objects.raise(row, "shut", None)` when the swing reaches 0, whoever started the shutting. swing_to raises `opened` with who, and `shut` with who only when swing == 0. DoorState has no field for who, and swing_to drops who on a normal shut. gather() copies the event's who into the call, so the function gets (). The design (objects.md line 549) says who is "the player, a creature, or () when nobody did, such as a sound that finished". The door table lists no exception for `shut`, while the sound table does state one for `started`. tests/doors.rs compares only happened(), which has tick, object and event but no who. One correction to the scenario: `who.is_player` on nobody is not a running mistake. words.rs line 115 registers it for () as false, and tests/scripts.rs asserts that `who.is_player || who.is_creature` is false. So the text silently never shows and there is no error in the trace. That is harder for a maker to notice.

**Mend.** Add `shut_by: Option<Thing>` to DoorState, dropping Copy and cloning where act_used copies the state. Set it in swing_to to who when shutting and to None when opening. In step(), raise `shut` with `state.shut_by.take()`. Hash it with hash_thing, show it in fields(), and add it to the state row in the design. Add a test that reads who from objects.events() after a shut by Use and after a shut by a function. The kept hashes of tests with doors must be recorded anew.

## promises 1: confirmed, should-fix

`crates/tickora-objects/tests/notes.rs:84`

The step 13 test for `stops` cannot catch most of what it is there to prove. Its level holds only a note, a lamp and a sound: no trigger, walk-in exit, door or physics body. Removing the `stands_still` guard from Objects::look_around leaves every test green. The physics.state_hash comparison cannot fail either: it is asserted equal in the `goes_on` run too, where the world does move. The design says doors and physics stand still and only stages 1 and 9 run.

**Scenario.** Delete `if self.stands_still() { return; }` from look_around in stages.rs. While a note is open under `stops`, a trigger with a look_distance, or one the player already stands in when the first tick opens the note, now counts ticks and raises `entered` or `looked_at`. six_hundred_ticks_of_an_open_note_change_nothing_when_the_world_stops still passes, because no object in its level reacts in that stage. A trigger and a half-open door in that level would make the test real.

**Checked.** The level in tests/notes.rs game() holds only the note, a lamp and a sound. look_around acts only on Body::Trigger and Body::Exit, so removing its stands_still guard changes nothing there. The only other test file that uses WhileReading::ALL is oil.rs, and its level holds only a flask. No test anywhere has an open note together with a trigger, exit or door. Line 96 asserts the physics hash equal in both runs, and the physics world of that level has no body, so it can never fail. The claim is a little too strong in "most": the hash and ticks_left checks do catch a lost guard in run_functions and in move_things, because the lamp fade, the sound's ticks and the waiting call would all move. The untested parts are stage 8 and the doors with their solids.

**Mend.** Add to the level of this test a trigger around (0, 300, 0), where the player is put while the note is open, and a door that the `begin` function opens, so it is mid-swing at tick 10. Keep hash equality for `stops`. Assert the physics hash as `(game.physics.state_hash() == physics) == stops`. For `goes_on`, also assert that the trigger raised `entered`. Giving the trigger a look_distance covers the look counter too. If the level is shared with the save and load test, SAME_NOTES must be recorded anew; a level only for this test avoids that.

## promises 2: confirmed, minor

`crates/tickora-objects/src/stages.rs:157`

Objects::use_object does not check has_ended. The design says "Nothing can be used once the game has ended" and, for notes, "none opens after it". Only in_hand (so use_looked_at) and the `show` action are guarded. The README offers use_object as a public way to use an object by its id.

**Scenario.** After level().win(), a test scenario or tool calls use_object(world, "note-a"). note::act_used opens the note, sets `read` and open_note and raises `read`. With `stops`, stands_still becomes true behind the end screen. Doors, keys and lamps can be used after the ending in the same way.

**Checked.** use_object (stages.rs line 154) checks for an open note, whether the id exists and whether the object is on. It never checks has_ended(). No act_used in door.rs or note.rs checks it either. The guards are only in in_hand (hand.rs line 32), which covers use_looked_at, and in the Body::Note arm of act(). After end() has cleared open_note, use_object on a note reaches note::open, which sets read and open_note and raises `read`. With `stops`, stands_still() is then true. The design says "Nothing can be used once the game has ended" and "none opens after it", and the README offers use_object as public. The normal player path is safe, so this is reachable only by a tool, test or game that calls use_object directly. Minor is right.

**Mend.** At the top of use_object, return when self.has_ended() is true. end() has already closed any open note, so nothing is lost. Best placed after the row is found, with `self.note(row, None, "cannot be used: the game has ended")` so the trace says why. Add a test that ends the game, uses a note and a door by id, and sees no event and no open note.

## promises 3: confirmed, minor

`crates/tickora-objects/tests/notes.rs:157`

an_ending_closes_the_note_and_none_opens_after_it runs only with GoesOn, although the design says every test of a note runs both ways. It also never checks the promise it is named after: that the ending closes the note without the event `closed`. No other test checks that.

**Scenario.** Change Objects::end so that it also raises `closed` for the open note. The test still passes, because it asserts only ending() and !is_reading() and never looks at happened() or events(). With `stops`, a function that shows a note and then calls lose is not tested at all.

**Checked.** an_ending_closes_the_note_and_none_opens_after_it (it starts at line 162) builds one game with WhileReading::GoesOn and has no loop over WhileReading::ALL. It asserts only ending() and !is_reading(). The `closed` function is registered, but the test never looks at ran(), happened() or events(). If Objects::end raised `closed`, every assertion would still hold. No other test has an ending while a note is open: the other `lose` is in order.rs, whose level has only an exit. The code itself is right today, because end() calls close_note(), which raises nothing. This is a gap in the tests only.

**Mend.** Loop over WhileReading::ALL. With `stops` a function on `read` runs only after the note is closed, so use a level whose `started` line runs one function that shows the note, calls lose and shows the note again. That works both ways, because stands_still is checked only between functions. After one more tick assert the ending, !is_reading(), and that happened() holds exactly one `read` and no `closed`.

## promises 4: confirmed, minor

`crates/tickora-objects/src/door.rs:326`

A door told to shut before its first step raises `shut` but plays no shut_sound and makes no noise. The design says shut_sound and its noise come when the door is fully shut. Only step() plays them; the swing == 0 branch of swing_to does not. No test covers this branch.

**Scenario.** The player presses Use on a shut door with open_sound and shut_sound. In stage 2 of the same tick a waiting call runs door.shut(). The trace shows opened and then shut, the open sound and its noise are given, but shut_sound is missing from sounds() and there is no second noise. One function that calls open and then shut does the same.

**Checked.** In swing_to the branch `else if state.swing == 0` only raises `shut`. In step(), a door with swing == goal returns early, so shut_sound and its noise, which come only from step() when next == 0, never follow. The path is reachable: Use in stage 1 sets opening = true with swing 0, and is_open() is then true, so is_locked_shut() is false. A call that is due in stage 2 of the same tick can run door.shut(), and act() goes on to swing_to(false). One function that calls open() and then shut() does the same. opened, open_sound and its noise are given, then `shut` with no sound or noise. The design ties shut_sound and its noise to the door being fully shut, the same moment as the event. No test in doors.rs covers this branch; its toggle-toggle case starts from a fully open door.

**Mend.** Move the three lines that end a shut (raise `shut`, play shut_sound, make the noise) into one function `is_shut_now(objects, row, door, who)`, and call it from both step() and the swing == 0 branch of swing_to. Add a test where one function opens and then shuts a shut door, and check the events, both sounds and both noises.

## promises 5: confirmed, minor

`crates/tickora-objects/src/sound.rs:131`

A sound is reset in the same step that counts its last tick, so Objects::playing() leaves it out for that tick. A sound of N ticks is listed after only N-1 of them, and one of a single tick is never listed, although it raises `started`, which the design ties to the first tick the sound is heard. The tests check only the event ticks and that playing() is empty long afterwards.

**Scenario.** A click of 700 samples at 44,100 Hz gives ticks_of_samples = 1. On play, step() goes from 0 to 1, raises `started` and `finished` and resets the state in one call. A game that reads playing() after move_things, as the README describes, never sees the click, so the player hears nothing. A 90_ticks.wav is listed for 89 ticks.

**Checked.** sound::step raises ticks_played and, in the same call, resets the state to default once ticks_played >= length. playing() needs state.playing, so after move_things the sound's last tick is not listed. A length of 1 goes 0 to 1, raises `started` and `finished` and is reset in one step, so it is never listed after the stages, where the README says a game asks. A 90 tick sound is listed after ticks 0 to 88, which is 89 times. ticks_of_samples gives 1 for up to 735 samples at 44,100 Hz, so such a click is possible. The tests in sounds.rs check the event ticks and that playing() is empty after 200 ticks, never the number of ticks it is listed. For long sounds one tick is hardly audible; the real loss is a sound of one tick, so minor is right.

**Mend.** Move the end check to the top of step(): when it is no loop and `played >= plan.length`, reset the state, raise `finished` and return before counting or making a noise. The sound is then listed for exactly its length, and is_playing is already false when a function on `finished` runs. `finished` comes one tick later, so the expected ticks in sounds.rs change from 89 to 90, 59 to 60 and 179 to 180. Add a test with a 1_ticks.wav that is listed once and a 90_ticks.wav that is listed 90 times.
