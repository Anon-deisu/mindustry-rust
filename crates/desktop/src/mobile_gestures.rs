// Source: arc/input/GestureDetector.java; mindustry/input/InputHandler.java:add().
//! Touch gesture state for the real MobileInput controller. No world state lives here.
//! Coordinates cross from physical top-left to physical bottom-left exactly once.
//! Dispatch events in order; feed a LongPress listener result back before processing
//! another touch. Poll the long-press timer every frame, including stationary touches.

use std::time::{Duration, Instant};

use crate::client_input::{Touch, TouchPhase};

const HALF_TAP_SQUARE: f32 = 20.0;
const TAP_INTERVAL: Duration = Duration::from_millis(500);
const LONG_PRESS_DELAY: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MobileGesture {
    TouchDown {
        pointer: usize,
        point: [f32; 2],
    },
    TouchDragged {
        pointer: usize,
        point: [f32; 2],
    },
    TouchUp {
        pointer: usize,
        point: [f32; 2],
        any_touch: bool,
        cancelled: bool,
    },
    Tap {
        point: [f32; 2],
        count: i32,
    },
    LongPress {
        point: [f32; 2],
    },
    Pan {
        point: [f32; 2],
        delta: [f32; 2],
    },
    PanStop {
        pointer: usize,
        point: [f32; 2],
    },
    Zoom {
        initial_distance: f32,
        distance: f32,
    },
    PinchStop,
}

#[derive(Clone, Copy, Debug)]
struct Contact {
    id: u64,
    point: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
struct LastTap {
    pointer: usize,
    point: [f32; 2],
    time: Instant,
    count: i32,
}

#[derive(Debug, Default)]
pub struct MobileGestures {
    contacts: Vec<Option<Contact>>,
    points: [[f32; 2]; 2],
    initial_points: [[f32; 2]; 2],
    tap_center: [f32; 2],
    last_pan_point: [f32; 2],
    last_tap: Option<LastTap>,
    long_press_deadline: Option<Instant>,
    long_press_fired: bool,
    in_tap_rectangle: bool,
    pinching: bool,
    panning: bool,
}

impl MobileGestures {
    pub fn any_touch(&self) -> bool {
        self.contacts.iter().any(Option::is_some)
    }

    pub fn second_touch(&self) -> bool {
        self.contacts.get(1).is_some_and(Option::is_some)
    }

    pub fn pointer_position(&self, pointer: usize) -> Option<[f32; 2]> {
        self.contacts
            .get(pointer)
            .and_then(|contact| contact.map(|contact| contact.point))
    }

    pub fn is_panning(&self) -> bool {
        self.panning
    }

    /// Call on focus loss after cancelling the controller's active gesture.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn invalidate_tap_square(&mut self) {
        self.in_tap_rectangle = false;
    }

    /// Arc's cancel suppresses gesture callbacks until the next primary down.
    pub fn cancel(&mut self) {
        self.long_press_deadline = None;
        self.long_press_fired = true;
    }

    pub fn poll_long_press(&mut self, now: Instant) -> Option<MobileGesture> {
        let deadline = self.long_press_deadline?;
        if now < deadline {
            return None;
        }
        self.long_press_deadline = None;
        if self.long_press_fired {
            return None;
        }
        Some(MobileGesture::LongPress {
            point: self.points[0],
        })
    }

    /// MobileInput decides whether a long press was handled. Arc only suppresses
    /// later tap/pan callbacks when the listener returns true.
    pub fn long_press_result(&mut self, handled: bool) {
        self.long_press_fired = handled;
    }

    /// `now` is the host event's real monotonic timestamp. Before calling this,
    /// dispatch any due long press and report its result. Events precede raw
    /// TouchUp just as the detector precedes MobileInput in InputMultiplexer.
    pub fn touch(&mut self, touch: Touch, screen_height: f32, now: Instant) -> Vec<MobileGesture> {
        let point = [
            touch.location.x as f32,
            screen_height - touch.location.y as f32,
        ];
        let mut events = Vec::new();
        match touch.phase {
            TouchPhase::Started => {
                let pointer = match self.contacts.iter().position(Option::is_none) {
                    Some(pointer) => pointer,
                    None => {
                        self.contacts.push(None);
                        self.contacts.len() - 1
                    }
                };
                self.contacts[pointer] = Some(Contact {
                    id: touch.id,
                    point,
                });
                if pointer < 2 {
                    self.points[pointer] = point;
                    if pointer == 0 {
                        self.last_pan_point = point;
                        if self.second_touch() {
                            self.begin_pinch();
                        } else {
                            self.in_tap_rectangle = true;
                            self.pinching = false;
                            self.long_press_fired = false;
                            self.tap_center = point;
                            if self.long_press_deadline.is_none() {
                                self.long_press_deadline = Some(now + LONG_PRESS_DELAY);
                            }
                        }
                    } else {
                        self.begin_pinch();
                    }
                }
                events.push(MobileGesture::TouchDown { pointer, point });
            }
            TouchPhase::Moved => {
                let pointer = self.pointer_for(touch.id);
                self.contacts[pointer].as_mut().unwrap().point = point;
                if pointer < 2 && !self.long_press_fired {
                    self.points[pointer] = point;
                    if self.pinching {
                        events.push(MobileGesture::Zoom {
                            initial_distance: distance(
                                self.initial_points[0],
                                self.initial_points[1],
                            ),
                            distance: distance(self.points[0], self.points[1]),
                        });
                    } else {
                        let delta = [
                            point[0] - self.last_pan_point[0],
                            point[1] - self.last_pan_point[1],
                        ];
                        self.last_pan_point = point;
                        if self.in_tap_rectangle && !inside_tap_square(point, self.tap_center) {
                            self.long_press_deadline = None;
                            self.in_tap_rectangle = false;
                        }
                        if !self.in_tap_rectangle {
                            self.panning = true;
                            events.push(MobileGesture::Pan { point, delta });
                        }
                    }
                }
                events.push(MobileGesture::TouchDragged { pointer, point });
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let pointer = self.pointer_for(touch.id);
                self.contacts[pointer] = None;
                let cancelled = touch.phase == TouchPhase::Cancelled;
                if cancelled {
                    if pointer < 2 {
                        self.cancel();
                        self.in_tap_rectangle = false;
                        self.pinching = false;
                        self.panning = false;
                    }
                } else if pointer < 2 {
                    self.end_gesture(pointer, point, now, &mut events);
                }
                events.push(MobileGesture::TouchUp {
                    pointer,
                    point,
                    any_touch: self.any_touch(),
                    cancelled,
                });
            }
        }
        events
    }

    fn pointer_for(&self, id: u64) -> usize {
        self.contacts
            .iter()
            .position(|contact| contact.is_some_and(|contact| contact.id == id))
            .expect("touch move/up must follow its down")
    }

    fn begin_pinch(&mut self) {
        self.in_tap_rectangle = false;
        self.pinching = true;
        self.initial_points = self.points;
        self.long_press_deadline = None;
    }

    fn end_gesture(
        &mut self,
        pointer: usize,
        point: [f32; 2],
        now: Instant,
        events: &mut Vec<MobileGesture>,
    ) {
        if self.in_tap_rectangle && !inside_tap_square(point, self.tap_center) {
            self.in_tap_rectangle = false;
        }
        let was_panning = self.panning;
        self.panning = false;
        self.long_press_deadline = None;
        if self.long_press_fired {
            return;
        }
        if self.in_tap_rectangle {
            let count = match self.last_tap {
                Some(last)
                    if last.pointer == pointer
                        && now.duration_since(last.time) <= TAP_INTERVAL
                        && inside_tap_square(point, last.point) =>
                {
                    last.count + 1
                }
                _ => 1,
            };
            self.last_tap = Some(LastTap {
                pointer,
                point,
                time: now,
                count,
            });
            events.push(MobileGesture::Tap { point, count });
        } else if self.pinching {
            self.pinching = false;
            events.push(MobileGesture::PinchStop);
            self.panning = true;
            self.last_pan_point = self.points[1 - pointer];
        } else if was_panning {
            events.push(MobileGesture::PanStop { pointer, point });
        }
        // MobileInput inherits no-op fling/pinch callbacks. Only zoom and pan
        // need dispatch; a velocity history would have no controller consumer.
    }
}

fn inside_tap_square(point: [f32; 2], center: [f32; 2]) -> bool {
    (point[0] - center[0]).abs() < HALF_TAP_SQUARE && (point[1] - center[1]).abs() < HALF_TAP_SQUARE
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}
