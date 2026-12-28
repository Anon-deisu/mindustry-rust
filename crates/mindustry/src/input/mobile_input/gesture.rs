// Source: Arc/arc-core/src/arc/input/GestureDetector.java
// Source: core/src/mindustry/input/InputHandler.java
// Source: core/src/mindustry/input/MobileInput.java

// InputHandler.add supplies these values instead of Arc's detector defaults.
const TAP_HALF_SIZE: f32 = 20.0;
const TAP_INTERVAL_NS: u64 = 500_000_000;
const LONG_PRESS_NS: u64 = 300_000_000;
const MAX_FLING_DELAY_NS: u64 = 150_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Drag,
    Up,
    Cancel,
}

/// Arc pointer slot and bottom-left screen pixels, on the same monotonic clock
/// as the frame's GestureDetector::advance. Mobile touches use mouseLeft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchEvent {
    pub phase: TouchPhase,
    pub pointer: usize,
    pub position: [f32; 2],
    pub time_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Tap {
        position: [f32; 2],
        count: i32,
    },
    LongPress {
        position: [f32; 2],
    },
    Pan {
        position: [f32; 2],
        delta: [f32; 2],
    },
    PanStop,
    Fling {
        velocity: [f32; 2],
    },
    Pinch {
        initial: [[f32; 2]; 2],
        current: [[f32; 2]; 2],
    },
    Zoom {
        initial_distance: f32,
        distance: f32,
    },
    PinchStop,
}

#[derive(Clone, Copy, Default)]
struct Pointer {
    position: [f32; 2],
    touched: bool,
}

#[derive(Default)]
enum Tracking {
    #[default]
    Idle,
    Tap {
        center: [f32; 2],
        press_start_ns: Option<u64>,
    },
    Pan,
    Pinch {
        initial: [[f32; 2]; 2],
    },
}

struct LastTap {
    event: TouchEvent,
    count: i32,
}

#[derive(Default)]
pub struct GestureDetector {
    // AndroidInput and IOSInput each have 20 slots. GestureDetector uses
    // only 0 and 1, but MobileInput.touchUp checks isTouched() across all.
    pointers: [Pointer; 20],
    tracking: Tracking,
    last_tap: Option<LastTap>,
    tracker: VelocityTracker,
}

impl GestureDetector {
    pub fn touched(&self, pointer: usize) -> bool {
        self.pointers[pointer].touched
    }

    pub fn any_touched(&self) -> bool {
        self.pointers.iter().any(|p| p.touched)
    }

    pub fn position(&self, pointer: usize) -> [f32; 2] {
        self.pointers[pointer].position
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Arc's scheduled task runs once even when there are no new input events.
    /// MobileInput.longPress returns false: a later tap or pan is still possible.
    pub fn advance(&mut self, now_ns: u64) -> Option<Gesture> {
        let Tracking::Tap { press_start_ns, .. } = &mut self.tracking else {
            return None;
        };
        press_start_ns.take_if(|start| now_ns - *start >= LONG_PRESS_NS)?;
        Some(Gesture::LongPress {
            position: self.position(0),
        })
    }

    /// Return the listener callbacks in dispatch order, before the raw
    /// MobileInput.touchDown/touchUp processor handles the same event.
    pub fn handle(&mut self, event: TouchEvent) -> Vec<Gesture> {
        let mut gestures = Vec::new();
        if event.phase != TouchPhase::Cancel {
            if let Some(press) = self.advance(event.time_ns) {
                gestures.push(press);
            }
            let Some(pointer) = self.pointers.get_mut(event.pointer) else {
                return gestures;
            };
            if !pointer.touched && event.phase != TouchPhase::Down {
                return gestures;
            }
            pointer.position = event.position;
            pointer.touched = event.phase != TouchPhase::Up;
            if event.pointer > 1 {
                return gestures;
            }
        }
        match event.phase {
            TouchPhase::Down => self.down(event),
            TouchPhase::Drag => self.drag(event, &mut gestures),
            TouchPhase::Up => self.up(event, &mut gestures),
            TouchPhase::Cancel => self.reset(),
        }
        gestures
    }

    fn down(&mut self, event: TouchEvent) {
        if event.pointer == 0 {
            self.tracker.start(event.position, event.time_ns);
        }
        self.tracking = if self.touched(1) {
            Tracking::Pinch {
                initial: [self.position(0), self.position(1)],
            }
        } else {
            Tracking::Tap {
                center: event.position,
                press_start_ns: Some(event.time_ns),
            }
        };
    }

    fn drag(&mut self, event: TouchEvent, gestures: &mut Vec<Gesture>) {
        if let Tracking::Pinch { initial } = self.tracking {
            let current = [self.position(0), self.position(1)];
            gestures.push(Gesture::Pinch { initial, current });
            gestures.push(Gesture::Zoom {
                initial_distance: distance(initial),
                distance: distance(current),
            });
            return;
        }

        // Even motion inside the tap rectangle contributes to the next delta.
        let delta = self.tracker.update(event.position, event.time_ns);
        if let Tracking::Tap { center, .. } = self.tracking {
            if within_tap(event.position, center) {
                return;
            }
        }
        self.tracking = Tracking::Pan;
        gestures.push(Gesture::Pan {
            position: event.position,
            delta,
        });
    }

    fn up(&mut self, event: TouchEvent, gestures: &mut Vec<Gesture>) {
        match std::mem::take(&mut self.tracking) {
            Tracking::Tap { center, .. } if within_tap(event.position, center) => {
                let count = match &self.last_tap {
                    Some(last)
                        if last.event.pointer == event.pointer
                            && event.time_ns - last.event.time_ns <= TAP_INTERVAL_NS
                            && within_tap(event.position, last.event.position) =>
                    {
                        last.count.wrapping_add(1)
                    }
                    _ => 1,
                };
                self.last_tap = Some(LastTap { event, count });
                gestures.push(Gesture::Tap {
                    position: event.position,
                    count,
                });
                return;
            }
            Tracking::Pinch { .. } => {
                gestures.push(Gesture::PinchStop);
                self.tracking = Tracking::Pan;
                self.tracker
                    .start(self.position(1 - event.pointer), event.time_ns);
                return;
            }
            Tracking::Pan => gestures.push(Gesture::PanStop),
            // An up outside the rectangle can fling even without a drag.
            Tracking::Tap { .. } => {}
            Tracking::Idle => return,
        }
        if event.time_ns - self.tracker.last_time_ns < MAX_FLING_DELAY_NS {
            self.tracker.update(event.position, event.time_ns);
            gestures.push(Gesture::Fling {
                velocity: self.tracker.velocity(),
            });
        }
    }
}

fn within_tap(point: [f32; 2], center: [f32; 2]) -> bool {
    (point[0] - center[0]).abs() < TAP_HALF_SIZE && (point[1] - center[1]).abs() < TAP_HALF_SIZE
}

fn distance([a, b]: [[f32; 2]; 2]) -> f32 {
    let x = b[0] - a[0];
    let y = b[1] - a[1];
    (x * x + y * y).sqrt()
}

#[derive(Default)]
struct VelocityTracker {
    last_position: [f32; 2],
    last_time_ns: u64,
    samples: [([f32; 2], u64); 10],
    count: usize,
}

impl VelocityTracker {
    fn start(&mut self, position: [f32; 2], time_ns: u64) {
        self.last_position = position;
        self.last_time_ns = time_ns;
        self.count = 0;
    }

    fn update(&mut self, position: [f32; 2], time_ns: u64) -> [f32; 2] {
        let delta = [
            position[0] - self.last_position[0],
            position[1] - self.last_position[1],
        ];
        let index = self.count % self.samples.len();
        self.samples[index] = (delta, time_ns - self.last_time_ns);
        self.count += 1;
        self.last_position = position;
        self.last_time_ns = time_ns;
        delta
    }

    fn velocity(&self) -> [f32; 2] {
        let count = self.count.min(self.samples.len());
        let mut sum = [0.0; 2];
        let mut elapsed_ns = 0;
        for &(delta, ns) in &self.samples[..count] {
            sum[0] += delta[0];
            sum[1] += delta[1];
            elapsed_ns += ns;
        }
        // Arc averages the nanosecond intervals as longs before converting
        // to float seconds, including when the release shares a timestamp.
        let seconds = (elapsed_ns / count as u64) as f32 / 1_000_000_000.0;
        if seconds == 0.0 {
            return [0.0; 2];
        }
        sum.map(|delta| delta / count as f32 / seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::{Gesture::*, TouchPhase::*, *};

    fn send(
        detector: &mut GestureDetector,
        phase: TouchPhase,
        pointer: usize,
        position: [f32; 2],
        ms: u64,
    ) -> Vec<Gesture> {
        detector.handle(TouchEvent {
            phase,
            pointer,
            position,
            time_ns: ms * 1_000_000,
        })
    }

    #[test]
    fn tap_series_uses_previous_release_and_strict_rectangle() {
        let mut detector = GestureDetector::default();
        for (ms, position, count) in [
            (10, [10.0, 0.0], 1),
            (510, [29.0, 19.0], 2),
            (960, [48.0, 0.0], 3),
            (1461, [48.0, 0.0], 1),
            (1500, [48.0, 20.0], 1),
        ] {
            send(&mut detector, Down, 0, position, ms - 10);
            assert_eq!(
                send(&mut detector, Up, 0, position, ms),
                [Tap { position, count }]
            );
        }
    }

    #[test]
    fn long_press_tracks_motion_and_runs_once_before_the_next_event() {
        let mut d = GestureDetector::default();
        let position = [3.0, -4.0];
        send(&mut d, Down, 0, [0.0; 2], 0);
        assert!(send(&mut d, Drag, 0, position, 299).is_empty());
        assert_eq!(d.advance(300_000_000), Some(LongPress { position }));
        assert_eq!(d.advance(400_000_000), None);
        assert_eq!(
            send(&mut d, Up, 0, position, 410),
            [Tap { position, count: 1 }]
        );

        send(&mut d, Down, 0, position, 500);
        assert_eq!(
            send(&mut d, Drag, 0, [23.0, -4.0], 800),
            [
                LongPress { position },
                Pan {
                    position: [23.0, -4.0],
                    delta: [20.0, 0.0]
                }
            ]
        );
        assert_eq!(send(&mut d, Up, 0, position, 950), [PanStop]);
    }

    #[test]
    fn pan_uses_last_delta_and_fling_uses_last_ten_intervals_including_up() {
        let mut d = GestureDetector::default();
        send(&mut d, Down, 0, [0.0; 2], 0);
        send(&mut d, Drag, 0, [19.0; 2], 10);
        assert_eq!(
            send(&mut d, Drag, 0, [20.0, 19.0], 20),
            [Pan {
                position: [20.0, 19.0],
                delta: [1.0, 0.0]
            }]
        );
        assert_eq!(d.advance(400_000_000), None);
        send(&mut d, Drag, 0, [0.0; 2], 400);
        for i in 1..10 {
            send(&mut d, Drag, 0, [i as f32, -2.0 * i as f32], 400 + i * 10);
        }
        assert_eq!(
            send(&mut d, Up, 0, [10.0, -20.0], 500),
            [
                PanStop,
                Fling {
                    velocity: [100.0, -200.0]
                }
            ]
        );
    }

    #[test]
    fn pinch_preserves_initial_pair_and_restarts_pan_on_remaining_pointer() {
        let mut d = GestureDetector::default();
        let initial = [[0.0; 2], [3.0, 4.0]];
        let current = [[0.0; 2], [0.0, 10.0]];
        send(&mut d, Down, 0, initial[0], 0);
        send(&mut d, Down, 1, initial[1], 10);
        send(&mut d, Down, 2, [1.0; 2], 20);
        assert_eq!(
            send(&mut d, Drag, 1, current[1], 30),
            [
                Pinch { initial, current },
                Zoom {
                    initial_distance: 5.0,
                    distance: 10.0
                }
            ]
        );
        assert_eq!(d.advance(400_000_000), None);
        assert_eq!(send(&mut d, Up, 0, current[0], 400), [PinchStop]);
        assert_eq!(
            send(&mut d, Drag, 1, [2.0, 11.0], 410),
            [Pan {
                position: [2.0, 11.0],
                delta: [2.0, 1.0]
            }]
        );
        assert_eq!(
            send(&mut d, Up, 1, [4.0, 12.0], 420),
            [
                PanStop,
                Fling {
                    velocity: [200.0, 100.0]
                }
            ]
        );
        assert!(d.any_touched());
        assert!(send(&mut d, Up, 2, [1.0; 2], 430).is_empty());
        assert!(!d.any_touched());
    }

    #[test]
    fn cancel_discards_pending_press_and_release_without_drag_can_fling() {
        let mut d = GestureDetector::default();
        send(&mut d, Down, 0, [0.0; 2], 0);
        assert!(send(&mut d, Cancel, 0, [0.0; 2], 300).is_empty());
        assert!(!d.any_touched());
        assert!(send(&mut d, Up, 0, [0.0; 2], 310).is_empty());
        send(&mut d, Down, 0, [0.0; 2], 400);
        assert_eq!(
            send(&mut d, Up, 0, [0.0, 20.0], 400),
            [Fling { velocity: [0.0; 2] }]
        );
    }
}
