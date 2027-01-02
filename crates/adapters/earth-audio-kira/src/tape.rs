//! A device that is no device: what is played goes onto a tape, at the pace
//! it is wound.

use kira::backend::{Backend, Renderer};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The two sides of what is played.
const CHANNELS: u16 = 2;
/// The most that is wound at once, in seconds.
const WOUND_MOST_S: f64 = 10.0;

#[derive(Default)]
struct Wound {
    renderer: Option<Renderer>,
    samples: Vec<f32>,
    /// The part of a sample that was asked for and not played yet.
    owed: f64,
}

/// What both ends of the tape share.
#[derive(Clone, Default)]
pub(crate) struct Tape {
    rate_hz: u32,
    wound: Arc<Mutex<Wound>>,
}

impl Tape {
    pub(crate) fn new(rate_hz: u32) -> Self {
        Self {
            rate_hz: rate_hz.max(1),
            wound: Arc::default(),
        }
    }

    fn wound(&self) -> MutexGuard<'_, Wound> {
        self.wound.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wind(&self, seconds: f64) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        let mut wound = self.wound();
        let Wound {
            renderer,
            samples,
            owed,
        } = &mut *wound;
        let Some(renderer) = renderer else {
            return;
        };
        *owed += seconds.min(WOUND_MOST_S) * f64::from(self.rate_hz);
        let moments = owed.floor();
        *owed -= moments;
        play_onto(renderer, samples, moments as usize);
    }

    /// Winds so many moments on and takes what is on the tape. It is as long as was asked for,
    /// but no longer than is wound at once, whatever becomes of the renderer.
    pub(crate) fn wind_moments(&self, moments: u32) -> Vec<f32> {
        let most = (WOUND_MOST_S * f64::from(self.rate_hz)) as usize;
        let moments = (moments as usize).min(most);
        let mut wound = self.wound();
        let Wound {
            renderer, samples, ..
        } = &mut *wound;
        if let Some(renderer) = renderer {
            play_onto(renderer, samples, moments);
        }
        let mut taken = std::mem::take(samples);
        taken.resize(moments * usize::from(CHANNELS), 0.0);
        taken
    }
}

fn play_onto(renderer: &mut Renderer, samples: &mut Vec<f32>, moments: usize) {
    let from = samples.len();
    samples.resize(from + moments * usize::from(CHANNELS), 0.0);
    renderer.on_start_processing();
    renderer.process(&mut samples[from..], CHANNELS);
}

/// Winds the tape on and takes what is on it.
#[derive(Clone)]
pub struct Recorder(Tape);

impl Recorder {
    pub(crate) fn new(tape: Tape) -> Self {
        Self(tape)
    }

    /// Plays so many seconds more onto the tape.
    pub fn wind(&self, seconds: f64) {
        self.0.wind(seconds);
    }

    /// How many moments of sound there are to a second.
    pub fn rate_hz(&self) -> u32 {
        self.0.rate_hz
    }

    /// Takes what was played so far: for each moment the left sample and
    /// then the right, each from -1 to 1.
    pub fn take(&self) -> Vec<f32> {
        std::mem::take(&mut self.0.wound().samples)
    }
}

impl Backend for Tape {
    type Settings = Tape;
    type Error = Infallible;

    fn setup(tape: Tape, _internal_buffer_size: usize) -> Result<(Self, u32), Infallible> {
        let rate_hz = tape.rate_hz;
        Ok((tape, rate_hz))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), Infallible> {
        self.wound().renderer = Some(renderer);
        Ok(())
    }
}
