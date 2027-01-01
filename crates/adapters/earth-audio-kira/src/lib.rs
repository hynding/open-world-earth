//! The audio port implemented with Kira.
//!
//! [`KiraAudio`] decodes sounds and plays them through the device Kira
//! opens. Where a sound has a position, the adapter makes it quieter with
//! distance and moves it left or right of the listener itself, or gives each
//! ear its own share for headphones, so any number of placed sounds can play. What a sound loses to walls, how much
//! of it echoes, and how its pitch changes as it goes by are done here too.
//! When the machine has no audio device the adapter still decodes and keeps
//! count, and says in its capabilities that nothing is audible. [`recorded`]
//! plays onto a tape in place of a device, to hear or measure a session
//! afterwards. No Kira type appears in this crate's interface.

mod decode;
mod ears;
mod limit;
mod loaded;
mod muffle;
#[cfg(target_arch = "wasm32")]
mod page;
mod stream;
mod tape;
mod way;

pub use tape::Recorder;

use ears::Ears;
use kira::backend::Backend;
use kira::effect::reverb::{ReverbBuilder, ReverbHandle};
use kira::sound::SoundData;
use kira::track::{MainTrackBuilder, SendTrackBuilder, SendTrackHandle, TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, Mix, Tween};
use limit::Limit;
use loaded::{Loaded, LoadedHandle, Recorded};
use ow_math::{DVec3, Transform, Vec3};
use ow_port_audio::{
    AudioBus, AudioCapabilities, AudioError, AudioPort, AudioTape, Outlet, PlayDesc, Played,
    SoundHandle, Space, VoiceHandle,
};
use std::collections::BTreeMap;
use std::time::Duration;
use stream::{LiveSound, Tap};
use tape::Tape;
use way::{Basin, OnItsWay, WayHandle};

/// What carries the sound of the game to the machine it runs on.
#[cfg(not(target_arch = "wasm32"))]
type Speaker = kira::DefaultBackend;
#[cfg(target_arch = "wasm32")]
type Speaker = page::Page;

/// The most sounds that play at once. One more stops the oldest that is
/// not looping.
const MAX_VOICES: usize = 48;
/// The largest sound file accepted, in bytes.
const MAX_SOUND_BYTES: usize = 64 * 1024 * 1024;
/// How long a change of volume, pitch or side takes, in seconds, so that
/// changes made every frame do not click.
const SMOOTHING_SECONDS: f64 = 0.03;
/// How far to one side a sound directly beside the listener is placed, from
/// 0 for the middle to 1 for one speaker only.
const WIDEST_PAN: f32 = 0.8;
/// The quietest gain that is still played; below it the sound is silent.
const QUIETEST_GAIN: f32 = 0.001;
/// The slowest and fastest a sound may be played, as a multiple of its
/// recorded speed.
const PITCH_RANGE: (f32, f32) = (0.05, 8.0);

/// How fast sound goes, in metres per second.
const SOUND_M_S: f64 = 343.0;
/// How far a sound that comes nearer or goes away can be raised or lowered,
/// as a multiple of its pitch.
const DOPPLER_RANGE: (f64, f64) = (0.5, 2.0);
/// How long a sound takes to come round once in the echo, in seconds: the
/// middle of the eight ways it takes there.
const ROUND_S: f64 = 0.031;
/// The most of a sound that is left after going round once. More would hardly
/// ever end.
const LEFT_AT_MOST: f64 = 0.97;
/// The most sounds the track of the voices has room for. A voice that is
/// ending goes on for a moment after its place has been taken.
const MOST_ENDING: usize = MAX_VOICES * 4;

fn bus_index(bus: AudioBus) -> usize {
    match bus {
        AudioBus::Effects => 0,
        AudioBus::Ambience => 1,
        AudioBus::Music => 2,
        AudioBus::Voice => 3,
        AudioBus::Interface => 4,
    }
}

fn smooth() -> Tween {
    Tween {
        duration: Duration::from_secs_f64(SMOOTHING_SECONDS),
        ..Tween::default()
    }
}

fn decibels(gain: f32) -> Decibels {
    if gain.is_finite() && gain > QUIETEST_GAIN {
        Decibels(20.0 * gain.log10())
    } else {
        Decibels::SILENCE
    }
}

/// How much of a sound is left each time it goes round, for an echo that is
/// a thousandth of itself after some seconds.
fn left_each_round(dies_s: f32) -> f64 {
    let dies_s = f64::from(dies_s);
    if dies_s.is_nan() || dies_s <= ROUND_S {
        return 0.0;
    }
    10.0_f64.powf(-3.0 * ROUND_S / dies_s).min(LEFT_AT_MOST)
}

fn share(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// What plays a sound.
enum Playing {
    /// Nothing: there is no device.
    Nowhere,
    /// Kira, from a sound that was loaded.
    Loaded(LoadedHandle),
    /// Kira, from what is fed to it.
    Live(Tap),
}

/// One playing sound.
struct Voice {
    playing: Playing,
    /// Whether it is a stream, which plays until it is stopped.
    live: bool,
    desc: PlayDesc,
    /// What muffles it and how much of it goes to the echo, when there is a
    /// device.
    way: Option<WayHandle>,
}

impl Voice {
    fn is_playing(&self) -> bool {
        match &self.playing {
            Playing::Loaded(handle) => !handle.is_over(),
            Playing::Live(_) => true,
            // With nothing to play it, only what has no end lasts.
            Playing::Nowhere => self.desc.looped || self.live,
        }
    }
}

/// The mixer, over whichever backend carries the sound.
struct Mixer<B: Backend> {
    manager: Option<AudioManager<B>>,
    sounds: BTreeMap<u64, Recorded>,
    voices: BTreeMap<u64, Voice>,
    next_id: u64,
    listener: Transform,
    /// How fast the listener moves, in metres per second.
    listener_velocity: Vec3,
    outlet: Outlet,
    bus_gains: [f32; 5],
    ears: Ears,
    /// Whether the device plays what it is given now.
    is_awake: fn() -> bool,
    /// What walls give back of every voice, when there is a device.
    echo: Option<Echo>,
    /// The track all voices play on, when there is a device.
    track: Option<TrackHandle>,
}

/// What walls give back.
struct Echo {
    reverb: ReverbHandle,
    /// Where voices put what echoes of them.
    basin: Basin,
    /// The track it plays on, which ends when this is let go.
    _track: SendTrackHandle,
}

impl<B: Backend> Mixer<B> {
    /// A mixer over a backend, or over nothing if it cannot be opened.
    fn open(backend_settings: B::Settings) -> Self
    where
        B::Settings: Default,
    {
        let ears = Ears::default();
        let settings = AudioManagerSettings::<B> {
            main_track_builder: MainTrackBuilder::new()
                .with_effect(Limit::new())
                .with_effect(ears.clone()),
            backend_settings,
            ..AudioManagerSettings::<B>::default()
        };
        let mut manager = AudioManager::<B>::new(settings).ok();
        let echo = manager.as_mut().and_then(|manager| {
            let mut track = SendTrackBuilder::new();
            let basin = Basin::default();
            track.add_effect(basin.clone());
            let space = Space::default();
            let reverb = track.add_effect(
                ReverbBuilder::new()
                    .feedback(left_each_round(space.dies_s))
                    .damping(f64::from(space.dulls))
                    .mix(Mix::WET),
            );
            Some(Echo {
                reverb,
                basin,
                _track: manager.add_send_track(track).ok()?,
            })
        });
        let track = manager.as_mut().and_then(|manager| {
            let track = TrackBuilder::new()
                .sub_track_capacity(0)
                .sound_capacity(MOST_ENDING);
            manager.add_sub_track(track).ok()
        });
        Self {
            ears,
            echo,
            track,
            ..Self::new(manager)
        }
    }

    fn new(manager: Option<AudioManager<B>>) -> Self {
        Self {
            ears: Ears::default(),
            manager,
            sounds: BTreeMap::new(),
            voices: BTreeMap::new(),
            next_id: 1,
            listener: Transform::default(),
            listener_velocity: Vec3::ZERO,
            outlet: Outlet::default(),
            is_awake: || true,
            echo: None,
            track: None,
            bus_gains: [1.0; 5],
        }
    }

    /// Where a sound is beside the head of a listener with headphones: so many
    /// metres to the right of it, above it and behind it. `None` for what has
    /// no place, and with loudspeakers.
    fn beside_head(&self, desc: &PlayDesc) -> Option<Vec3> {
        let place = desc
            .position
            .filter(|_| self.outlet == Outlet::Headphones)?;
        let offset = (place - self.listener.translation).as_vec3();
        Some(self.listener.rotation.inverse().rotate(offset))
    }

    /// The gain and the side (-1 left to 1 right) a sound is heard at.
    fn heard(&self, desc: &PlayDesc) -> (f32, f32) {
        let base = if desc.gain.is_finite() {
            desc.gain.max(0.0)
        } else {
            0.0
        } * self.bus_gains[bus_index(desc.bus)];
        let Some(position) = desc.position else {
            return (base, 0.0);
        };
        let offset: DVec3 = position - self.listener.translation;
        let distance = offset.length() as f32;
        if !distance.is_finite() {
            return (0.0, 0.0);
        }
        let reference = desc.reference_distance_m.max(0.01);
        let farthest = desc.max_distance_m.max(reference);
        if distance >= farthest {
            return (0.0, 0.0);
        }
        // Inverse distance, faded to nothing over the last fifth of the
        // range so a sound does not cut out at its edge.
        let inverse = reference / distance.max(reference);
        let edge = ((farthest - distance) / (farthest * 0.2)).clamp(0.0, 1.0);
        let side = if self.outlet == Outlet::Speakers && distance > 0.05 {
            let right = self.listener.rotation.rotate(Vec3::X).as_dvec3();
            (offset.dot(right) as f32 / distance).clamp(-1.0, 1.0) * WIDEST_PAN
        } else {
            0.0
        };
        (base * inverse * edge, side)
    }

    /// How fast a sound is played: as asked, and faster as it comes nearer.
    fn rate(&self, desc: &PlayDesc) -> f64 {
        let asked = f64::from(desc.pitch.clamp(PITCH_RANGE.0, PITCH_RANGE.1));
        let Some(position) = desc.position else {
            return asked;
        };
        let away = (position - self.listener.translation).normalize_or(DVec3::ZERO);
        let follows = self.listener_velocity.as_dvec3().dot(away);
        let leaves = desc.velocity.as_dvec3().dot(away);
        let ratio = (SOUND_M_S + follows) / (SOUND_M_S + leaves).max(1.0);
        if ratio.is_finite() {
            asked * ratio.clamp(DOPPLER_RANGE.0, DOPPLER_RANGE.1)
        } else {
            asked
        }
    }

    /// Plays something, if there is a device.
    fn send_off<D: SoundData>(
        &mut self,
        sound: D,
        desc: &PlayDesc,
    ) -> Result<Option<(D::Handle, WayHandle)>, AudioError> {
        let beside_head = self.beside_head(desc);
        let (Some(track), Some(echo)) = (&mut self.track, &self.echo) else {
            return Ok(None);
        };
        let sent = track.play(OnItsWay {
            sound,
            clear_below_hz: desc.clear_below_hz,
            echo: decibels(share(desc.echo)),
            basin: echo.basin.clone(),
            beside_head,
        });
        sent.map(Some).map_err(|_| AudioError::NoDevice)
    }

    /// Has every sound with a position heard from where it is to the listener
    /// now.
    fn place_anew(&mut self) {
        let placed: Vec<u64> = self
            .voices
            .iter()
            .filter(|(_, voice)| voice.desc.position.is_some())
            .map(|(id, _)| *id)
            .collect();
        for id in placed {
            self.apply(id);
        }
    }

    fn open_live(&mut self, sound: LiveSound, desc: PlayDesc) -> Result<VoiceHandle, AudioError> {
        if !self.make_room() {
            return Err(AudioError::NoDevice);
        }
        let (playing, way) = match self.send_off(sound, &desc)? {
            Some((tap, way)) => (Playing::Live(tap), Some(way)),
            None => (Playing::Nowhere, None),
        };
        Ok(self.keep(Voice {
            playing,
            live: true,
            desc,
            way,
        }))
    }

    fn apply(&mut self, id: u64) {
        let Some(desc) = self.voices.get(&id).map(|voice| voice.desc) else {
            return;
        };
        let (gain, side) = self.heard(&desc);
        let rate = self.rate(&desc);
        let beside_head = self.beside_head(&desc);
        let Some(voice) = self.voices.get_mut(&id) else {
            return;
        };
        if let Some(way) = &mut voice.way {
            let echo = decibels(share(desc.echo));
            way.set(desc.clear_below_hz, echo, beside_head, smooth());
        }
        match &mut voice.playing {
            Playing::Loaded(handle) => handle.set(decibels(gain), side, rate, smooth()),
            Playing::Live(tap) => tap.set_level(gain, side),
            Playing::Nowhere => {}
        }
    }

    fn forget_finished(&mut self) {
        self.voices.retain(|_, voice| voice.is_playing());
    }

    fn keep(&mut self, voice: Voice) -> VoiceHandle {
        let id = self.next_id;
        self.next_id += 1;
        self.voices.insert(id, voice);
        VoiceHandle(id)
    }

    /// The feeding end of a stream, or `None` when there is no device to
    /// play it.
    fn stream(&self, stream: VoiceHandle) -> Result<Option<&Tap>, AudioError> {
        let voice = self
            .voices
            .get(&stream.0)
            .filter(|voice| voice.live)
            .ok_or(AudioError::UnknownVoice(stream))?;
        Ok(match &voice.playing {
            Playing::Live(tap) => Some(tap),
            Playing::Loaded(_) | Playing::Nowhere => None,
        })
    }

    /// Stops the oldest sound that has an end when every voice is taken.
    fn make_room(&mut self) -> bool {
        self.forget_finished();
        if self.voices.len() < MAX_VOICES {
            return true;
        }
        let oldest = self
            .voices
            .iter()
            .find(|(_, voice)| !voice.desc.looped && !voice.live)
            .map(|(id, _)| *id);
        match oldest.and_then(|id| self.voices.remove(&id)) {
            Some(mut voice) => {
                if let Playing::Loaded(handle) = &mut voice.playing {
                    handle.stop(smooth());
                }
                true
            }
            None => false,
        }
    }
}

impl<B: Backend + Send> AudioPort for Mixer<B>
where
    AudioManager<B>: Send,
{
    fn capabilities(&self) -> AudioCapabilities {
        AudioCapabilities {
            adapter_name: "kira".to_owned(),
            audible: self.manager.is_some(),
            spatial: true,
            max_voices: MAX_VOICES as u32,
        }
    }

    fn load_sound_within(&mut self, bytes: &[u8], most_s: f64) -> Result<SoundHandle, AudioError> {
        if bytes.len() > MAX_SOUND_BYTES {
            return Err(AudioError::Malformed(format!(
                "the sound is {} bytes; the most accepted is {MAX_SOUND_BYTES}",
                bytes.len()
            )));
        }
        let data = decode::decode(bytes, most_s)?;
        let id = self.next_id;
        self.next_id += 1;
        self.sounds.insert(id, data);
        Ok(SoundHandle(id))
    }

    fn unload_sound(&mut self, sound: SoundHandle) -> Result<(), AudioError> {
        // Voices already playing keep their own share of the data.
        self.sounds
            .remove(&sound.0)
            .map(|_| ())
            .ok_or(AudioError::UnknownSound(sound))
    }

    fn play(&mut self, sound: SoundHandle, desc: PlayDesc) -> Result<VoiceHandle, AudioError> {
        let recorded = self
            .sounds
            .get(&sound.0)
            .ok_or(AudioError::UnknownSound(sound))?;
        let (gain, side) = self.heard(&desc);
        let loaded = Loaded {
            sound: recorded.clone(),
            looped: desc.looped,
            loudness: decibels(gain),
            side,
            rate: self.rate(&desc),
        };
        if !self.make_room() {
            return Err(AudioError::NoDevice);
        }
        // What is played to a device that sleeps would all be heard at once when it wakes. By then
        // it is long over, unless it has no end.
        let is_missed = !desc.looped && !(self.is_awake)();
        let begun = if is_missed {
            None
        } else {
            self.send_off(loaded, &desc)?
        };
        let (playing, way) = match begun {
            Some((handle, way)) => (Playing::Loaded(handle), Some(way)),
            None => (Playing::Nowhere, None),
        };
        Ok(self.keep(Voice {
            playing,
            live: false,
            desc,
            way,
        }))
    }

    fn open_stream(
        &mut self,
        sample_rate_hz: u32,
        desc: PlayDesc,
    ) -> Result<VoiceHandle, AudioError> {
        let (gain, side) = self.heard(&desc);
        self.open_live(LiveSound::new(sample_rate_hz, gain, side), desc)
    }

    fn open_wide_stream(
        &mut self,
        sample_rate_hz: u32,
        desc: PlayDesc,
    ) -> Result<VoiceHandle, AudioError> {
        let desc = PlayDesc {
            position: None,
            ..desc
        };
        let (gain, _) = self.heard(&desc);
        self.open_live(LiveSound::wide(sample_rate_hz, gain), desc)
    }

    fn feed_stream(&mut self, stream: VoiceHandle, samples: &[f32]) -> Result<(), AudioError> {
        if let Some(tap) = self.stream(stream)? {
            tap.feed(samples);
        }
        Ok(())
    }

    fn stream_waiting_seconds(&self, stream: VoiceHandle) -> Result<f64, AudioError> {
        Ok(self.stream(stream)?.map_or(0.0, Tap::waiting_seconds))
    }

    fn update_voice(&mut self, voice: VoiceHandle, desc: PlayDesc) -> Result<(), AudioError> {
        let held = self
            .voices
            .get_mut(&voice.0)
            .ok_or(AudioError::UnknownVoice(voice))?;
        // Whether a sound loops is fixed when it starts.
        held.desc = PlayDesc {
            looped: held.desc.looped,
            ..desc
        };
        self.apply(voice.0);
        Ok(())
    }

    fn stop(&mut self, voice: VoiceHandle, fade_out_seconds: f32) -> Result<(), AudioError> {
        let mut held = self
            .voices
            .remove(&voice.0)
            .ok_or(AudioError::UnknownVoice(voice))?;
        let seconds = if fade_out_seconds.is_finite() {
            f64::from(fade_out_seconds).clamp(SMOOTHING_SECONDS, 60.0)
        } else {
            SMOOTHING_SECONDS
        };
        match &mut held.playing {
            Playing::Loaded(handle) => handle.stop(Tween {
                duration: Duration::from_secs_f64(seconds),
                ..Tween::default()
            }),
            Playing::Live(tap) => tap.end(seconds),
            Playing::Nowhere => {}
        }
        Ok(())
    }

    fn set_space(&mut self, space: Space) {
        if let Some(Echo { reverb, .. }) = &mut self.echo {
            reverb.set_feedback(left_each_round(space.dies_s), smooth());
            reverb.set_damping(f64::from(share(space.dulls)), smooth());
        }
    }

    fn set_listener(&mut self, transform: Transform, velocity: Vec3) {
        self.listener = transform;
        self.listener_velocity = velocity;
        self.forget_finished();
        self.place_anew();
    }

    fn set_outlet(&mut self, outlet: Outlet) {
        if self.outlet != outlet {
            self.outlet = outlet;
            self.place_anew();
        }
    }

    fn set_bus_gain(&mut self, bus: AudioBus, gain: f32) {
        self.bus_gains[bus_index(bus)] = if gain.is_finite() { gain.max(0.0) } else { 0.0 };
        let on_bus: Vec<u64> = self
            .voices
            .iter()
            .filter(|(_, voice)| voice.desc.bus == bus)
            .map(|(id, _)| *id)
            .collect();
        for id in on_bus {
            self.apply(id);
        }
    }

    fn keep_played(&mut self, keep: bool) {
        self.ears.keep(keep);
    }

    fn take_played(&mut self) -> Played {
        self.ears.take()
    }

    fn open_tape(&mut self, rate_hz: u32) -> Option<Box<dyn AudioTape>> {
        let tape = Tape::new(rate_hz);
        let mut mixer = Mixer::<Tape>::open(tape.clone());
        // Both hold the same samples, so a tape takes no more memory for them.
        mixer.sounds = self.sounds.clone();
        mixer.next_id = self.next_id;
        mixer.manager.is_some().then(|| {
            let taped: Box<dyn AudioTape> = Box::new(Taped { mixer, tape });
            taped
        })
    }

    fn active_voices(&self) -> usize {
        self.voices
            .values()
            .filter(|voice| voice.is_playing())
            .count()
    }
}

/// Sound that goes onto a tape, and the tape.
struct Taped {
    mixer: Mixer<Tape>,
    tape: Tape,
}

impl AudioTape for Taped {
    fn wind(&mut self, moments: u32) -> Vec<f32> {
        self.tape.wind_moments(moments)
    }
}

/// Passes every call on to a mixer that is held.
macro_rules! through_its_mixer {
    ($holder:ty, $mixer:tt) => {
        impl AudioPort for $holder {
            fn capabilities(&self) -> AudioCapabilities {
                self.$mixer.capabilities()
            }
            fn load_sound_within(
                &mut self,
                bytes: &[u8],
                most_s: f64,
            ) -> Result<SoundHandle, AudioError> {
                self.$mixer.load_sound_within(bytes, most_s)
            }
            fn unload_sound(&mut self, sound: SoundHandle) -> Result<(), AudioError> {
                self.$mixer.unload_sound(sound)
            }
            fn play(
                &mut self,
                sound: SoundHandle,
                desc: PlayDesc,
            ) -> Result<VoiceHandle, AudioError> {
                self.$mixer.play(sound, desc)
            }
            fn open_stream(
                &mut self,
                sample_rate_hz: u32,
                desc: PlayDesc,
            ) -> Result<VoiceHandle, AudioError> {
                self.$mixer.open_stream(sample_rate_hz, desc)
            }
            fn open_wide_stream(
                &mut self,
                sample_rate_hz: u32,
                desc: PlayDesc,
            ) -> Result<VoiceHandle, AudioError> {
                self.$mixer.open_wide_stream(sample_rate_hz, desc)
            }
            fn set_outlet(&mut self, outlet: Outlet) {
                self.$mixer.set_outlet(outlet);
            }
            fn feed_stream(
                &mut self,
                stream: VoiceHandle,
                samples: &[f32],
            ) -> Result<(), AudioError> {
                self.$mixer.feed_stream(stream, samples)
            }
            fn stream_waiting_seconds(&self, stream: VoiceHandle) -> Result<f64, AudioError> {
                self.$mixer.stream_waiting_seconds(stream)
            }
            fn update_voice(
                &mut self,
                voice: VoiceHandle,
                desc: PlayDesc,
            ) -> Result<(), AudioError> {
                self.$mixer.update_voice(voice, desc)
            }
            fn stop(
                &mut self,
                voice: VoiceHandle,
                fade_out_seconds: f32,
            ) -> Result<(), AudioError> {
                self.$mixer.stop(voice, fade_out_seconds)
            }
            fn set_listener(&mut self, transform: Transform, velocity: Vec3) {
                self.$mixer.set_listener(transform, velocity);
            }
            fn set_space(&mut self, space: Space) {
                self.$mixer.set_space(space);
            }
            fn set_bus_gain(&mut self, bus: AudioBus, gain: f32) {
                self.$mixer.set_bus_gain(bus, gain);
            }
            fn keep_played(&mut self, keep: bool) {
                self.$mixer.keep_played(keep);
            }
            fn take_played(&mut self) -> Played {
                self.$mixer.take_played()
            }
            fn open_tape(&mut self, rate_hz: u32) -> Option<Box<dyn AudioTape>> {
                self.$mixer.open_tape(rate_hz)
            }
            fn active_voices(&self) -> usize {
                self.$mixer.active_voices()
            }
        }
    };
}

through_its_mixer!(KiraAudio, 0);
through_its_mixer!(Taped, mixer);

/// Sound through Kira and the machine's audio device.
pub struct KiraAudio(Mixer<Speaker>);

impl Default for KiraAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl KiraAudio {
    /// Opens the default audio device. If there is none the adapter is
    /// still usable and plays nothing; see [`KiraAudio::is_audible`].
    ///
    /// A browser lets its page be heard from the player's first press on.
    pub fn new() -> Self {
        let mixer = Mixer::open(Default::default());
        #[cfg(target_arch = "wasm32")]
        let mixer = Mixer {
            is_awake: page::is_awake,
            ..mixer
        };
        Self(mixer)
    }

    /// True when an audio device was opened.
    pub fn is_audible(&self) -> bool {
        self.0.manager.is_some()
    }
}

/// Sound that is played onto a tape at so many moments a second, in place of
/// a device, and the recorder that winds the tape. Nothing is heard and
/// nothing goes on until it is wound.
pub fn recorded(rate_hz: u32) -> (impl AudioPort, Recorder) {
    let tape = Tape::new(rate_hz);
    let recorder = Recorder::new(tape.clone());
    (Mixer::<Tape>::open(tape), recorder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::backend::mock::{MockBackend, MockBackendSettings};
    use ow_conformance::check_audio;
    use ow_math::Quat;

    /// A mixer with a real Kira manager that renders into memory.
    fn mock() -> Mixer<MockBackend> {
        let mixer = Mixer::<MockBackend>::open(MockBackendSettings { sample_rate: 8_000 });
        assert!(mixer.manager.is_some());
        mixer
    }

    /// A tenth of a second of a 440 Hz tone: 16-bit mono at 8 kHz.
    fn tone() -> Vec<u8> {
        let samples = 800u32;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(samples * 2).to_le_bytes());
        for n in 0..samples {
            let value = (f64::from(n) * 440.0 * std::f64::consts::TAU / 8000.0).sin() * 12_000.0;
            wav.extend_from_slice(&(value as i16).to_le_bytes());
        }
        wav
    }

    #[test]
    fn kira_passes_the_audio_conformance_checks() {
        check_audio(&mut mock()).into_result().unwrap();
    }

    #[test]
    fn without_a_device_the_adapter_still_passes_and_says_it_is_silent() {
        let mut silent = Mixer::<MockBackend>::new(None);
        assert!(!silent.capabilities().audible);
        check_audio(&mut silent).into_result().unwrap();
        // Whatever this machine has, the public adapter can be made and
        // behaves.
        let mut audio = KiraAudio::new();
        assert_eq!(audio.capabilities().audible, audio.is_audible());
        check_audio(&mut audio).into_result().unwrap();
    }

    #[test]
    fn a_tape_plays_what_was_loaded_beside_what_is_heard() {
        for mut mixer in [mock(), Mixer::<MockBackend>::new(None)] {
            let sound = mixer.load_sound(&tone()).unwrap();
            let mut tape = mixer.open_tape(48_000).unwrap();
            check_audio(tape.as_mut()).into_result().unwrap();
            assert_eq!(tape.wind(2_000), vec![0.0; 4_000]);
            let desc = PlayDesc {
                looped: true,
                ..PlayDesc::default()
            };
            tape.play(sound, desc).unwrap();
            mixer.unload_sound(sound).unwrap();
            let wound: Vec<f32> = (0..24).flat_map(|_| tape.wind(2_000)).collect();
            assert_eq!(wound.len(), 96_000);
            let left: Vec<f32> = wound[9_600..].iter().copied().step_by(2).collect();
            // A tone of 440 Hz goes up through nothing 440 times a second.
            let ups = left.windows(2).filter(|it| it[0] <= 0.0 && it[1] > 0.0);
            let hz = ups.count() as f64 * 48_000.0 / left.len() as f64;
            assert!((hz - 440.0).abs() < 5.0, "{hz} Hz");
            assert_eq!(mixer.active_voices(), 0);
        }
    }

    #[test]
    fn what_ends_is_not_kept_for_when_a_sleeping_device_wakes() {
        let mut mixer = mock();
        mixer.is_awake = || false;
        let sound = mixer.load_sound(&tone()).unwrap();
        for _ in 0..3 {
            mixer.play(sound, PlayDesc::default()).unwrap();
        }
        assert_eq!(mixer.active_voices(), 0);
        let goes_on = PlayDesc {
            looped: true,
            ..PlayDesc::default()
        };
        mixer.play(sound, goes_on).unwrap();
        assert_eq!(mixer.active_voices(), 1);
    }

    #[test]
    fn bytes_that_are_not_audio_are_refused_with_or_without_a_device() {
        assert!(mock().load_sound(b"this is not audio").is_err());
        assert!(
            Mixer::<MockBackend>::new(None)
                .load_sound(b"this is not audio")
                .is_err()
        );
    }

    #[test]
    fn a_placed_sound_is_quieter_with_distance_and_sits_on_its_side() {
        let mut mixer = mock();
        let here = DVec3::new(6.4e6, 0.0, 0.0);
        mixer.set_listener(Transform::from_translation(here), Vec3::ZERO);
        let at = |offset: DVec3| PlayDesc {
            position: Some(here + offset),
            reference_distance_m: 2.0,
            max_distance_m: 100.0,
            ..PlayDesc::default()
        };
        let (near, _) = mixer.heard(&at(DVec3::new(0.0, 0.0, -1.0)));
        assert_eq!(near, 1.0, "inside the reference distance");
        let (ahead, middle) = mixer.heard(&at(DVec3::new(0.0, 0.0, -10.0)));
        assert!((ahead - 0.2).abs() < 1e-6, "{ahead}");
        assert_eq!(middle, 0.0);
        let (_, right) = mixer.heard(&at(DVec3::new(10.0, 0.0, 0.0)));
        let (_, left) = mixer.heard(&at(DVec3::new(-10.0, 0.0, 0.0)));
        assert_eq!((right, left), (WIDEST_PAN, -WIDEST_PAN));
        let (far, _) = mixer.heard(&at(DVec3::new(0.0, 0.0, -100.0)));
        assert_eq!(far, 0.0);
        let (fading, _) = mixer.heard(&at(DVec3::new(0.0, 0.0, -90.0)));
        assert!(fading > 0.0 && fading < 2.0 / 90.0);

        // Turning the listener to face east puts what was ahead on the left.
        mixer.set_listener(
            Transform::from_translation(here)
                .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
            Vec3::ZERO,
        );
        let (_, side) = mixer.heard(&at(DVec3::new(0.0, 0.0, -10.0)));
        assert!((side + WIDEST_PAN).abs() < 1e-5, "{side}");

        // A sound with no position ignores all of that, but not its bus.
        mixer.set_bus_gain(AudioBus::Music, 0.5);
        let music = PlayDesc {
            bus: AudioBus::Music,
            gain: 0.8,
            ..PlayDesc::default()
        };
        assert_eq!(mixer.heard(&music), (0.4, 0.0));
    }

    #[test]
    fn a_short_sound_ends_by_itself_and_a_full_mixer_makes_room() {
        let mut mixer = mock();
        let sound = mixer.load_sound(&tone()).unwrap();
        let voice = mixer.play(sound, PlayDesc::default()).unwrap();
        assert_eq!(mixer.active_voices(), 1);
        // Render a quarter of a second: the tenth-of-a-second tone is over.
        if let Some(manager) = &mut mixer.manager {
            for _ in 0..2_000 {
                manager.backend_mut().on_start_processing();
                manager.backend_mut().process();
            }
        }
        assert_eq!(mixer.active_voices(), 0);
        mixer.set_listener(Transform::default(), Vec3::ZERO);
        assert!(mixer.stop(voice, 0.0).is_err(), "it had already finished");

        let looping = PlayDesc {
            looped: true,
            ..PlayDesc::default()
        };
        let kept = mixer.play(sound, looping).unwrap();
        for _ in 0..MAX_VOICES + 5 {
            mixer.play(sound, PlayDesc::default()).unwrap();
        }
        assert_eq!(mixer.active_voices(), MAX_VOICES);
        assert!(mixer.update_voice(kept, looping).is_ok(), "loops are kept");
    }

    #[test]
    fn what_is_played_can_be_taken_while_it_is_asked_for() {
        let mut mixer = mock();
        let sound = mixer.load_sound(&tone()).unwrap();
        let plays = |mixer: &mut Mixer<MockBackend>, keep: bool| {
            mixer.keep_played(keep);
            let desc = PlayDesc {
                looped: true,
                ..PlayDesc::default()
            };
            let voice = mixer.play(sound, desc).unwrap();
            if let Some(manager) = &mut mixer.manager {
                for _ in 0..500 {
                    manager.backend_mut().on_start_processing();
                    manager.backend_mut().process();
                }
            }
            mixer.stop(voice, 0.0).unwrap();
            mixer.take_played()
        };
        let played = plays(&mut mixer, true);
        assert_eq!(played.rate_hz, 8_000);
        assert!(played.samples.len() >= 500, "{}", played.samples.len());
        let loudest = played.samples.iter().fold(0.0, |most: f32, s| most.max(*s));
        assert!((0.3..0.4).contains(&loudest), "the tone, not {loudest}");
        assert!(plays(&mut mixer, false).samples.is_empty());
    }

    /// A recorded mixer that hears from `here`, with a tone loaded.
    fn taped() -> (Mixer<Tape>, Recorder, SoundHandle) {
        let tape = Tape::new(8_000);
        let recorder = Recorder::new(tape.clone());
        let mut mixer = Mixer::<Tape>::open(tape);
        let sound = mixer.load_sound(&tone()).unwrap();
        (mixer, recorder, sound)
    }

    fn looping() -> PlayDesc {
        PlayDesc {
            looped: true,
            ..PlayDesc::default()
        }
    }

    fn power(samples: &[f32]) -> f32 {
        samples.iter().map(|one| one * one).sum::<f32>() / samples.len().max(1) as f32
    }

    /// How often the left side of a recording goes up through nothing, a
    /// second.
    fn pitch_hz(samples: &[f32]) -> f64 {
        let left: Vec<f32> = samples.iter().step_by(2).copied().collect();
        let ups = left.windows(2).filter(|two| two[0] < 0.0 && two[1] >= 0.0);
        ups.count() as f64 * 8_000.0 / left.len() as f64
    }

    #[test]
    fn a_tape_passes_the_checks_and_holds_as_much_as_it_was_wound() {
        let (mut audio, recorder) = recorded(8_000);
        check_audio(&mut audio).into_result().unwrap();
        assert!(audio.capabilities().audible);
        for _ in 0..30 {
            recorder.wind(1.0 / 30.0);
        }
        assert_eq!(recorder.rate_hz(), 8_000);
        assert!(recorder.take().len().abs_diff(16_000) <= 2);
        assert!(recorder.take().is_empty());
    }

    #[test]
    fn a_muffled_voice_loses_its_high_part_and_gets_it_back() {
        let (mut mixer, recorder, sound) = taped();
        let voice = mixer.play(sound, looping()).unwrap();
        recorder.wind(0.5);
        let clear = power(&recorder.take());
        let muffled = PlayDesc {
            clear_below_hz: 110.0,
            ..looping()
        };
        mixer.update_voice(voice, muffled).unwrap();
        recorder.wind(1.0);
        recorder.take();
        recorder.wind(0.5);
        // Two octaves over the edge, a sixteenth is left of its size.
        let left = (power(&recorder.take()) / clear).sqrt();
        assert!((0.03..0.1).contains(&left), "{left}");
        mixer.update_voice(voice, looping()).unwrap();
        recorder.wind(1.0);
        recorder.take();
        recorder.wind(0.5);
        let back = power(&recorder.take()) / clear;
        assert!((back - 1.0).abs() < 0.05, "{back}");
    }

    #[test]
    fn an_echo_goes_on_after_the_sound_and_dies_away() {
        let after = |echo: f32| {
            let (mut mixer, recorder, sound) = taped();
            mixer.set_space(Space {
                dies_s: 1.0,
                dulls: 0.2,
            });
            mixer
                .play(
                    sound,
                    PlayDesc {
                        echo,
                        ..PlayDesc::default()
                    },
                )
                .unwrap();
            recorder.wind(0.2);
            let sounding = power(&recorder.take());
            recorder.wind(0.2);
            let soon = power(&recorder.take());
            recorder.wind(2.0);
            recorder.take();
            recorder.wind(0.2);
            (sounding, soon, power(&recorder.take()))
        };
        let (_, soon, late) = after(0.0);
        assert!(soon < 1e-9 && late < 1e-9, "{soon} {late}");
        let (sounding, soon, late) = after(1.0);
        assert!(soon > sounding * 1e-3 && soon < sounding, "{soon}");
        assert!(late < soon * 1e-3, "{late} after {soon}");
    }

    #[test]
    fn headphones_tell_sides_and_ahead_from_behind() {
        // The power of both ears for a sound at a place, with a click for a tone.
        let heard = |outlet: Outlet, place: DVec3| {
            let tape = Tape::new(48_000);
            let recorder = Recorder::new(tape.clone());
            let mut mixer = Mixer::<Tape>::open(tape);
            let hiss: Vec<u8> = (0..800_u32)
                .flat_map(|n| ((n.wrapping_mul(2_654_435_761) >> 18) as i16 - 8_192).to_le_bytes())
                .collect();
            let mut wav = tone();
            wav.truncate(44);
            wav[24..28].copy_from_slice(&48_000_u32.to_le_bytes());
            wav.extend_from_slice(&hiss);
            let sound = mixer.load_sound(&wav).unwrap();
            mixer.set_outlet(outlet);
            let at = PlayDesc {
                position: Some(place),
                reference_distance_m: 100.0,
                max_distance_m: 1_000.0,
                ..looping()
            };
            mixer.play(sound, at).unwrap();
            recorder.wind(0.5);
            let both = recorder.take();
            let ear = |side: usize| {
                let one: Vec<f32> = both.iter().skip(side).step_by(2).copied().collect();
                power(&one)
            };
            (ear(0), ear(1))
        };
        let [ahead, behind] = [-5.0, 5.0].map(|z| DVec3::new(0.0, 0.0, z));
        assert_eq!(
            heard(Outlet::Speakers, ahead),
            heard(Outlet::Speakers, behind)
        );
        let (left, right) = heard(Outlet::Headphones, ahead);
        assert!((left / right - 1.0).abs() < 0.01, "{left} {right}");
        let (duller, _) = heard(Outlet::Headphones, behind);
        assert!(duller < left * 0.6, "{duller} behind and {left} ahead");
        let (left, right) = heard(Outlet::Headphones, DVec3::new(-5.0, 0.0, 0.0));
        assert!(left > right * 3.0, "{left} {right}");
    }

    #[test]
    fn a_wide_stream_keeps_its_channels_apart() {
        let (mut mixer, recorder, _) = taped();
        let stream = mixer.open_wide_stream(8_000, PlayDesc::default()).unwrap();
        let fed: Vec<f32> = (0..1_600).map(|at| [0.5, -0.25][at % 2]).collect();
        mixer.feed_stream(stream, &fed).unwrap();
        assert!((mixer.stream_waiting_seconds(stream).unwrap() - 0.1).abs() < 1e-9);
        recorder.wind(0.05);
        let played = recorder.take();
        assert!((played[200] - 0.5).abs() < 1e-3 && (played[201] + 0.25).abs() < 1e-3);
        assert!((mixer.stream_waiting_seconds(stream).unwrap() - 0.05).abs() < 0.01);
    }

    #[test]
    fn what_comes_nearer_is_higher_and_what_leaves_is_lower() {
        let heard = |speed: f32, follows: f32| {
            let (mut mixer, recorder, sound) = taped();
            mixer.set_listener(Transform::default(), Vec3::X * follows);
            let desc = PlayDesc {
                position: Some(DVec3::X * 10.0),
                velocity: Vec3::X * speed,
                reference_distance_m: 100.0,
                max_distance_m: 1_000.0,
                ..looping()
            };
            mixer.play(sound, desc).unwrap();
            recorder.wind(2.0);
            pitch_hz(&recorder.take())
        };
        let still = heard(0.0, 0.0);
        let is_near = |heard: f64, times: f64| (heard / still - times).abs() < 0.01;
        assert!(is_near(heard(-34.3, 0.0), 1.0 / 0.9));
        assert!(is_near(heard(34.3, 0.0), 1.0 / 1.1));
        // Side by side nothing changes.
        assert!(is_near(heard(30.0, 30.0), 1.0));
    }

    #[test]
    fn many_loud_sounds_are_turned_down_and_not_cut_off() {
        let (mut mixer, recorder, sound) = taped();
        for _ in 0..12 {
            mixer.play(sound, looping()).unwrap();
        }
        recorder.wind(1.0);
        let played = recorder.take();
        let loudest = played
            .iter()
            .fold(0.0, |most: f32, one| most.max(one.abs()));
        assert!((0.9..=0.96).contains(&loudest), "{loudest}");
        // A tone that is cut off is square: nearly all of it at its most.
        let at_most = played.iter().filter(|one| one.abs() > 0.94).count();
        assert!(at_most * 5 < played.len(), "{at_most} of {}", played.len());
    }

    #[test]
    fn voices_that_come_and_go_do_not_use_the_tracks_up() {
        let (mut mixer, recorder, sound) = taped();
        for _ in 0..MOST_ENDING * 3 {
            let voice = mixer.play(sound, looping()).unwrap();
            mixer.stop(voice, 0.0).unwrap();
            recorder.wind(0.02);
        }
    }
}
