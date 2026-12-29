// Source: core/src/mindustry/entities/comp/TimerComp.java
// Source: Arc/arc-core/src/arc/util/Interval.java

/// Runs one retained interval slot using the simulation clock.
///
/// `TimerComp.timer` treats an infinite interval as disabled. A finite slot
/// triggers when its interval elapsed or when the clock moved backwards, then
/// stores the current clock value for the next check.
pub fn timer(times: &mut [f32], index: usize, interval: f32, time: f32) -> bool {
    if interval.is_infinite() {
        return false;
    }
    interval_get(times, index, interval, time)
}

/// Reading the public Interval directly does not pass TimerComp's infinity test.
pub(crate) fn interval_get(times: &mut [f32], index: usize, interval: f32, time: f32) -> bool {
    let triggered = interval_check(times, index, interval, time);
    if triggered {
        times[index] = time;
    }
    triggered
}

pub(crate) fn interval_check(times: &[f32], index: usize, interval: f32, time: f32) -> bool {
    time - times[index] >= interval || time < times[index]
}
