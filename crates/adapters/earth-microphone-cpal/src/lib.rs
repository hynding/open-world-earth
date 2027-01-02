//! The microphone port implemented with cpal.
//!
//! [`DeviceMicrophone`] listens to the computer's default microphone. The
//! device is opened and closed on a thread of its own, since either can take
//! a while and some systems ask the person first. No cpal type appears in
//! this crate's interface.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, Error, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use ow_port_voice::{MicrophonePort, MicrophoneState, Resampler, VOICE_RATE_HZ};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The most speech kept for a reader that does not come, in samples: two
/// seconds.
const KEPT_MOST: usize = 2 * VOICE_RATE_HZ as usize;

/// What the device's thread and the reader share.
struct Heard {
    state: MicrophoneState,
    speech: Vec<f32>,
}

fn lock(heard: &Mutex<Heard>) -> MutexGuard<'_, Heard> {
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One opening of the microphone. Dropping it closes the device.
struct Listening {
    heard: Arc<Mutex<Heard>>,
    /// Nothing is ever sent: the thread keeps the device open until this
    /// end is gone.
    _open: Sender<()>,
}

/// The computer's default microphone.
#[derive(Default)]
pub struct DeviceMicrophone {
    listening: Option<Listening>,
}

impl DeviceMicrophone {
    /// The microphone, closed. No device is touched until it is opened.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Listens to a device whose samples are of type `T`.
fn stream_of<T>(
    device: &Device,
    config: StreamConfig,
    mut resampler: Resampler,
    heard: Arc<Mutex<Heard>>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let failed = Arc::clone(&heard);
    device
        .build_input_stream(
            config,
            move |samples: &[T], _: &_| {
                let mono: Vec<f32> = samples
                    .chunks(channels)
                    .map(|each| {
                        each.iter().map(|one| one.to_sample::<f32>()).sum::<f32>() / channels as f32
                    })
                    .collect();
                let speech = resampler.take(&mono);
                let mut heard = lock(&heard);
                heard.speech.extend(speech);
                let over = heard.speech.len().saturating_sub(KEPT_MOST);
                heard.speech.drain(..over);
            },
            move |error: Error| {
                // These pass by themselves.
                if !matches!(
                    error.kind(),
                    ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
                ) {
                    lock(&failed).state = MicrophoneState::Failed(error.to_string());
                }
            },
            None,
        )
        .map_err(|error| error.to_string())
}

/// Opens the default microphone and starts it.
fn open(heard: &Arc<Mutex<Heard>>) -> Result<Stream, String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("there is no microphone")?;
    let config = device
        .default_input_config()
        .map_err(|error| error.to_string())?;
    let format = config.sample_format();
    let config: StreamConfig = config.into();
    let resampler = Resampler::from_rate(config.sample_rate)
        .ok_or_else(|| format!("it samples {} times a second", config.sample_rate))?;
    let heard = Arc::clone(heard);
    let stream = match format {
        SampleFormat::I8 => stream_of::<i8>(&device, config, resampler, heard),
        SampleFormat::I16 => stream_of::<i16>(&device, config, resampler, heard),
        SampleFormat::I32 => stream_of::<i32>(&device, config, resampler, heard),
        SampleFormat::U8 => stream_of::<u8>(&device, config, resampler, heard),
        SampleFormat::U16 => stream_of::<u16>(&device, config, resampler, heard),
        SampleFormat::F32 => stream_of::<f32>(&device, config, resampler, heard),
        SampleFormat::F64 => stream_of::<f64>(&device, config, resampler, heard),
        other => Err(format!("its samples are {other}, which are not read here")),
    }?;
    stream.play().map_err(|error| error.to_string())?;
    Ok(stream)
}

/// Keeps the device open until the other end of `closed` is gone.
fn listen(heard: &Arc<Mutex<Heard>>, closed: &Receiver<()>) {
    match open(heard) {
        Ok(_stream) => {
            {
                let mut heard = lock(heard);
                // It may have failed already.
                if heard.state == MicrophoneState::Opening {
                    heard.state = MicrophoneState::Open;
                }
            }
            let _ = closed.recv();
        }
        Err(why) => lock(heard).state = MicrophoneState::Failed(why),
    }
}

impl MicrophonePort for DeviceMicrophone {
    fn adapter_name(&self) -> String {
        "cpal".to_owned()
    }

    fn open(&mut self) {
        if matches!(
            self.state(),
            MicrophoneState::Opening | MicrophoneState::Open
        ) {
            return;
        }
        let heard = Arc::new(Mutex::new(Heard {
            state: MicrophoneState::Opening,
            speech: Vec::new(),
        }));
        let (sender, closed) = channel();
        let shared = Arc::clone(&heard);
        std::thread::spawn(move || listen(&shared, &closed));
        self.listening = Some(Listening {
            heard,
            _open: sender,
        });
    }

    fn close(&mut self) {
        self.listening = None;
    }

    fn state(&mut self) -> MicrophoneState {
        self.listening
            .as_ref()
            .map_or(MicrophoneState::Closed, |listening| {
                lock(&listening.heard).state.clone()
            })
    }

    fn read(&mut self) -> Vec<f32> {
        self.listening
            .as_ref()
            .map(|listening| std::mem::take(&mut lock(&listening.heard).speech))
            .unwrap_or_default()
    }
    fn hears_loudspeakers(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_conformance::check_microphone;
    use std::time::{Duration, Instant};

    #[test]
    fn whatever_this_computer_has_the_microphone_passes_the_checks() {
        check_microphone(&mut DeviceMicrophone::new())
            .into_result()
            .unwrap();
    }

    #[test]
    fn opening_ends_in_listening_or_a_reason() {
        let mut microphone = DeviceMicrophone::new();
        microphone.open();
        let since = Instant::now();
        while microphone.state() == MicrophoneState::Opening {
            assert!(since.elapsed() < Duration::from_secs(20), "still opening");
            std::thread::sleep(Duration::from_millis(10));
        }
        if let MicrophoneState::Failed(why) = microphone.state() {
            assert!(!why.is_empty() && microphone.read().is_empty());
        }
    }
}
