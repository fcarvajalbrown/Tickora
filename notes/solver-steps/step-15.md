# Step 15: joint frame, hinge, slider

Every function of `joint/api.rs`, `cap.rs`, `lifecycle.rs`, `plumbing.rs`, `solve.rs`, `types.rs`, `revolute.rs` and `prismatic.rs` was read beside `joint.c`, `joint.h`, `revolute_joint.c` and `prismatic_joint.c`. This was a comparison of the text. The C was not built or run, and `test_joint.c` holds no stored numbers for these joints, only settings and tolerances.

## What differed from the C

- `destroy_joint` refused while the world is locked. The C has no such check there, so it is gone. Nothing in the crate calls it while locked.
- `ported/joint.csv` named `b3Distance` as the source of `JointSim::distance`, which is only an accessor.

Nothing else differed in the arithmetic, the order of the solve or the settings. The exact bits in `tests/upper_half.rs` and `tests/joints.rs` did not change in this step.

Left as it is: `joint_is_valid` looks only at the slot and generation. The C first uses the id to find the world; here the caller passes the world, so an id from another world is not refused. `body_is_valid` does the same.

## What is checked

`tests/joint_hinge.rs`, 27 tests:

- From `test_joint.c`: the shared questions (`ExerciseJointBase`) for all eight kinds, with the filter joint; `TestPrismaticJoint`; `TestRevoluteJoint`; `TestCreateJointClearsContacts`; the hinge and slider parts of `TestJointInverseScaleCorrection`; `TestNonDynamicJointDisable`; `TestPointConstraintMatchesUpstreamExpansion`.
- The last one is stricter than the C. The C feeds numbers of the ordinary scale to a solver that expects the inverse scale, and takes its bound for the solution from the same run. Ours uses the inverse scale and fixed bounds: 1,000 of 1,000 cases solved, the mass off by at most 9.4e-12, the push by at most 1.6e-5 (one step of `Real`).
- Limits and motors at 1,000 kg and 0.1 kg: limits from equal to 100,000 m, motors from one step of `Real` to `Real::MAX`. Also springs, both ends, wrong starting places, thresholds, sleep, lists of joints, no warm starting.

19 wrong changes named `step 15` in `tests/mutations.json`, all caught: 16 in one run, the other 3 after tests were added for them. A twentieth, without the change of sign in `revolute_joint_get_angle`, was dropped because `get_twist_angle` handles the sign itself. The older wrong changes were not run.

`create_joint`, the solve functions and other internals have no test cell in `ported/joint.csv`, because no test calls them by name. They run in every test above.

`tests/common/joint_scene.rs` holds the body and world calls of these tests, so that the tables of other steps did not have to change. Step 16 can use it too.

## Not checked

- No comparison with numbers from the C: none are stored for hinges or sliders alone. The first stored result that reaches a hinge is the ragdoll scene, which needs steps 7 to 13, 16 and 18.
- Linux, the full workspace tests and the frame time.

## Behaviour of the C that is kept, and that later steps should know

- **A hinge reports the torque about its axis twice.** `b3GetRevoluteJointTorque` adds the axial push two times, so `joint_get_constraint_torque` gives double. Read `revolute_joint_get_motor_torque` for the real motor torque. The threshold for joint events uses the right value.
- **The separation of a slider ignores the turn of its frame.** `joint_get_linear_separation` measures along the X axis of the body and in one direction across it. It is only right when the frame of the joint is not turned. The same goes for the angular separation of every kind.
- **Changing a motor, limit or spring does not wake the bodies.** Call `joint_wake_bodies` after it, or a sleeping door or drawer ignores the change. Steps 30 and 31 need this.
- **The limits of a slider must stay far below `Real::MAX`.** The range is a subtraction and wraps, in the C too. Use 100,000 m for "no limit".
- A slider whose bodies cannot turn has no motor, limit or spring (known since step 6, now with a test).

## Changes other steps need

- Step 16: `ExerciseJointBase` and the filter joint are done here for every kind. The parallel part of `TestJointInverseScaleCorrection` is still to do. The spherical joint of the C keeps its turned anchors for a substep (`cachedAnchorA`, `cachedAnchorB`, `geometryGeneration`); ours has no such fields. Check whether the result is the same.

## Next step

Step 15 is finished. The next in this lane is step 16: lay `joint/spherical.rs` beside `spherical_joint.c`, starting with the kept anchors.
