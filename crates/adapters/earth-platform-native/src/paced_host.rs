//! A frame loop without a window, paced by the real clock.

use ow_port_platform::{FrameControl, FrameHandler, HostPort, PlatformError};
use std::thread;
use std::time::{Duration, Instant};

/// A host that calls the application at a steady rate and reports the real
/// time that passed, for a dedicated server.
#[derive(Debug, Clone, PartialEq)]
pub struct PacedHost {
    frame_seconds: f64,
    max_frames: Option<u64>,
}

impl PacedHost {
    /// A host that runs `frames_per_second` frames each second until the
    /// application asks to exit. Rates that are not positive and finite are
    /// replaced by 60.
    pub fn new(frames_per_second: f64) -> Self {
        let rate = if frames_per_second.is_finite() && frames_per_second > 0.0 {
            frames_per_second
        } else {
            Self::DEFAULT_FRAMES_PER_SECOND
        };
        Self {
            frame_seconds: 1.0 / rate,
            max_frames: None,
        }
    }

    /// The rate used when the requested one is unusable, in frames per second.
    pub const DEFAULT_FRAMES_PER_SECOND: f64 = 60.0;

    /// Stops after this many frames, for automated checks.
    #[must_use]
    pub fn with_max_frames(mut self, frames: u64) -> Self {
        self.max_frames = Some(frames);
        self
    }
}

impl HostPort for PacedHost {
    fn run(self: Box<Self>, mut handler: Box<dyn FrameHandler>) -> Result<(), PlatformError> {
        let frame = Duration::from_secs_f64(self.frame_seconds);
        let mut previous = Instant::now();
        let mut deadline = previous + frame;
        let mut frames = 0_u64;
        loop {
            if self.max_frames.is_some_and(|max| frames >= max) {
                return Ok(());
            }
            let now = Instant::now();
            if let Some(wait) = deadline.checked_duration_since(now) {
                thread::sleep(wait);
            }
            let now = Instant::now();
            let elapsed = now.duration_since(previous).as_secs_f64();
            previous = now;
            // After a long stall, start pacing again from now instead of
            // running a burst of frames to catch up.
            deadline = (deadline + frame).max(now);
            frames += 1;
            if handler.frame(elapsed) == FrameControl::Exit {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct Recorder(Arc<Mutex<Vec<f64>>>, usize);

    impl FrameHandler for Recorder {
        fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
            let mut seen = self.0.lock().unwrap();
            seen.push(elapsed_seconds);
            if seen.len() >= self.1 {
                FrameControl::Exit
            } else {
                FrameControl::Continue
            }
        }
    }

    #[test]
    fn frames_are_paced_by_the_real_clock() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let started = Instant::now();
        Box::new(PacedHost::new(200.0))
            .run(Box::new(Recorder(seen.clone(), 20)))
            .unwrap();
        let total = started.elapsed().as_secs_f64();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 20);
        assert!(
            total >= 0.09,
            "20 frames at 200 Hz take about 0.1 s, took {total}"
        );
        let reported: f64 = seen.iter().sum();
        // However long the machine was busy with something else before the first frame.
        assert!(
            (0.09..=total).contains(&reported),
            "reported {reported}, real {total}"
        );
    }

    #[test]
    fn a_frame_limit_stops_the_loop() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        Box::new(PacedHost::new(1000.0).with_max_frames(5))
            .run(Box::new(Recorder(seen.clone(), usize::MAX)))
            .unwrap();
        assert_eq!(seen.lock().unwrap().len(), 5);
    }
}
