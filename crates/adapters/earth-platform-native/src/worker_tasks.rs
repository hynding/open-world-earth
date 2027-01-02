//! Jobs run by a few threads beside the one that draws.

use ow_port_task::{Job, TaskCapabilities, TaskId, TaskOutput, TaskPort};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

/// How many of the machine's threads are left to the frame itself: one for
/// the simulation and one for the renderer.
const LEFT_FOR_FRAMES: usize = 2;
/// The most threads worth having: past this, tiles wait for the disk or the
/// network and not for a processor.
const MOST_WORKERS: usize = 6;

/// A job that waits for a thread.
struct Waiting {
    priority: f32,
    id: TaskId,
    job: Job,
}

impl Ord for Waiting {
    /// The larger priority first, and among equals the one that came first.
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .total_cmp(&other.priority)
            .then(other.id.cmp(&self.id))
    }
}

impl PartialOrd for Waiting {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Waiting {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Waiting {}

#[derive(Default)]
struct Queue {
    waiting: BinaryHeap<Waiting>,
    closed: bool,
}

/// The queue of jobs, shared by whoever fills it and the threads.
#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
}

impl Shared {
    /// The next job to run, once there is one. `None` once the queue has
    /// closed.
    fn next(&self) -> Option<Waiting> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if queue.closed {
                return None;
            }
            if let Some(waiting) = queue.waiting.pop() {
                return Some(waiting);
            }
            queue = self
                .changed
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// The task port over a few threads of its own.
///
/// Jobs still waiting when it is dropped are not run; those running are
/// finished first.
pub struct WorkerTasks {
    shared: Arc<Shared>,
    finished: Receiver<(TaskId, TaskOutput)>,
    threads: Vec<JoinHandle<()>>,
    next_id: u64,
    pending: usize,
    /// Whether a poll waits for every job handed over before it.
    in_step: bool,
}

impl WorkerTasks {
    /// As many threads as this machine has to spare beside those that make
    /// the frames, and at least one.
    pub fn for_this_machine() -> Self {
        let threads = thread::available_parallelism().map_or(1, usize::from);
        Self::with_threads(
            threads
                .saturating_sub(LEFT_FOR_FRAMES)
                .clamp(1, MOST_WORKERS),
        )
    }

    /// Exactly `count` threads, but at least one.
    pub fn with_threads(count: usize) -> Self {
        let shared = Arc::new(Shared::default());
        let (answer, finished) = channel();
        let threads = (0..count.max(1))
            .filter_map(|_| {
                let (shared, answer) = (Arc::clone(&shared), answer.clone());
                thread::Builder::new()
                    .name("worker".to_owned())
                    .spawn(move || work(&shared, &answer))
                    .ok()
            })
            .collect();
        Self {
            shared,
            finished,
            threads,
            next_id: 0,
            pending: 0,
            in_step: false,
        }
    }

    /// The same threads, but every poll waits for all the jobs handed over
    /// before it and gives them in the order they came. A frame is as long as
    /// its jobs then, and the same frames come of the same jobs on a slow
    /// machine and a fast one.
    #[must_use]
    pub fn in_step(mut self) -> Self {
        self.in_step = true;
        self
    }
}

/// Runs a job. One that panics gives nothing, which whoever asked for it
/// finds is not what they wanted, and the thread lives on.
fn run(job: Job) -> TaskOutput {
    catch_unwind(AssertUnwindSafe(job)).unwrap_or_else(|_| Box::new(()))
}

/// What each thread does until the queue closes.
fn work(shared: &Shared, answer: &Sender<(TaskId, TaskOutput)>) {
    while let Some(Waiting { id, job, .. }) = shared.next() {
        if answer.send((id, run(job))).is_err() {
            return;
        }
    }
}

impl TaskPort for WorkerTasks {
    fn capabilities(&self) -> TaskCapabilities {
        TaskCapabilities {
            adapter_name: "worker threads".to_owned(),
            parallelism: u32::try_from(self.threads.len()).unwrap_or(1).max(1),
            runs_inline: false,
        }
    }

    fn spawn(&mut self, priority: f32, job: Job) -> TaskId {
        self.next_id += 1;
        let id = TaskId(self.next_id);
        self.pending += 1;
        self.shared
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .waiting
            .push(Waiting { priority, id, job });
        self.shared.changed.notify_one();
        id
    }

    fn poll(&mut self) -> Vec<(TaskId, TaskOutput)> {
        if self.threads.is_empty() {
            // The system would not start a thread: the jobs are run here.
            let mut queue = self
                .shared
                .queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let waiting = std::mem::take(&mut queue.waiting);
            drop(queue);
            self.pending = 0;
            return waiting
                .into_sorted_vec()
                .into_iter()
                .rev()
                .map(|waiting| (waiting.id, run(waiting.job)))
                .collect();
        }
        let mut done: Vec<_> = self.finished.try_iter().collect();
        if self.in_step {
            while done.len() < self.pending {
                // Every job is answered while there are threads.
                let Ok(answer) = self.finished.recv() else {
                    break;
                };
                done.push(answer);
            }
            done.sort_by_key(|(id, _)| *id);
        }
        self.pending = self.pending.saturating_sub(done.len());
        done
    }

    fn pending(&self) -> usize {
        self.pending
    }
}

impl Drop for WorkerTasks {
    fn drop(&mut self) {
        self.shared
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .closed = true;
        self.shared.changed.notify_all();
        for thread in self.threads.drain(..) {
            // It cannot have panicked: every job is run behind a guard.
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Everything `tasks` has to give, waited for.
    fn all_of(tasks: &mut WorkerTasks) -> Vec<(TaskId, TaskOutput)> {
        let mut done = Vec::new();
        while tasks.pending() > 0 {
            done.extend(tasks.poll());
            thread::sleep(Duration::from_millis(1));
        }
        done
    }

    #[test]
    fn the_most_urgent_job_that_waits_is_run_first() {
        let mut tasks = WorkerTasks::with_threads(1);
        // Holds the only thread while the others are put in line.
        let (go, wait) = channel::<()>();
        let (begins, begun) = channel::<()>();
        let first = tasks.spawn(
            0.0,
            Box::new(move || {
                let _ = begins.send(());
                let _ = wait.recv();
                Box::new(())
            }),
        );
        begun.recv().unwrap();
        let low = tasks.spawn(1.0, Box::new(|| Box::new(())));
        let high = tasks.spawn(9.0, Box::new(|| Box::new(())));
        let also_high = tasks.spawn(9.0, Box::new(|| Box::new(())));
        let _ = go.send(());
        let order: Vec<TaskId> = all_of(&mut tasks).iter().map(|(id, _)| *id).collect();
        assert_eq!(order, [first, high, also_high, low]);
    }

    #[test]
    fn in_step_a_poll_has_all_the_jobs_before_it_in_order() {
        let mut tasks = WorkerTasks::with_threads(3).in_step();
        let slow = tasks.spawn(
            0.0,
            Box::new(|| {
                thread::sleep(Duration::from_millis(40));
                Box::new(())
            }),
        );
        let quick = tasks.spawn(9.0, Box::new(|| Box::new(())));
        let order: Vec<TaskId> = tasks.poll().iter().map(|(id, _)| *id).collect();
        assert_eq!(order, [slow, quick]);
        assert_eq!(tasks.pending(), 0);
        assert!(tasks.poll().is_empty());
    }

    #[test]
    fn a_job_that_panics_is_answered_and_the_next_still_runs() {
        let mut tasks = WorkerTasks::with_threads(1);
        let bad = tasks.spawn(1.0, Box::new(|| panic!("a job that fails on purpose")));
        let good = tasks.spawn(0.0, Box::new(|| Box::new(7_u32)));
        let done = all_of(&mut tasks);
        assert_eq!((done[0].0, done[1].0), (bad, good));
        assert!(done[0].1.downcast_ref::<u32>().is_none());
        assert_eq!(done[1].1.downcast_ref::<u32>(), Some(&7));
    }
}
