#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! A fault of the program, as the one of a game that is played. It has a file of its own, as
//! it changes what happens at every fault of this process.

use earth_platform_native::StopWatch;

fn fails_here() {
    panic!("the ground is gone");
}

#[test]
fn a_fault_is_written_down_with_its_place_at_once() {
    let folder = std::env::temp_dir().join(format!("earth-fault-{}", std::process::id()));
    let watch = StopWatch::begin(&folder, "1 of a test").unwrap();
    let job = std::thread::Builder::new().name("a job".to_owned());
    assert!(job.spawn(fails_here).unwrap().join().is_err());
    let fault = folder.join(format!("fault-{}.txt", std::process::id()));
    let text = std::fs::read_to_string(&fault).unwrap();
    for part in [
        "the ground is gone",
        "stops.rs",
        "a job",
        "1 of a test",
        "fails_here",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    // The game went on without that job, and ended well.
    watch.finish();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir_all(folder).unwrap();
}
