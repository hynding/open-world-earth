//! Jobs run a little at a time between the frames of a page.

use crate::helpers::Helpers;
use ow_port_task::{Errand, Job, SteppedJob, TaskCapabilities, TaskId, TaskOutput, TaskPort};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};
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
/// The least time jobs are given in a turn while a game is starting, in milliseconds. Nobody plays
/// yet, and what they wait for is the world.
const STARTING_TURN_MS: f64 = 12.0;
/// How long jobs go on at a time between two frames while a game is starting, in milliseconds.
/// The browser draws the next frame in time between two of these.
const STARTING_BETWEEN_MS: f64 = 6.0;
/// A game has started once there was nothing to do for so long, or after so long at the latest,
/// both in milliseconds. Files that are on their way make for shorter pauses.
const STARTED_AFTER_QUIET_MS: f64 = 2_000.0;
const STARTED_AFTER_MS: f64 = 30_000.0;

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

/// How far a game is with starting.
#[derive(Clone, Copy, Default, PartialEq)]
enum Start {
    /// It has started, or nobody said that it would.
    #[default]
    Over,
    /// Nothing was asked for yet.
    Awaited,
    /// When there was something to do first and last, in milliseconds.
    Goes { first_ms: f64, last_ms: f64 },
}

impl Start {
    /// How far it is now that there is something to do or not.
    fn after(self, now_ms: f64, is_busy: bool) -> Self {
        let (first_ms, last_ms) = match self {
            Self::Goes { first_ms, last_ms } => (first_ms, if is_busy { now_ms } else { last_ms }),
            Self::Awaited if is_busy => (now_ms, now_ms),
            Self::Awaited | Self::Over => return self,
        };
        let is_over =
            now_ms - last_ms > STARTED_AFTER_QUIET_MS || now_ms - first_ms > STARTED_AFTER_MS;
        if is_over {
            Self::Over
        } else {
            Self::Goes { first_ms, last_ms }
        }
    }
}

/// An errand that a helper has.
struct Away {
    priority: f32,
    asker: usize,
    errand: Errand,
}

/// The jobs of every port that shares the page's one thread.
#[derive(Default)]
struct Queue {
    waiting: BinaryHeap<Waiting>,
    /// What each port has yet to collect, by its place among them.
    finished: Vec<Vec<(TaskId, TaskOutput)>>,
    /// How many of its jobs each port has not collected.
    pending: Vec<usize>,
    next_id: u64,
    /// Who runs errands apart from the page, and the errands they have.
    helpers: Option<Box<dyn Helpers>>,
    away: BTreeMap<u64, Away>,
    /// When the last turn began and ended, in milliseconds.
    last_turn: Option<(f64, f64)>,
    /// The frame that turn was in, where that is known.
    last_frame: Option<f64>,
    /// Whether jobs are to go on once the frame is over.
    goes_on_between: bool,
    /// How long jobs rested before that turn, in milliseconds.
    rested_ms: f64,
    start: Start,
}

impl Queue {
    /// Notes how far the game is with starting, now that there is something to do or not.
    fn note_start(&mut self, now_ms: f64) {
        let is_busy = !self.waiting.is_empty() || !self.away.is_empty();
        self.start = self.start.after(now_ms, is_busy);
    }

    /// Takes in a job to be done here.
    fn put(&mut self, priority: f32, asker: usize, id: TaskId, job: SteppedJob) {
        self.waiting.push(Waiting {
            priority,
            id,
            asker,
            job,
        });
    }

    /// A number for a job that a port asks for.
    fn take_in(&mut self, asker: usize) -> TaskId {
        self.next_id += 1;
        if let Some(pending) = self.pending.get_mut(asker) {
            *pending += 1;
        }
        TaskId(self.next_id)
    }

    /// Collects the errands that have come back. What no helper could do is
    /// done here.
    fn take_back(&mut self) {
        while let Some((id, output)) = self.helpers.as_mut().and_then(|helpers| helpers.take()) {
            let Some(away) = self.away.remove(&id) else {
                continue;
            };
            match output {
                Some(output) => {
                    if let Some(finished) = self.finished.get_mut(away.asker) {
                        finished.push((TaskId(id), Box::new(output)));
                    }
                }
                None => {
                    let job = whole(Box::new(move || {
                        Box::new((away.errand.run)(&away.errand.input))
                    }));
                    self.put(away.priority, away.asker, TaskId(id), job);
                }
            }
        }
    }

    /// How long jobs may take now, in milliseconds, or `None` while it is not
    /// their turn. After a turn that ran long they rest for as long again, so
    /// that two long jobs never hold up two frames in a row. The time goes by
    /// the shorter of the last two rests: where every frame is slow more is
    /// done in each, but one slow frame does not make the next one slow. There is never more than
    /// one turn in a frame, however long the frame takes.
    fn turn_ms(&self, now_ms: f64, frame: Option<f64>) -> Option<f64> {
        let Some((began_ms, ended_ms)) = self.last_turn else {
            return Some(LEAST_TURN_MS);
        };
        if frame.is_some() && frame == self.last_frame {
            return None;
        }
        let rested_ms = now_ms - ended_ms;
        if self.start != Start::Over {
            return (rested_ms >= LEAST_REST_MS).then_some(STARTING_TURN_MS);
        }
        let took_ms = (ended_ms - began_ms).min(MOST_TURN_MS);
        (rested_ms >= took_ms.max(LEAST_REST_MS))
            .then(|| (rested_ms.min(self.rested_ms) * SHARE).clamp(LEAST_TURN_MS, MOST_TURN_MS))
    }
}

/// A job in one step.
fn whole(job: Job) -> SteppedJob {
    let mut job = Some(job);
    Box::new(move || job.take().map(|job| job()))
}

/// What the page is asked for.
#[derive(Clone, Copy)]
struct Page {
    /// Milliseconds from any fixed moment.
    clock_ms: fn() -> f64,
    /// A number that is the same throughout a frame and another in the next, where the page has
    /// one.
    frame: fn() -> Option<f64>,
    /// Has something done once the frame that is being made is over, and says whether it will be.
    soon: fn(Box<dyn FnOnce()>) -> bool,
}

/// The task port of a page, which has one thread for everything.
///
/// Jobs wait in a queue and are run when their results are asked for, the
/// most urgent first, for about a quarter of the time that goes by. Work in
/// steps goes on in the next turn where it was left. A step that takes longer
/// than its turn is not cut short, but the next waits for as long again. Ports made with [`TabTasks::beside`] share one queue, so that
/// together they take no more of a frame than one would.
pub struct TabTasks {
    shared: Shared,
    place: usize,
}

/// What the ports that share a queue have in common.
#[derive(Clone)]
struct Shared {
    queue: Arc<Mutex<Queue>>,
    page: Page,
}

impl TabTasks {
    /// A port with a queue of its own.
    pub fn new() -> Self {
        Self::on(Page {
            clock_ms: crate::clock_ms,
            frame: crate::frame_number,
            soon: crate::soon,
        })
    }

    /// A port with a queue of its own that measures time by `clock_ms`, which
    /// gives milliseconds from any fixed moment.
    pub fn with_clock(clock_ms: fn() -> f64) -> Self {
        Self::on(Page {
            clock_ms,
            frame: || None,
            soon: |_| false,
        })
    }

    fn on(page: Page) -> Self {
        let queue = Arc::default();
        Self::joining(Shared { queue, page })
    }

    /// Gives jobs more of each frame from now until the world around the player is there: the
    /// first time there is nothing more to do for a while. Whoever starts a game calls it.
    pub fn starts(&self) {
        self.with_queue(|queue| queue.start = Start::Awaited);
    }

    /// Has errands run by so many copies of the program in web workers, for
    /// this port and all that share its queue. `main` is where the script of
    /// the program is, as seen from the page. A browser that starts none leaves
    /// the errands to the page.
    pub fn start_helpers(&self, main: &str, count: u32) {
        #[cfg(target_arch = "wasm32")]
        self.help(Box::new(crate::helpers::WorkerHelpers::start(main, count)));
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (main, count);
    }

    #[cfg(any(target_arch = "wasm32", test))]
    fn help(&self, helpers: Box<dyn Helpers>) {
        self.with_queue(|queue| queue.helpers = Some(helpers));
    }

    /// Another port that shares this one's queue and turns. Each collects the
    /// results of its own jobs.
    #[must_use]
    pub fn beside(&self) -> Self {
        Self::joining(self.shared.clone())
    }

    fn joining(shared: Shared) -> Self {
        let place = shared.with_queue(|queue| {
            queue.pending.push(0);
            queue.finished.push(Vec::new());
            queue.pending.len() - 1
        });
        Self { shared, place }
    }

    fn with_queue<R>(&self, act: impl FnOnce(&mut Queue) -> R) -> R {
        self.shared.with_queue(act)
    }
}

impl Shared {
    fn with_queue<R>(&self, act: impl FnOnce(&mut Queue) -> R) -> R {
        act(&mut self.queue.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Runs what waiting jobs there are, if it is their turn.
    fn take_turn(&self) {
        let began_ms = (self.page.clock_ms)();
        let frame = (self.page.frame)();
        // A turn with nothing to do is one too. Otherwise a quiet while would pass for one slow
        // frame, and the first job after it be done in one go.
        let turn = self.with_queue(|queue| {
            queue.note_start(began_ms);
            queue.turn_ms(began_ms, frame)
        });
        let Some(turn_ms) = turn else {
            return;
        };
        self.run_for(began_ms, turn_ms);
        let ended_ms = (self.page.clock_ms)();
        self.with_queue(|queue| {
            let before = queue.last_turn.replace((began_ms, ended_ms));
            queue.rested_ms = before.map_or(0.0, |(_, ended_ms)| began_ms - ended_ms);
            queue.last_frame = frame;
        });
        self.go_on_between();
    }

    /// Runs the most urgent jobs until `turn_ms` have gone by since `began_ms`. Once the game
    /// has started, it stops too when they would have gone by if the next step took as long as
    /// the one before it: two long ones are not to come in one frame.
    fn run_for(&self, began_ms: f64, turn_ms: f64) {
        let is_played = self.with_queue(|queue| queue.start == Start::Over);
        let mut before_ms = began_ms;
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
            let now_ms = (self.page.clock_ms)();
            let next_ms = if is_played { now_ms - before_ms } else { 0.0 };
            let gone_ms = now_ms - began_ms;
            if gone_ms >= turn_ms || gone_ms + next_ms > turn_ms {
                break;
            }
            before_ms = now_ms;
        }
    }

    /// Has jobs go on in the time the page has left until its next frame, while a game is
    /// starting. That is time nobody else wants: the page would only wait.
    fn go_on_between(&self) {
        let is_wanted = self.with_queue(|queue| {
            let is_wanted =
                queue.start != Start::Over && !queue.goes_on_between && !queue.waiting.is_empty();
            queue.goes_on_between |= is_wanted;
            is_wanted
        });
        if !is_wanted {
            return;
        }
        let shared = self.clone();
        let will_be = (self.page.soon)(Box::new(move || {
            shared.with_queue(|queue| queue.goes_on_between = false);
            shared.run_for((shared.page.clock_ms)(), STARTING_BETWEEN_MS);
            shared.go_on_between();
        }));
        if !will_be {
            self.with_queue(|queue| queue.goes_on_between = false);
        }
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
        self.spawn_stepped(priority, whole(job))
    }

    fn runs_errands_apart(&self) -> bool {
        self.with_queue(|queue| queue.helpers.as_ref().is_some_and(|it| it.are_there()))
    }

    fn spawn_errand(&mut self, priority: f32, errand: Errand) -> TaskId {
        if !self.runs_errands_apart() {
            let job = move || -> TaskOutput { Box::new((errand.run)(&errand.input)) };
            return self.spawn(priority, Box::new(job));
        }
        let asker = self.place;
        self.with_queue(|queue| {
            let id = queue.take_in(asker);
            if let Some(helpers) = queue.helpers.as_mut() {
                // It is kept, should no helper be able to do it.
                helpers.send(id.0, priority, errand.name, errand.input.clone());
            }
            let away = Away {
                priority,
                asker,
                errand,
            };
            queue.away.insert(id.0, away);
            id
        })
    }

    fn spawn_stepped(&mut self, priority: f32, job: SteppedJob) -> TaskId {
        let asker = self.place;
        self.with_queue(|queue| {
            let id = queue.take_in(asker);
            queue.put(priority, asker, id, job);
            id
        })
    }

    fn poll(&mut self) -> Vec<(TaskId, TaskOutput)> {
        self.with_queue(Queue::take_back);
        self.shared.take_turn();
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
            queue.away.retain(|_, away| away.asker != place);
            if let Some(finished) = queue.finished.get_mut(place) {
                finished.clear();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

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
    fn two_long_steps_do_not_come_in_one_turn() {
        let mut tasks = TabTasks::with_clock(now_ms);
        for (name, takes_ms) in [(1, 0.5), (2, 2.0), (3, 2.0)] {
            tasks.spawn(0.0, job(name, takes_ms));
        }
        assert_eq!(names(tasks.poll()), [1, 2]);
        pass(16.0);
        assert_eq!(names(tasks.poll()), [3]);
    }

    #[test]
    fn a_slow_page_does_more_in_each_of_its_frames() {
        let mut tasks = TabTasks::with_clock(now_ms);
        for name in 0..80 {
            tasks.spawn(0.0, job(name, 1.0));
        }
        assert_eq!(tasks.poll().len(), 3);
        // One slow frame is not followed by another.
        pass(200.0);
        assert_eq!(tasks.poll().len(), 3);
        pass(200.0);
        assert_eq!(tasks.poll().len(), 50);
    }

    #[test]
    fn a_quiet_while_does_not_make_for_a_long_turn() {
        let mut tasks = TabTasks::with_clock(now_ms);
        for name in 0..2 {
            for _ in 0..120 {
                pass(16.0);
                assert!(tasks.poll().is_empty());
            }
            tasks.spawn(0.0, job(name, 1.0));
            assert!(tasks.poll().is_empty(), "a second turn in the same frame");
            pass(16.0);
            assert_eq!(names(tasks.poll()), [name]);
        }
        for _ in 0..120 {
            pass(16.0);
            assert!(tasks.poll().is_empty());
        }
        for name in 0..80 {
            tasks.spawn(0.0, job(name, 1.0));
        }
        pass(16.0);
        assert_eq!(tasks.poll().len(), 4);
        pass(16.0);
        assert_eq!(tasks.poll().len(), 4);
    }

    #[test]
    fn a_game_that_starts_is_given_more_until_its_world_is_there() {
        let mut tasks = TabTasks::with_clock(now_ms);
        tasks.starts();
        for _ in 0..100 {
            pass(16.0);
            assert!(tasks.poll().is_empty());
        }
        pass(16.0);
        for name in 0..80 {
            tasks.spawn(0.0, job(name, 1.0));
        }
        assert_eq!(tasks.poll().len(), 12);
        for _ in 0..160 {
            pass(16.0);
            let _ = tasks.poll();
        }
        assert_eq!(tasks.pending(), 0);
        for name in 0..80 {
            tasks.spawn(0.0, job(name, 1.0));
        }
        pass(16.0);
        assert_eq!(tasks.poll().len(), 4);
    }

    thread_local! {
        static FRAME: Cell<f64> = const { Cell::new(0.0) };
        static SOON: RefCell<Vec<Box<dyn FnOnce()>>> = const { RefCell::new(Vec::new()) };
    }

    /// A page that knows its frames and has time between them.
    fn page() -> Page {
        Page {
            clock_ms: now_ms,
            frame: || Some(FRAME.get()),
            soon: |act| {
                SOON.with_borrow_mut(|soon| soon.push(act));
                true
            },
        }
    }

    #[test]
    fn there_is_one_turn_in_a_frame_however_long_it_takes() {
        let mut tasks = TabTasks::on(page());
        for name in 0..80 {
            tasks.spawn(0.0, job(name, 1.0));
        }
        assert_eq!(tasks.poll().len(), 3);
        for _ in 0..5 {
            pass(100.0);
            assert!(tasks.poll().is_empty(), "a second turn in the same frame");
        }
        FRAME.set(1.0);
        assert!(!tasks.poll().is_empty());
        assert!(SOON.take().is_empty(), "jobs hold up a game that is played");
    }

    #[test]
    fn a_game_that_starts_uses_the_time_between_its_frames() {
        let mut tasks = TabTasks::on(page());
        tasks.starts();
        for name in 0..40 {
            tasks.spawn(0.0, job(name, 1.0));
        }
        assert_eq!(tasks.poll().len(), 3);
        let mut rounds = 0;
        while let Some(act) = SOON.with_borrow_mut(Vec::pop) {
            let began_ms = now_ms();
            act();
            assert!(now_ms() - began_ms <= STARTING_BETWEEN_MS);
            assert!(SOON.with_borrow(Vec::len) <= 1);
            rounds += 1;
        }
        // It ends when there is nothing left to do, and what was done is there to collect.
        assert_eq!(rounds, 7);
        FRAME.set(1.0);
        assert_eq!(tasks.poll().len(), 37);
        assert_eq!(tasks.pending(), 0);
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
        // Where frames take long, one turn does all the rest.
        pass(100.0);
        assert!(tasks.poll().is_empty());
        pass(100.0);
        assert_eq!(names(tasks.poll()), [10, 99]);
    }

    /// Helpers that do an errand when they are asked for it, all but those
    /// called "hard".
    #[derive(Default)]
    struct Willing(Vec<(u64, Option<Vec<u8>>)>);

    impl Helpers for Willing {
        fn are_there(&self) -> bool {
            true
        }

        fn send(&mut self, id: u64, _priority: f32, name: &str, input: Vec<u8>) {
            self.0.push((id, (name != "hard").then_some(input)));
        }

        fn take(&mut self) -> Option<(u64, Option<Vec<u8>>)> {
            self.0.pop()
        }
    }

    #[test]
    fn helpers_run_errands_and_the_page_what_they_cannot() {
        let errand = |name| Errand {
            name,
            input: vec![7],
            run: Box::new(|input| {
                pass(5.0);
                vec![input[0] + 1]
            }),
        };
        let mut first = TabTasks::with_clock(now_ms);
        assert!(!first.runs_errands_apart());
        first.help(Box::new(Willing::default()));
        let mut second = first.beside();
        assert!(second.runs_errands_apart());
        let away = first.spawn_errand(0.0, errand("easy"));
        let back = second.spawn_errand(0.0, errand("hard"));
        let bytes = |done: Vec<(TaskId, TaskOutput)>| {
            let mut done = done.into_iter();
            let (id, output) = done.next().unwrap();
            (id, *output.downcast::<Vec<u8>>().unwrap())
        };
        // The helper gives back what it was sent, and the page adds 1.
        assert_eq!(bytes(second.poll()), (back, vec![8]));
        assert_eq!(now_ms(), 5.0);
        assert_eq!(bytes(first.poll()), (away, vec![7]));
        assert_eq!((first.pending(), second.pending()), (0, 0));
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
