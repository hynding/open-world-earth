//! The way of a voice from what makes it to the ears: what walls and distance
//! take from it, how much of it echoes, and what a head makes of it for whoever
//! listens with headphones.
//!
//! Kira has tracks for this, but each goes through every sample several times
//! over whether it changes it or not. All voices share one track here, and put
//! what echoes of them into one basin themselves.

use crate::muffle::{ClearBelow, Muffle};
use kira::command::{CommandReader, CommandWriter, ValueChangeCommand, command_writer_and_reader};
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use kira::{Decibels, Frame, Parameter, Tween, Value};
use ow_math::Vec3;
use ow_sound::Head;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Where what echoes of all voices comes together, before it goes into the
/// echo. Only the thread that works out the sound ever reaches into it.
#[derive(Clone, Default)]
pub(crate) struct Basin(Arc<Mutex<Vec<Frame>>>);

impl Basin {
    fn lock(&self) -> MutexGuard<'_, Vec<Frame>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pour(&self, voice: &[Frame], share: f32) {
        let mut held = self.lock();
        if held.len() < voice.len() {
            held.resize(voice.len(), Frame::ZERO);
        }
        for (held, one) in held.iter_mut().zip(voice) {
            *held += *one * share;
        }
    }
}

/// The effect at the beginning of the echo, which empties the basin into it.
impl EffectBuilder for Basin {
    type Handle = ();

    fn build(self) -> (Box<dyn Effect>, ()) {
        (Box::new(self), ())
    }
}

impl Effect for Basin {
    fn process(&mut self, input: &mut [Frame], _dt: f64, _info: &Info) {
        for (out, held) in input.iter_mut().zip(self.lock().iter_mut()) {
            *out += std::mem::replace(held, Frame::ZERO);
        }
    }
}

/// What a voice's way is changed with.
pub(crate) struct WayHandle {
    clear_below: ClearBelow,
    echo: CommandWriter<ValueChangeCommand<Decibels>>,
    beside_head: CommandWriter<Option<Vec3>>,
}

impl WayHandle {
    /// `beside_head` is as in [`OnItsWay`].
    pub(crate) fn set(
        &mut self,
        clear_below_hz: f32,
        echo: Decibels,
        beside_head: Option<Vec3>,
        tween: Tween,
    ) {
        self.clear_below.set(clear_below_hz);
        self.beside_head.write(beside_head);
        self.echo.write(ValueChangeCommand {
            target: Value::Fixed(echo),
            tween,
        });
    }
}

/// A sound to be played, and the way it takes.
pub(crate) struct OnItsWay<D> {
    pub(crate) sound: D,
    pub(crate) clear_below_hz: f32,
    pub(crate) echo: Decibels,
    pub(crate) basin: Basin,
    /// Where it is for headphones: so many metres to the right of the head,
    /// above it and behind it. `None` for loudspeakers, and for what has no
    /// place.
    pub(crate) beside_head: Option<Vec3>,
}

/// How much longer than a sound itself a head is heard to have it, in
/// samples: the longest way round it and what its filters keep.
const HEAD_RINGS: usize = 1_024;

/// A head, once there is one, and how many samples it may still ring for.
#[derive(Default)]
struct Worn {
    beside: Option<Vec3>,
    head: Option<Box<Head>>,
    rings: usize,
}

impl Worn {
    fn process(&mut self, out: &mut [Frame], dt: f64, is_silent: bool) {
        let Some(beside) = self.beside else {
            self.head = None;
            return;
        };
        if is_silent && self.rings == 0 {
            return;
        }
        self.rings = if is_silent {
            self.rings.saturating_sub(out.len())
        } else {
            HEAD_RINGS
        };
        let head = self.head.get_or_insert_with(|| {
            let rate_hz = (1.0 / dt).round() as u32;
            Box::new(Head::new(rate_hz))
        });
        head.hear_from(beside);
        let both = out.iter_mut().map(|it| (&mut it.left, &mut it.right));
        head.hear(both.len(), both);
    }
}

struct SoundOnItsWay {
    sound: Box<dyn Sound>,
    muffle: Muffle,
    echo: Parameter<Decibels>,
    set_echo: CommandReader<ValueChangeCommand<Decibels>>,
    basin: Basin,
    worn: Worn,
    set_beside: CommandReader<Option<Vec3>>,
}

impl<D: SoundData> SoundData for OnItsWay<D> {
    type Error = D::Error;
    type Handle = (D::Handle, WayHandle);

    fn into_sound(self) -> Result<(Box<dyn Sound>, Self::Handle), D::Error> {
        let (sound, handle) = self.sound.into_sound()?;
        let clear_below = ClearBelow::new(self.clear_below_hz);
        let (echo, set_echo) = command_writer_and_reader();
        let (beside_head, set_beside) = command_writer_and_reader();
        let playing = SoundOnItsWay {
            sound,
            muffle: Muffle::new(clear_below.clone()),
            echo: Parameter::new(Value::Fixed(self.echo), self.echo),
            set_echo,
            basin: self.basin,
            worn: Worn {
                beside: self.beside_head,
                ..Worn::default()
            },
            set_beside,
        };
        let way = WayHandle {
            clear_below,
            echo,
            beside_head,
        };
        Ok((Box::new(playing), (handle, way)))
    }
}

impl Sound for SoundOnItsWay {
    fn on_start_processing(&mut self) {
        self.sound.on_start_processing();
        self.echo.read_command(&mut self.set_echo);
        if let Some(beside) = self.set_beside.read() {
            self.worn.beside = beside;
        }
    }

    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        self.sound.process(out, dt, info);
        self.echo.update(dt * out.len() as f64, info);
        let is_silent = out.iter().all(|frame| *frame == Frame::ZERO);
        let is_silent = self.muffle.process(out, dt, is_silent);
        let share = self.echo.value().as_amplitude();
        if share > 0.0 && !is_silent {
            self.basin.pour(out, share);
        }
        // An echo comes from all around, so it goes past the head.
        self.worn.process(out, dt, is_silent);
    }

    fn finished(&self) -> bool {
        self.sound.finished()
    }
}
