//! The platform adapter for desktop computers and servers.
//!
//! It finds out what the machine offers and provides [`PacedHost`], a frame
//! loop with no window for the dedicated server, [`FileStorage`], blobs as
//! files under a folder, [`FolderFiles`], what players pass on to each other,
//! [`StderrTelemetry`], log lines on standard error,
//! [`TimedTelemetry`], how long the parts of a frame take,
//! [`WorkerTasks`], jobs run beside the frame, and [`ToneMicrophone`], a
//! stand-in for someone speaking, and [`SystemNarrator`], which reads
//! aloud with the voices the system has. [`StopAsked`] says when the system asks the program
//! to stop, for which it uses `ctrlc`. [`DeviceWatch`] knows what memory the program takes,
//! by `memory-stats`, and what the battery holds, by `starship-battery`; [`StopWatch`]
//! notices that the game stopped by itself. The rest needs nothing beyond the standard library.

mod device_token;
mod device_watch;
mod file_storage;
mod folder_files;
mod minute_log;
mod paced_host;
mod probe;
mod secret;
mod stderr_telemetry;
mod stop;
mod stop_report;
mod system_narrator;
mod timed_telemetry;
mod tone_microphone;
mod worker_tasks;

pub use device_token::device_token;
pub use device_watch::{DeviceWatch, memory_used_bytes};
pub use file_storage::FileStorage;
pub use folder_files::FolderFiles;
pub use minute_log::MinuteLog;
pub use paced_host::PacedHost;
pub use probe::probe;
pub use secret::secret_number;
pub use stderr_telemetry::StderrTelemetry;
pub use stop::StopAsked;
pub use stop_report::{Notes, StopWatch};
pub use system_narrator::SystemNarrator;
pub use timed_telemetry::{TimedTelemetry, Timings, print_timings};
pub use tone_microphone::ToneMicrophone;
pub use worker_tasks::WorkerTasks;
