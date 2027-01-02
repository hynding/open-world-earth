use super::*;
use ow_conformance::check_physics;

// Every check of play, as one test each: they are written once for all engines in the core.
ow_runtime::play_checks!(Box::new(JoltPhysics::new().unwrap()));

#[test]
fn jolt_passes_the_physics_conformance_checks() {
    let mut physics = JoltPhysics::new().unwrap();
    check_physics(&mut physics).into_result().unwrap();
}
