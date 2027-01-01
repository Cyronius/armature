/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibCore/Rust/src/test_support.rs and LibMedia/Rust/src/test_support/mod.rs
// (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;

use crate::event_loop_handle::{EventLoop, EventLoopHandle, EventLoopTask, current_thread};
use crate::time::{Duration, MonotonicTime};

struct DelayedTask {
    deadline: MonotonicTime,
    task: EventLoopTask,
}

#[derive(Default)]
struct ManuallyPumpedEventLoopState {
    tasks: VecDeque<EventLoopTask>,
    // In the order they were posted in.
    delayed_tasks: Vec<DelayedTask>,
}

// An event loop for tests, whose thread is the one that creates it and pumps it.
pub struct ManuallyPumpedEventLoop {
    state: Mutex<ManuallyPumpedEventLoopState>,
    task_posted: Condvar,
    thread: ThreadId,
}

impl ManuallyPumpedEventLoop {
    pub fn create() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::default(),
            task_posted: Condvar::new(),
            thread: current_thread().unwrap(),
        })
    }

    pub fn handle(self: &Arc<Self>) -> EventLoopHandle {
        EventLoopHandle::new(self.clone())
    }

    // Runs the tasks that are due, but none of those that they post. Returns how many it ran.
    pub fn pump(&self) -> usize {
        assert!(self.thread == std::thread::current().id());
        let due_tasks = self.take_due_tasks();
        let task_count = due_tasks.len();
        for task in due_tasks {
            task();
        }
        task_count
    }

    // As pump(), after waiting for a task to be due for up to the timeout if none is.
    pub fn pump_waiting_for_tasks(&self, timeout: Duration) -> usize {
        let deadline = MonotonicTime::now() + timeout;
        {
            let mut state = self.state.lock().unwrap();
            loop {
                let now = MonotonicTime::now();
                if !state.tasks.is_empty() || now >= deadline {
                    break;
                }
                let mut wake_time = deadline;
                for delayed_task in &state.delayed_tasks {
                    wake_time = wake_time.min(delayed_task.deadline);
                }
                if wake_time <= now {
                    break;
                }
                let wait = (wake_time - now).to_std_duration();
                state = self.task_posted.wait_timeout(state, wait).unwrap().0;
            }
        }
        self.pump()
    }

    // Pumps until the condition holds or the timeout passes, then checks once more. Returns whether it came to hold.
    pub fn pump_until(&self, mut condition: impl FnMut() -> bool, timeout: Duration) -> bool {
        let time_limit = TimeLimit::start_with_limit(timeout);
        while !time_limit.has_passed() {
            if condition() {
                return true;
            }
            self.pump();
        }
        condition()
    }

    fn take_due_tasks(&self) -> Vec<EventLoopTask> {
        let mut state = self.state.lock().unwrap();
        let mut due_tasks: Vec<EventLoopTask> = state.tasks.drain(..).collect();

        let now = MonotonicTime::now();
        let mut due_delayed_tasks = Vec::new();
        let mut index = 0;
        while index < state.delayed_tasks.len() {
            if state.delayed_tasks[index].deadline <= now {
                due_delayed_tasks.push(state.delayed_tasks.remove(index));
            } else {
                index = index.wrapping_add(1);
            }
        }
        due_delayed_tasks.sort_by_key(|delayed_task| delayed_task.deadline);
        due_tasks.extend(
            due_delayed_tasks
                .into_iter()
                .map(|delayed_task| delayed_task.task),
        );
        due_tasks
    }
}

impl EventLoop for ManuallyPumpedEventLoop {
    fn post(&self, task: EventLoopTask) -> bool {
        self.state.lock().unwrap().tasks.push_back(task);
        self.task_posted.notify_all();
        true
    }

    fn post_after(&self, delay: Duration, task: EventLoopTask) {
        self.state.lock().unwrap().delayed_tasks.push(DelayedTask {
            deadline: MonotonicTime::now() + delay,
            task,
        });
        self.task_posted.notify_all();
    }

    fn thread(&self) -> ThreadId {
        self.thread
    }
}

// How long the tests wait for a condition before they fail.
pub const TEST_TIME_LIMIT: Duration = Duration::from_seconds(10);

// Fails a test that has run past the time limit since it started.
pub struct TimeLimit {
    start_time: MonotonicTime,
    time_limit: Duration,
}

impl TimeLimit {
    pub fn start() -> Self {
        Self::start_with_limit(TEST_TIME_LIMIT)
    }

    pub fn start_with_limit(time_limit: Duration) -> Self {
        Self {
            start_time: MonotonicTime::now(),
            time_limit,
        }
    }

    pub fn has_passed(&self) -> bool {
        MonotonicTime::now() - self.start_time >= self.time_limit
    }
}

pub mod demuxed_frames;
pub mod streams;

pub fn test_media_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/media")
}

// The path of a test media file named relative to the test media directory.
pub fn test_media_path(path: &str) -> PathBuf {
    test_media_directory().join(path.strip_prefix("./").unwrap_or(path))
}

pub fn read_test_file(path: &str) -> Vec<u8> {
    let path = test_media_path(path);
    std::fs::read(&path).unwrap_or_else(|error| panic!("Reading {}: {error}", path.display()))
}

pub fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn assert_approximate(value: impl Into<f64>, expected: f64) {
    assert_approximate_with_error(value, expected, 0.0000005);
}

pub fn assert_approximate_with_error(value: impl Into<f64>, expected: f64, error: f64) {
    let value = value.into();
    assert!(
        (value - expected).abs() <= error,
        "{value} is not within {error} of {expected}"
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedScenePeak {
    pub milliseconds: i64,
    pub luminance: Option<f64>,
}
// Each frame's RPU takes another path through the syntax: a polynomial mapping, floating point coefficients, a reused
// mapping with compressed display management, nonlinear quantization, no display management at all, and MMR.
pub const HEVC_DOLBY_VISION_RPUS_SCENE_PEAKS: [ExpectedScenePeak; 6] = [
    ExpectedScenePeak {
        milliseconds: 0,
        luminance: Some(100.1),
    },
    ExpectedScenePeak {
        milliseconds: 33,
        luminance: Some(300.33),
    },
    ExpectedScenePeak {
        milliseconds: 67,
        luminance: Some(599.56),
    },
    ExpectedScenePeak {
        milliseconds: 100,
        luminance: Some(500.44),
    },
    ExpectedScenePeak {
        milliseconds: 133,
        luminance: None,
    },
    ExpectedScenePeak {
        milliseconds: 167,
        luminance: Some(399.72),
    },
];

// Each expected frame has to be checked exactly once, whatever order the frames come in.
pub struct ScenePeakChecker<'a> {
    expected_scene_peaks: &'a [ExpectedScenePeak],
    checked: Vec<bool>,
}

impl<'a> ScenePeakChecker<'a> {
    pub fn new(expected_scene_peaks: &'a [ExpectedScenePeak]) -> Self {
        Self {
            expected_scene_peaks,
            checked: vec![false; expected_scene_peaks.len()],
        }
    }

    pub fn check(&mut self, timestamp: Duration, maximum_scene_luminance: Option<f32>) {
        let mut expected_index = None;
        for (index, expected) in self.expected_scene_peaks.iter().enumerate() {
            if expected.milliseconds == timestamp.to_milliseconds() {
                expected_index = Some(index);
            }
        }
        assert!(expected_index.is_some());
        let expected_index = expected_index.unwrap();
        assert!(!self.checked[expected_index]);
        self.checked[expected_index] = true;

        let expected = &self.expected_scene_peaks[expected_index];
        assert_eq!(
            maximum_scene_luminance.is_some(),
            expected.luminance.is_some()
        );
        let (Some(maximum_scene_luminance), Some(expected_luminance)) =
            (maximum_scene_luminance, expected.luminance)
        else {
            return;
        };
        assert!(maximum_scene_luminance.is_finite());
        assert!((f64::from(maximum_scene_luminance) - expected_luminance).abs() <= 0.5);
    }

    pub fn expect_every_frame_checked(&self) {
        for checked in &self.checked {
            assert!(checked);
        }
    }
}

#[test]
fn test_media_is_found_by_relative_paths() {
    assert!(test_media_path("./vp9_in_webm.webm").is_file());
    assert_eq!(
        &read_test_file("vp9_in_webm.webm")[..4],
        [0x1a, 0x45, 0xdf, 0xa3]
    );
}

#[test]
fn scene_peaks_are_checked_once_each() {
    let mut checker = ScenePeakChecker::new(&HEVC_DOLBY_VISION_RPUS_SCENE_PEAKS);
    for expected in HEVC_DOLBY_VISION_RPUS_SCENE_PEAKS.iter().rev() {
        checker.check(
            Duration::from_milliseconds(expected.milliseconds),
            expected.luminance.map(|luminance| luminance as f32),
        );
    }
    checker.expect_every_frame_checked();
}
