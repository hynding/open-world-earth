//! Jobs run a little at a time between the frames of a page.

use ow_port_task::{Job, SteppedJob, TaskCapabilities, TaskId, TaskOutput, TaskPort};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::sync::{Arc, Mutex, PoisonError};

/// The share of the time that goes by which jobs may take.
const SHARE: f64 = 0.25;
/// The least time jobs are given when it is their turn, in milliseconds. A
/// turn begins no job once its time is up, but it always runs one.
const LEAST_TURN_MS: f64 = 3.0;
/// The most time jobs are given in one turn, in milliseconds, however long
/// the frame before it was. It is only reached where a frame takes many seconds,
/// as when a processor draws the picture, and there a shorter turn would keep the world from
/// ever being loaded: at 1 s a frame of 13 s the ground was not there after a quarter of an hour.
const MOST_TURN_MS: f64 = 4_000.0;
/// The least time from the end of one turn to the next, in milliseconds. The
/// queue is asked several times in one frame, and only one of those is to be
/// a turn.
const LEAST_REST_MS: f64 = 8.0;

/// A job that waits for its turn.
struct Waiting {
    priority: f32,
    id: TaskId,
    /// Which of the ports that share the queue asked for it.
    asker: usize,
    job: SteppedJob,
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

/// The jobs of every port that shares the page's one thread.
#[derive(Default)]
struct Queue {
    waiting: BinaryHeap<Waiting>,
    /// What each port has yet to collect, by its place among them.
    finished: Vec<Vec<(TaskId, TaskOutput)>>,
    /// How many of its jobs each port has not collected.
    pending: Vec<usize>,
    next_id: u64,
    /// When the last turn began and ended, in milliseconds.
    last_turn: Option<(f64, f64)>,
}

impl Queue {
    /// How long jobs may take now, in milliseconds, or `None` while it is not
    /// their turn. After a turn that ran long they rest for as long again, so
    /// that two long jobs never hold up two frames in a row.
    fn turn_ms(&self, now_ms: f64) -> Option<f64> {
        let Some((began_ms, ended_ms)) = self.last_turn else {
            return Some(LEAST_TURN_MS);
        };
        let rested_ms = now_ms - ended_ms;
        let took_ms = (ended_ms - began_ms).min(MOST_TURN_MS);
        (rested_ms >= took_ms.max(LEAST_REST_MS))
            .then(|| (rested_ms * SHARE).clamp(LEAST_TURN_MS, MOST_TURN_MS))
    }
}

/// The task port of a page, which has one thread for everything.
///
/// Jobs wait in a queue and are run when their results are asked for, the
/// most urgent first, for about a quarter of the time that goes by. Work in
/// steps goes on in the next turn where it was left. A step that takes longer
/// than its turn is not cut short, but the next waits for as long again. Ports made with [`TabTasks::beside`] share one queue, so that
/// together they take no more of a frame than one would.
pub struct TabTasks {
    queue: Arc<Mutex<Queue>>,
    place: usize,
    clock_ms: fn() -> f64,
}

impl TabTasks {
    /// A port with a queue of its own.
    pub fn new() -> Self {
        Self::with_clock(crate::clock_ms)
    }

    /// A port with a queue of its own that measures time by `clock_ms`, which
    /// gives milliseconds from any fixed moment.
    pub fn with_clock(clock_ms: fn() -> f64) -> Self {
        Self::joining(Arc::default(), clock_ms)
    }

    /// Another port that shares this one's queue and turns. Each collects the
    /// results of its own jobs.
    #[must_use]
    pub fn beside(&self) -> Self {
        Self::joining(Arc::clone(&self.queue), self.clock_ms)
    }

    fn joining(shared: Arc<Mutex<Queue>>, clock_ms: fn() -> f64) -> Self {
        let mut queue = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let place = queue.pending.len();
        queue.pending.push(0);
        queue.finished.push(Vec::new());
        drop(queue);
        Self {
            queue: shared,
            place,
            clock_ms,
        }
    }

    fn with_queue<R>(&self, act: impl FnOnce(&mut Queue) -> R) -> R {
        act(&mut self.queue.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Runs waiting jobs, if it is their turn.
    fn take_turn(&self) {
        let began_ms = (self.clock_ms)();
        let turn = self.with_queue(|queue| {
            (!queue.waiting.is_empty())
                .then(|| queue.turn_ms(began_ms))
                .flatten()
        });
        let Some(turn_ms) = turn else {
            return;
        };
        loop {
            // The queue is let go while a job runs.
            let Some(mut next) = self.with_queue(|queue| queue.waiting.pop()) else {
                break;
            };
            let output = (next.job)();
            self.with_queue(|queue| match output {
                // What has more steps goes on before what has not begun.
                None => queue.waiting.push(next),
                Some(output) => {
                    if let Some(finished) = queue.finished.get_mut(next.asker) {
                        finished.push((next.id, output));
                    }
                }
            });
            if (self.clock_ms)() - began_ms >= turn_ms {
                break;
            }
        }
        let ended_ms = (self.clock_ms)();
        self.with_queue(|queue| queue.last_turn = Some((began_ms, ended_ms)));
    }
}

impl Default for TabTasks {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskPort for TabTasks {
    fn capabilities(&self) -> TaskCapabilities {
        TaskCapabilities {
            adapter_name: "between the frames of a page".to_owned(),
            parallelism: 1,
            runs_inline: false,
        }
    }

    fn spawn(&mut self, priority: f32, job: Job) -> TaskId {
        let mut job = Some(job);
        self.spawn_stepped(priority, Box::new(move || job.take().map(|job| job())))
    }

    fn spawn_stepped(&mut self, priority: f32, job: SteppedJob) -> TaskId {
        let asker = self.place;
        self.with_queue(|queue| {
            queue.next_id += 1;
            let id = TaskId(queue.next_id);
            queue.waiting.push(Waiting {
                priority,
                id,
                asker,
                job,
            });
            if let Some(pending) = queue.pending.get_mut(asker) {
                *pending += 1;
            }
            id
        })
    }

    fn poll(&mut self) -> Vec<(TaskId, TaskOutput)> {
        self.take_turn();
        self.with_queue(|queue| {
            let done = queue
                .finished
                .get_mut(self.place)
                .map(std::mem::take)
                .unwrap_or_default();
            if let Some(pending) = queue.pending.get_mut(self.place) {
                *pending = pending.saturating_sub(done.len());
            }
            done
        })
    }

    fn pending(&self) -> usize {
        self.with_queue(|queue| queue.pending.get(self.place).copied().unwrap_or(0))
    }
}

impl Drop for TabTasks {
    /// Its jobs that still wait are not run for nobody.
    fn drop(&mut self) {
        let place = self.place;
        self.with_queue(|queue| {
            queue.waiting.retain(|waiting| waiting.asker != place);
            if let Some(finished) = queue.finished.get_mut(place) {
                finished.clear();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static NOW_MS: Cell<f64> = const { Cell::new(0.0) };
    }

    fn now_ms() -> f64 {
        NOW_MS.get()
    }

    fn pass(ms: f64) {
        NOW_MS.set(NOW_MS.get() + ms);
    }

    fn job(name: u32, takes_ms: f64) -> Job {
        Box::new(move || {
            pass(takes_ms);
            Box::new(name)
        })
    }

    fn names(done: Vec<(TaskId, TaskOutput)>) -> Vec<u32> {
        done.into_iter()
            .map(|(_, output)| *output.downcast::<u32>().unwrap())
            .collect()
    }

    #[test]
    fn conforms_to_the_task_port() {
        ow_conformance::check_task(&mut TabTasks::new())
            .into_result()
            .unwrap();
    }

    #[test]
    fn nothing_runs_until_it_is_asked_for() {
        let mut tasks = TabTasks::with_clock(now_ms);
        tasks.spawn(0.0, job(1, 50.0));
        assert_eq!(now_ms(), 0.0);
        assert_eq!(tasks.pending(), 1);
        assert_eq!(names(tasks.poll()), [1]);
        assert_eq!(tasks.pending(), 0);
    }

    #[test]
    fn short_jobs_share_a_turn_and_the_most_urgent_goes_first() {
        let mut tasks = TabTasks::with_clock(now_ms);
        for (name, priority) in [(1, 0.0), (2, 5.0), (3, 0.0), (4, 1.0)] {
            tasks.spawn(priority, job(name, 1.0));
        }
        assert_eq!(names(tasks.poll()), [2, 4, 1]);
        assert!(tasks.poll().is_empty(), "a second turn in the same frame");
        pass(16.0);
        assert_eq!(names(tasks.poll()), [3]);
    }

    #[test]
    fn after_a_long_job_the_next_waits_as_long() {
        let mut tasks = TabTasks::with_clock(now_ms);
        tasks.spawn(0.0, job(1, 40.0));
        tasks.spawn(0.0, job(2, 40.0));
        assert_eq!(names(tasks.poll()), [1]);
        for _ in 0..2 {
            pass(16.0);
            assert!(tasks.poll().is_empty());
        }
        pass(16.0);
        assert_eq!(names(tasks.poll()), [2]);
    }

    #[test]
    fn a_slow_page_does_more_in_each_of_its_frames() {
        let mut tasks = TabTasks::with_clock(now_ms);
        for name in 0..60 {
            tasks.spawn(0.0, job(name, 1.0));
        }
        assert_eq!(tasks.poll().len(), 3);
        pass(200.0);
        assert_eq!(tasks.poll().len(), 50);
    }

    #[test]
    fn a_job_in_steps_is_left_and_gone_on_with() {
        let mut tasks = TabTasks::with_clock(now_ms);
        let mut steps = 0_u32;
        tasks.spawn_stepped(
            0.0,
            Box::new(move || {
                pass(1.0);
                steps += 1;
                (steps == 10).then(|| Box::new(steps) as TaskOutput)
            }),
        );
        tasks.spawn(0.0, job(99, 1.0));
        assert!(tasks.poll().is_empty());
        assert_eq!(tasks.pending(), 2);
        // Where a frame takes long, one turn does all the rest.
        pass(100.0);
        assert_eq!(names(tasks.poll()), [10, 99]);
    }

    #[test]
    fn two_ports_share_a_turn_and_collect_their_own() {
        let mut first = TabTasks::with_clock(now_ms);
        let mut second = first.beside();
        first.spawn(0.0, job(1, 10.0));
        second.spawn(1.0, job(2, 10.0));
        assert!(first.poll().is_empty());
        assert_eq!((first.pending(), second.pending()), (1, 1));
        assert_eq!(names(second.poll()), [2]);
        pass(16.0);
        assert!(second.poll().is_empty());
        assert_eq!(names(first.poll()), [1]);
    }

    #[test]
    fn the_jobs_of_a_port_that_is_gone_are_not_run() {
        let mut first = TabTasks::with_clock(now_ms);
        let mut second = first.beside();
        second.spawn(1.0, job(2, 10.0));
        drop(second);
        assert!(first.poll().is_empty());
        assert_eq!(now_ms(), 0.0);
    }
}
