//! The audio port implemented with Kira.
//!
//! [`KiraAudio`] decodes sounds and plays them through the device Kira
//! opens. Where a sound has a position, the adapter makes it quieter with
//! distance and moves it left or right of the listener itself, so any
//! number of placed sounds share one mixer track. When the machine has no
//! audio device the adapter still decodes and keeps count, and says in its
//! capabilities that nothing is audible. No Kira type appears in this
//! crate's interface.

mod ears;
mod stream;

use ears::Ears;
use kira::backend::Backend;
use kira::sound::PlaybackState;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::track::MainTrackBuilder;
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Tween};
use ow_math::{DVec3, Transform, Vec3};
use ow_port_audio::{
    AudioBus, AudioCapabilities, AudioError, AudioPort, PlayDesc, Played, SoundHandle, VoiceHandle,
};
use std::collections::BTreeMap;
use std::io::Cursor;
use std::time::Duration;
use stream::{LiveSound, Tap};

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

/// What plays a sound.
enum Playing {
    /// Nothing: there is no device.
    Nowhere,
    /// Kira, from a sound that was loaded.
    Loaded(StaticSoundHandle),
    /// Kira, from what is fed to it.
    Live(Tap),
}

/// One playing sound.
struct Voice {
    playing: Playing,
    /// Whether it is a stream, which plays until it is stopped.
    live: bool,
    desc: PlayDesc,
}

impl Voice {
    fn is_playing(&self) -> bool {
        match &self.playing {
            Playing::Loaded(handle) => handle.state() != PlaybackState::Stopped,
            Playing::Live(_) => true,
            // With nothing to play it, only what has no end lasts.
            Playing::Nowhere => self.desc.looped || self.live,
        }
    }
}

/// The mixer, over whichever backend carries the sound.
struct Mixer<B: Backend> {
    manager: Option<AudioManager<B>>,
    sounds: BTreeMap<u64, StaticSoundData>,
    voices: BTreeMap<u64, Voice>,
    next_id: u64,
    listener: Transform,
    bus_gains: [f32; 5],
    ears: Ears,
}

impl<B: Backend> Mixer<B> {
    /// A mixer over a backend, or over nothing if it cannot be opened.
    fn open(backend_settings: B::Settings) -> Self
    where
        B::Settings: Default,
    {
        let ears = Ears::default();
        let settings = AudioManagerSettings::<B> {
            main_track_builder: MainTrackBuilder::new().with_effect(ears.clone()),
            backend_settings,
            ..AudioManagerSettings::<B>::default()
        };
        Self {
            ears,
            ..Self::new(AudioManager::<B>::new(settings).ok())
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
            bus_gains: [1.0; 5],
        }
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
        let side = if distance > 0.05 {
            let right = self.listener.rotation.rotate(Vec3::X).as_dvec3();
            (offset.dot(right) as f32 / distance).clamp(-1.0, 1.0) * WIDEST_PAN
        } else {
            0.0
        };
        (base * inverse * edge, side)
    }

    fn apply(&mut self, id: u64) {
        let Some(desc) = self.voices.get(&id).map(|voice| voice.desc) else {
            return;
        };
        let (gain, side) = self.heard(&desc);
        match self.voices.get_mut(&id).map(|voice| &mut voice.playing) {
            Some(Playing::Loaded(handle)) => {
                handle.set_volume(decibels(gain), smooth());
                handle.set_panning(side, smooth());
                handle.set_playback_rate(
                    f64::from(desc.pitch.clamp(PITCH_RANGE.0, PITCH_RANGE.1)),
                    smooth(),
                );
            }
            Some(Playing::Live(tap)) => tap.set_level(gain, side),
            Some(Playing::Nowhere) | None => {}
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

    fn load_sound(&mut self, bytes: &[u8]) -> Result<SoundHandle, AudioError> {
        if bytes.len() > MAX_SOUND_BYTES {
            return Err(AudioError::Malformed(format!(
                "the sound is {} bytes; the most accepted is {MAX_SOUND_BYTES}",
                bytes.len()
            )));
        }
        let data = StaticSoundData::from_cursor(Cursor::new(bytes.to_vec()))
            .map_err(|error| AudioError::Malformed(error.to_string()))?;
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
        let data = self
            .sounds
            .get(&sound.0)
            .ok_or(AudioError::UnknownSound(sound))?;
        let (gain, side) = self.heard(&desc);
        let mut data = data
            .volume(decibels(gain))
            .panning(side)
            .playback_rate(f64::from(desc.pitch.clamp(PITCH_RANGE.0, PITCH_RANGE.1)));
        if desc.looped {
            data = data.loop_region(..);
        }
        if !self.make_room() {
            return Err(AudioError::NoDevice);
        }
        let playing = match &mut self.manager {
            Some(manager) => Playing::Loaded(manager.play(data).map_err(|_| AudioError::NoDevice)?),
            None => Playing::Nowhere,
        };
        Ok(self.keep(Voice {
            playing,
            live: false,
            desc,
        }))
    }

    fn open_stream(
        &mut self,
        sample_rate_hz: u32,
        desc: PlayDesc,
    ) -> Result<VoiceHandle, AudioError> {
        if !self.make_room() {
            return Err(AudioError::NoDevice);
        }
        let (gain, side) = self.heard(&desc);
        let playing = match &mut self.manager {
            Some(manager) => {
                let sound = LiveSound::new(sample_rate_hz, gain, side);
                Playing::Live(manager.play(sound).map_err(|_| AudioError::NoDevice)?)
            }
            None => Playing::Nowhere,
        };
        Ok(self.keep(Voice {
            playing,
            live: true,
            desc,
        }))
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

    fn set_listener(&mut self, transform: Transform, _velocity: Vec3) {
        self.listener = transform;
        self.forget_finished();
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

    fn active_voices(&self) -> usize {
        self.voices
            .values()
            .filter(|voice| voice.is_playing())
            .count()
    }
}

/// Sound through Kira and the machine's audio device.
pub struct KiraAudio(Mixer<DefaultBackend>);

impl Default for KiraAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl KiraAudio {
    /// Opens the default audio device. If there is none the adapter is
    /// still usable and plays nothing; see [`KiraAudio::is_audible`].
    pub fn new() -> Self {
        Self(Mixer::open(Default::default()))
    }

    /// True when an audio device was opened.
    pub fn is_audible(&self) -> bool {
        self.0.manager.is_some()
    }
}

impl AudioPort for KiraAudio {
    fn capabilities(&self) -> AudioCapabilities {
        self.0.capabilities()
    }
    fn load_sound(&mut self, bytes: &[u8]) -> Result<SoundHandle, AudioError> {
        self.0.load_sound(bytes)
    }
    fn unload_sound(&mut self, sound: SoundHandle) -> Result<(), AudioError> {
        self.0.unload_sound(sound)
    }
    fn play(&mut self, sound: SoundHandle, desc: PlayDesc) -> Result<VoiceHandle, AudioError> {
        self.0.play(sound, desc)
    }
    fn open_stream(
        &mut self,
        sample_rate_hz: u32,
        desc: PlayDesc,
    ) -> Result<VoiceHandle, AudioError> {
        self.0.open_stream(sample_rate_hz, desc)
    }
    fn feed_stream(&mut self, stream: VoiceHandle, samples: &[f32]) -> Result<(), AudioError> {
        self.0.feed_stream(stream, samples)
    }
    fn stream_waiting_seconds(&self, stream: VoiceHandle) -> Result<f64, AudioError> {
        self.0.stream_waiting_seconds(stream)
    }
    fn update_voice(&mut self, voice: VoiceHandle, desc: PlayDesc) -> Result<(), AudioError> {
        self.0.update_voice(voice, desc)
    }
    fn stop(&mut self, voice: VoiceHandle, fade_out_seconds: f32) -> Result<(), AudioError> {
        self.0.stop(voice, fade_out_seconds)
    }
    fn set_listener(&mut self, transform: Transform, velocity: Vec3) {
        self.0.set_listener(transform, velocity);
    }
    fn set_bus_gain(&mut self, bus: AudioBus, gain: f32) {
        self.0.set_bus_gain(bus, gain);
    }
    fn keep_played(&mut self, keep: bool) {
        self.0.keep_played(keep);
    }
    fn take_played(&mut self) -> Played {
        self.0.take_played()
    }
    fn active_voices(&self) -> usize {
        self.0.active_voices()
    }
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
}
