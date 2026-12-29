// Source: Arc/arc-core/build.gradle, Arc/arc-core/src/arc/audio/{AudioSource,Soloud}.java
// SoLoud 2026.09.04: findFreeVoice_internal, getHandleFromVoice_internal, play.
use super::*;

// Buses and both protected and paused voices also occupy slots.
const VOICE_COUNT: usize = 100;

#[derive(Clone, Copy)]
pub(super) struct SourcePolicy {
    pub(super) priority: f32,
    pub(super) max_concurrent: i32,
    pub(super) group: i32,
    pub(super) min_interrupt: f32,
    pub(super) single_instance: bool,
    registered: bool,
}

impl Default for SourcePolicy {
    fn default() -> Self {
        Self {
            priority: 0.0,
            max_concurrent: 0,
            group: -1,
            min_interrupt: 0.0,
            single_instance: false,
            registered: false,
        }
    }
}

/// Group and priority belong to the instance once it has been started.
/// Later changes to its source only affect new plays.
pub(super) struct VoiceInfo {
    pub(super) id: i32,
    pub(super) protected: bool,
    group: i32,
    priority: f32,
    started: u64,
    paused_at: Option<u64>,
}

impl VoiceInfo {
    fn index(&self) -> u32 {
        (self.id as u32) >> 12
    }

    fn slot(&self) -> usize {
        (self.id as usize & 0xfff) - 1
    }

    pub(super) fn paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub(super) fn pause(&mut self, paused: bool, frame: u64) {
        if paused {
            self.paused_at.get_or_insert(frame);
        } else if let Some(at) = self.paused_at.take() {
            self.started += frame - at;
        }
    }

    // SoLoud uses mStreamTime, not mStreamPosition. A seek, pitch change
    // or pause of the parent bus must not reset the instance's playing time.
    fn elapsed(&self, frame: u64, rate: u32) -> f64 {
        (self.paused_at.unwrap_or(frame) - self.started) as f64 / f64::from(rate)
    }
}

impl NativeMixer {
    pub(super) fn policy_mut(&mut self, source: PlaybackSource) -> &mut SourcePolicy {
        match source {
            PlaybackSource::Audio(MapAudioSource::Sound(id)) => &mut self.sounds.get_mut(&id).unwrap().policy,
            PlaybackSource::Audio(MapAudioSource::Music(id)) => &mut self.music.get_mut(&id).unwrap().policy,
            PlaybackSource::Bus(bus) => &mut self.buses[bus.0].policy,
        }
    }

    fn find_slot(&self, policy: SourcePolicy) -> Option<(usize, Option<i32>)> {
        let mut slots = [None; VOICE_COUNT];
        for voice in self.voices.values().filter(|v| !v.sink.empty()).map(|v| &v.info)
            .chain(self.buses.iter().flat_map(|bus| &bus.instances))
        {
            slots[voice.slot()] = Some(voice);
        }

        let output = self.output.as_ref().unwrap();
        let frame = output.frame();
        let mut same_count = 0;
        let mut oldest = None;
        let mut oldest_index = u32::MAX;
        let mut best = None;
        let mut lowest = policy.priority;
        let mut lowest_index = u32::MAX;
        for (slot, entry) in slots.into_iter().enumerate() {
            let Some(voice) = entry else {
                if policy.max_concurrent <= 0 {
                    return Some((slot, None));
                }
                // A free slot does not bypass a full concurrent group.
                if lowest_index > 0 {
                    best = Some((slot, None));
                    lowest_index = 0;
                }
                continue;
            };
            if policy.max_concurrent > 0 && voice.group == policy.group {
                same_count += 1;
                if !voice.protected && voice.index() < oldest_index
                    && voice.elapsed(frame, output.rate) >= f64::from(policy.min_interrupt)
                {
                    oldest_index = voice.index();
                    oldest = Some((slot, Some(voice.id)));
                }
            }
            if (policy.max_concurrent <= 0 || lowest_index > 0) && !voice.protected
                && voice.priority <= lowest
                && (voice.priority < lowest || voice.index() < lowest_index)
            {
                lowest = voice.priority;
                lowest_index = voice.index();
                best = Some((slot, Some(voice.id)));
            }
        }
        if policy.max_concurrent > 0 && same_count >= policy.max_concurrent {
            // In-group retirement uses only the incoming minimum playtime
            // and age; priority is the independent global exhaustion rule.
            oldest
        } else {
            best
        }
    }

    pub(super) fn allocate_voice(&mut self, source: PlaybackSource) -> Option<VoiceInfo> {
        let mut policy = *self.policy_mut(source);
        if policy.single_instance {
            match source {
                PlaybackSource::Audio(source) => self.stop_source(source),
                PlaybackSource::Bus(bus) => self.stop_bus(bus),
            }
        }
        let (slot, victim) = self.find_slot(policy)?;
        if let Some(id) = victim {
            self.stop_voice(id);
        }

        if !policy.registered {
            policy.registered = true;
            if policy.group == -1 {
                policy.group = self.next_auto_group;
            }
            self.next_auto_group = self.next_auto_group.wrapping_sub(1);
            *self.policy_mut(source) = policy;
        }
        let id = ((self.play_index << 12) | (slot as u32 + 1)) as i32;
        // All upper bits set is reserved for a voice group handle.
        self.play_index = (self.play_index + 1) % 0xfffff;
        Some(VoiceInfo {
            id,
            protected: matches!(source, PlaybackSource::Bus(_)),
            group: policy.group,
            priority: policy.priority,
            started: self.output.as_ref().unwrap().frame(),
            paused_at: None,
        })
    }
}
