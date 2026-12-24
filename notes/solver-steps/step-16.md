# Step 16: ball, motor, weld, distance and parallel joints

Every function of `joint/spherical.rs`, `motor.rs`, `weld.rs`, `distance.rs` and `parallel.rs` was read beside its C file. The C was not built or run. The stored result for ball joints, two joint chains and a star at two sizes, was compared and **matches to the last bit**.

## What differed from the C

None of these changed the motion; the exact bits in `tests/upper_half.rs` and `tests/joints.rs` are the same as before.

- **Work the C skips.** The ball joint works out the two orientations only for a spring, twist limit or cone, and the turning mass only for a spring or motor. The motor joint works out orientation, turning mass and arms only for the parts that have strength. The weld works out its orientation only when it corrects the turn. Ours always did all of it.
- `distance_joint_get_current_length` had no check for a locked world. It now stops a debug build and gives zero in release, as the C does.
- The setters of the weld and parallel joints did not refuse the invalid number (`b3IsValidFixed`).
- The cone limit setter allowed one step of `Real` more than `B3_PI / 2`.

Left different on purpose:

- **The kept anchors of the ball joint** (`cachedAnchorA`, `cachedAnchorB`, `geometryGeneration`) are not ported. In the C the count goes up before every position step, the only place inside a tick where the rotation changes, and prepare resets it. The anchors are therefore always those we work out again, and the stored hashes agree. It would save two rotations for each ball joint and solve; see below.
- The C skips building the point mass when there is nothing to correct. Ours builds it, and `solve3_across_scales` then gives the same zero.

## What is checked

`tests/joint_other.rs`, 38 tests, in debug and release:

- **Stored result:** `chains_of_ball_joints_give_the_stored_hash` is `SphericalGeometryTest` with its one-worker hashes `ccf165f88a73ebb7` and `2add50ab7852c3ce`. It covers 99 bodies and 96 joints over 120 ticks: springs, motors, cones, twist limits, warm starting off and on, disabled, sleeping, locked and moved bodies, one tick of zero time, 1 to 8 substeps, and the overflow joints. It belongs to step 20, which can take it from here. It passed before the other lanes of steps 7 to 13 were merged, so it has to be run again after the merge.
- **From `test_joint.c`:** `TestParallelJoint`, `TestParallelJointSentinelTorqueCap`, `TestDistanceJoint`, `TestMotorJoint`, `TestSphericalJoint`, `TestWeldJoint`, and the parallel part of `TestJointInverseScaleCorrection`. The shared questions and the filter joint are in step 15.
- **Ours,** at 1,000 kg and mostly at 0.1 kg too: springs, motors and caps of each kind, twist and cone on every side, soft weld and spring sag against the formula, length limits, bodies that cannot turn, no warm starting, pushes forgotten when a part is turned off, and equal and opposite pushes between two loose bodies.

25 wrong changes named `step 16` in `tests/mutations.json`, all caught: 21 in one run, the other 4 after three tests were added and one extended for them. Two more were dropped because they change no result: the ball motor of a body that cannot turn has a turning mass of zero anyway, and a parallel joint gives the same push for a rotation and its negative.

The functions `prepare_`, `warm_start_`, `solve_` and `get_..._force` or `_torque` have no test cell in `ported/joint.csv`, because no test calls them by name. They run in the tests above.

## Not checked

- The motor, weld, distance and parallel joints have no stored numbers in the C, only settings and tolerances.
- `TestSpringDamper` is not ported: `b3SpringDamper` is not in our maths, and in the C only the pogo joint, which we leave out, uses it.
- Linux, the full workspace tests, the older wrong changes and the frame time.

## Behaviour of the C that is kept, and that later steps should know

- **A motor joint whose strength is set to zero keeps pushing.** The last push stays stored and is applied again every substep. A 1,000 kg body pushed at 1 m/s² went on speeding up at the same rate after `motor_joint_set_max_velocity_force(0)`. Step 30 must destroy the holding joint to let go, not set its strength to zero.
- **A parallel joint gives half the torque it is allowed.** The cap works on a push along axes of half length, so the real limit is `max_torque / 2`, less when the axes are far apart. `joint_get_constraint_torque` gives the real torque; the threshold for joint events uses the doubled one.
- **A ball motor with a small cap and a wanted speed far too high is weak.** The cap is a ratio, and it rounds down to few steps of `Real`. Asked for 100 radians a second with a torque that gives 1 radian a second each second, a 1,000 kg cube got 73% of it. The parallel joint uses a ratio too. The caps of the motor joint do not have this.
- **A rod that starts with both ends at one point can throw its bodies away.** It has no direction then, so its mass leaves out the arms. With arms of 1 m and a wanted length of 0.5 m, two 1,000 kg cubes lost their momentum within a second and ended with a huge spin. Never start a distance joint at zero length.
- `joint_get_angular_separation` is always zero for a weld with an angular spring.

## Changes other steps need

- Step 10, for speed only: a `position_generation` in `StepContext`, zero at the start of a tick and one higher before each position step. Then `joint/spherical.rs` can keep its anchors as the C does.
- `tests/common/joint_scene.rs` has eight more helpers for the chains scene.
- The numbers in `every_build_gives_the_same_bits` and `every_build_swings_a_hinge_to_the_same_bits` did not change here.

## Next step

Step 16 is finished. After the merge of steps 7 to 17, run `tests/joint_other.rs` first: `chains_of_ball_joints_give_the_stored_hash` tells at once whether another lane moved the body, island or joint code away from the C.
