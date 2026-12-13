// Source: core/src/mindustry/entities/comp/TimerComp.java
// Source: Arc/arc-core/src/arc/util/Interval.java

/// TimerComp.timer differs from direct Interval.get calls: infinite intervals
/// do not read or update the retained interval array, even when Time.time rewinds.
pub fn timer(times: &mut [f32], index: usize, interval: f32, time: f32) -> bool {
    if interval.is_infinite() {
        return false;
    }
    let triggered = time - times[index] >= interval || time < times[index];
    if triggered {
        times[index] = time;
    }
    triggered
}
