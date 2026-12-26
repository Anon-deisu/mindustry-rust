// Source: Arc/arc-core/src/arc/mock/MockGraphics.java (updateTime/incrementFrameId)
use std::time::{Duration, Instant};

pub struct HeadlessClock {
    pub frame_id: i64,
    pub delta_time: f32,
    pub frames_per_second: i32,
    frames: i32,
    frame_start: Option<Instant>,
    last_time: Instant,
}
impl HeadlessClock {
    pub fn new() -> Self {
        Self {
            frame_id: -1,
            delta_time: 0.0,
            frames_per_second: 0,
            frames: 0,
            frame_start: None,
            last_time: Instant::now(),
        }
    }
    pub fn begin_frame(&mut self) {
        self.frame_id += 1;
    }
    pub fn update_time(&mut self, time: Instant) {
        self.delta_time = time.duration_since(self.last_time).as_secs_f32();
        self.last_time = time;
        if self
            .frame_start
            .is_none_or(|start| time.duration_since(start) >= Duration::from_secs(1))
        {
            self.frames_per_second = self.frames;
            self.frames = 0;
            self.frame_start = Some(time);
        }
        self.frames += 1;
    }
}
