//! Monotonic intervals between successful game surface swaps. These are not
//! simulation ticks, configured FPS, or monitor scanout times.
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const REFRESH: Duration = Duration::from_millis(500);
pub const WINDOW_SECONDS: u64 = 10;
const WINDOW: Duration = Duration::from_secs(WINDOW_SECONDS);

#[derive(Default)]
pub struct FrameRate {
    last: Option<Instant>,
    recent_time: Duration,
    recent_count: usize,
    intervals: VecDeque<(Instant, Duration)>,
    pub stats: Option<FrameStats>,
}

pub struct FrameStats {
    pub fps: f64,
    pub average_fps: f64,
    pub low: Option<f64>,
    pub mean_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub over_33: usize,
    pub over_50: usize,
    pub count: usize,
    pub seconds: f64,
}

impl FrameRate {
    pub fn presented(&mut self, now: Instant) {
        let Some(previous) = self.last.replace(now) else {
            return;
        };
        let dt = now.duration_since(previous);
        if dt.is_zero() {
            return;
        }
        self.recent_time += dt;
        self.recent_count += 1;
        self.intervals.push_back((now, dt));
        if self.recent_time < REFRESH {
            return;
        }
        // Bucket by the end of each interval so an actual long stall is
        // represented once, in full, on the first frame after it.
        while now.duration_since(self.intervals.front().unwrap().0) >= WINDOW {
            self.intervals.pop_front();
        }
        let mut times: Vec<_> = self.intervals.iter().map(|&(_, dt)| dt).collect();
        times.sort_unstable();
        let n = times.len();
        let seconds = times.iter().sum::<Duration>().as_secs_f64();
        let percentile = |p: usize| times[(n * p).div_ceil(100) - 1].as_secs_f64() * 1000.0;
        // Average time of the slowest 1%, converted to FPS. This is not 1/P99.
        let low = (n >= 100).then(|| {
            let k = n.div_ceil(100);
            k as f64 / times[n - k..].iter().sum::<Duration>().as_secs_f64()
        });
        self.stats = Some(FrameStats {
            fps: self.recent_count as f64 / self.recent_time.as_secs_f64(),
            average_fps: n as f64 / seconds,
            low,
            mean_ms: seconds * 1000.0 / n as f64,
            p95_ms: percentile(95),
            p99_ms: percentile(99),
            max_ms: percentile(100),
            over_33: times
                .iter()
                .filter(|&&dt| dt > Duration::from_micros(33_300))
                .count(),
            over_50: times
                .iter()
                .filter(|&&dt| dt > Duration::from_millis(50))
                .count(),
            count: n,
            seconds,
        });
        self.recent_time = Duration::ZERO;
        self.recent_count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_present_is_a_baseline_and_short_samples_have_no_low() {
        let mut meter = FrameRate::default();
        let start = Instant::now();
        for i in 0..=24 {
            meter.presented(start + Duration::from_millis(i * 20));
        }
        assert!(meter.stats.is_none());
        meter.presented(start + REFRESH);
        let stats = meter.stats.unwrap();
        assert_eq!(stats.count, 25);
        assert_eq!(stats.fps, 50.0);
        assert_eq!(stats.mean_ms, 20.0);
        assert_eq!(stats.low, None);
    }

    #[test]
    fn low_averages_slowest_intervals_and_distinguishes_tail_from_percentile() {
        let mut meter = FrameRate::default();
        let mut now = Instant::now();
        meter.presented(now);
        // Four exact half-second batches, then a batch with a 40 ms and a 60 ms frame.
        for _ in 0..200 {
            now += Duration::from_millis(10);
            meter.presented(now);
        }
        for ms in [10; 40].into_iter().chain([40, 60]) {
            now += Duration::from_millis(ms);
            meter.presented(now);
        }
        let stats = meter.stats.unwrap();
        assert_eq!(stats.count, 242);
        assert_eq!(stats.fps, 84.0);
        assert_eq!(stats.average_fps, 96.8);
        assert_eq!(stats.p95_ms, 10.0);
        assert_eq!(stats.p99_ms, 10.0);
        assert_eq!(stats.max_ms, 60.0);
        assert!((stats.low.unwrap() - 3000.0 / 110.0).abs() < 1e-8);
        assert_eq!((stats.over_33, stats.over_50), (2, 1));
    }

    #[test]
    fn rolling_window_expires_stalls_and_excludes_the_left_boundary() {
        let mut meter = FrameRate::default();
        let mut now = Instant::now();
        meter.presented(now);
        now += Duration::from_millis(600);
        meter.presented(now);
        assert_eq!(meter.stats.as_ref().unwrap().over_50, 1);
        for _ in 0..200 {
            now += Duration::from_millis(50);
            meter.presented(now);
        }
        let stats = meter.stats.unwrap();
        assert_eq!(stats.count, 200);
        assert_eq!(stats.seconds, 10.0);
        assert_eq!(stats.over_50, 0);
        assert_eq!(stats.over_33, 200);
        assert_eq!(stats.low, Some(20.0));
    }

    #[test]
    fn one_percent_low_uses_the_two_slowest_of_two_hundred_frames() {
        let mut meter = FrameRate::default();
        let mut now = Instant::now();
        meter.presented(now);
        for ms in [10; 150]
            .into_iter()
            .chain([6; 40])
            .chain([11, 12, 13, 14, 15, 16, 17, 18, 40, 110])
        {
            now += Duration::from_millis(ms);
            meter.presented(now);
        }
        let stats = meter.stats.unwrap();
        assert_eq!(stats.count, 200);
        assert_eq!(stats.p95_ms, 10.0);
        assert_eq!(stats.p99_ms, 18.0);
        assert_eq!(stats.max_ms, 110.0);
        assert_eq!(stats.low, Some(2.0 / 0.15));
        assert_eq!((stats.over_33, stats.over_50), (2, 1));
    }
}
