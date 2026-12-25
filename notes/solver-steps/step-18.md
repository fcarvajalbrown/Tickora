# Step 18: contacts between convex shapes

Modules: `manifold/` except `triangle`, `triangle_face` and `triangle_hull`, which belong to step 19. Every function was read beside its C counterpart in `convex_manifold.c`. The C was run later; see "Compared with the C" in `notes/solver-progress.md`.

## What differed from the C

- **Balls and capsules gave no point before they touched.** `collide_spheres` and `collide_capsule_and_sphere` now give one up to the speculative distance, compared in 128 bits, and take the normal from any distance above zero.
- **Ball on a hull** now takes the normal of the face when the ball is over it, as in the C.
- **`separating_axis.rs` is written again** from the face queries and the edge test of the C: exact signs on the Gauss map, the limit for parallel edges that grows with the edge, the crossing from the raw products.
- **Box on box:** the kept faces and edges, and the choice between face and edge, follow the C. An edge replaces a face contact that has no point, or when it is better by more than the slop. `cache.hit` is not set here, because the C sets it only for triangles.
- **`clip_segment`** decides a crossing by signs, not by a rounded product. The capsule edge search uses exact signs too.
- **Only one reduction to four points.** The others are removed; a compile-time check holds `MAX_MANIFOLD_POINTS` at 4.
- **A debug stop in `hull_capsule.rs` is gone.** The C has that check only in its validation build. It stopped debug builds with long capsules and boxes.

Not ported, on purpose: the 64-bit fast path of the edge test (`b3TestEdgePair64`, `b3EdgeWideAdmissible`) and the SIMD code, which by reading give the same results, and the checks of the validation build. The time cost was not measured.

## What is checked

`tests/manifold.rs`, 37 tests, in debug and release:

- **Stored results of the C that match:** the hash of fifty box contacts, `0x59A27095`, and the ball on a box, `0x199dcfdb1c30e814`.
- **Box on box from `test_hull.c`:** the C prints its hash and stores none, so only its limits are held against the C. The hash in our test is our own number.
- The other convex tests of `test_manifold.c`. Its triangle tests wait for step 19; its tests for more than four points do not apply, and `MaxPointCountTest` is the compile-time check named above.
- Three hashes are our own and only show that debug and release agree: the one above, `every_build_gives_the_same_contacts` and `every_build_gives_the_same_contacts_of_capsules_along_a_face`.
- `huge_crossed_edges_have_the_right_gap` uses 8,192 to 32,768 m in release and 128 to 512 m in debug. In debug, making a box that large stops in the inertia of the hull (`box_inertia`), where the C wraps silently. This is not contact code.

`a_slow_ball_does_not_sink_in_through_a_kept_empty_contact` is no longer ignored and passes. The exact numbers in `tests/upper_half.rs` and `tests/joints.rs` did not change.

## Wrong changes

28 are named `step 18: `. The first run caught 21. Five tests were added for the other seven, which were run again and are caught. All 28 were run again after the comparison with the C and are caught. Two older ones, `lower half: face support takes the nearest point` and `lower half: edge axis is taken from the wrong end`, got new texts and are caught.

## Not settled

- **Sinking capsules.** 800 random piles of 30 capsules in release, 600 ticks, on a floor 2 m thick: none sank. The same scene with the contact code from before this step: also none. So this scene does not show the fault step 13 counted, and says nothing about whether step 18 helped. The scene of step 13 was not kept.
- **The upper box of the done check** still drifts 636 steps (9.7 mm). Step 18 is not the cause.

## Not run

Linux, the full workspace tests, the wrong changes of other steps, frame time.
