#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The native adapters against their ports' conformance checks.

use earth_platform_native::{
    DeviceWatch, FileStorage, StderrTelemetry, TimedTelemetry, WorkerTasks,
};
use ow_conformance::{check_device, check_storage, check_task, check_telemetry};
use ow_port_storage::{StorageError, StoragePort};
use ow_port_telemetry::Severity;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("earth-storage-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn file_storage_passes_the_storage_checks() {
    let folder = scratch("writable");
    check_storage(&mut FileStorage::new(&folder))
        .into_result()
        .unwrap();
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn read_only_file_storage_passes_and_reads_what_is_there() {
    let folder = scratch("read-only");
    std::fs::create_dir_all(folder.join("terrain/base")).unwrap();
    std::fs::write(folder.join("terrain/base/index.txt"), b"owtiles 1").unwrap();
    let mut storage = FileStorage::read_only(&folder);
    check_storage(&mut storage).into_result().unwrap();
    let id = storage.read("terrain/base/index.txt");
    let started = Instant::now();
    let answer = loop {
        if let Some(answer) = storage.poll().into_iter().find(|answer| answer.id == id) {
            break answer;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "no answer");
        std::thread::sleep(Duration::from_millis(1));
    };
    assert_eq!(answer.result, Ok(b"owtiles 1".to_vec()));
    let refused = storage.write("x.bin", vec![1]);
    let answers = storage.poll();
    assert!(
        answers
            .iter()
            .any(|answer| answer.id == refused && answer.result == Err(StorageError::ReadOnly))
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn stderr_telemetry_passes_the_telemetry_checks() {
    check_telemetry(&mut StderrTelemetry::new(Severity::Warning))
        .into_result()
        .unwrap();
}

#[test]
fn worker_threads_pass_the_task_checks() {
    for threads in [1, 3] {
        check_task(&mut WorkerTasks::with_threads(threads))
            .into_result()
            .unwrap();
    }
    check_task(&mut WorkerTasks::for_this_machine())
        .into_result()
        .unwrap();
}

#[test]
fn timed_telemetry_passes_the_telemetry_checks() {
    let log = Box::new(StderrTelemetry::new(Severity::Warning));
    check_telemetry(&mut TimedTelemetry::new(log))
        .into_result()
        .unwrap();
    let log = Box::new(StderrTelemetry::new(Severity::Warning));
    check_telemetry(&mut TimedTelemetry::when_watched(log))
        .into_result()
        .unwrap();
}

#[test]
fn a_watched_computer_passes_the_device_checks() {
    check_device(&mut DeviceWatch::new(None))
        .into_result()
        .unwrap();
}

#[test]
fn a_folder_of_files_conforms() {
    let folder = std::env::temp_dir().join(format!("earth-files-{}", std::process::id()));
    let mut files = earth_platform_native::FolderFiles::new(&folder);
    let report = ow_conformance::check_files(&mut files);
    std::fs::remove_dir_all(&folder).unwrap();
    report.into_result().unwrap();
}
