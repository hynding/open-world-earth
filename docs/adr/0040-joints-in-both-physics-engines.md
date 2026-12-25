# 0040: Joints in both physics engines

Date: 2026-12-25. Status: accepted. Adds to 0012.

## Context

open-world 0070 lets two bodies be joined through the physics port, and 0072
lets people fall limb by limb with it. The port asks a ball joint to swing in
a cone about an axis and to twist about that axis, and a hinge to stay
between two angles.

## Decision

- **Rapier** uses its generic joint, the first angular axis turned onto the
  port's. A ball joint's two other axes are coupled into one swing. Rapier
  measures that swing from zero up, so its lower limit is set just below
  zero, or the joint would be held stiff at rest.
- **Avian** uses its spherical and revolute joints, with the `xpbd_joints`
  feature on: without it joints are accepted and do nothing. Its spherical
  joint limits the cone about another axis than the twist, so both frames are
  turned until the port's axis is the cone's.
- Both leave out contacts between joined bodies, and drop a joint with either
  body.

## Consequences

- Both pass the port's joint conformance checks and the checks that people
  fall limb by limb, that animals tumble and get up, and that blows are
  answered (`check_ragdoll`, `check_animals`, `check_strike`).
- The two engines do not fall alike: the checks hold both to the same bounds,
  not to the same pose.
