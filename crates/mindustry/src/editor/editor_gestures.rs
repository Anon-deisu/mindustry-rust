// Source: core/src/mindustry/editor/MapView.java
// Source: core/src/mindustry/editor/WaveGraph.java
// Source: Arc/arc-core/src/arc/scene/event/ElementGestureListener.java
use crate::input::{Gesture, TouchEvent, TouchPhase, mobile_input::GestureDetector};

/// Arc's GestureDetector uses pointer slots 0 and 1. Native touch IDs remain
/// stable across a release but are not necessarily small or consecutive.
#[derive(Default)]
pub(crate) struct EditorGestures {
    contacts: [Option<u64>; 2],
    detector: GestureDetector,
}

impl EditorGestures {
    pub fn pinching(&self) -> bool {
        self.detector.touched(0) && self.detector.touched(1)
    }

    pub fn handle(
        &mut self,
        id: u64,
        phase: TouchPhase,
        position: [f32; 2],
        time_ns: u64,
        accepts: bool,
    ) -> Vec<Gesture> {
        let slot = if phase == TouchPhase::Down && accepts {
            self.contacts.iter().position(Option::is_none)
        } else {
            self.contacts
                .iter()
                .position(|&contact| contact == Some(id))
        };
        let Some(pointer) = slot else {
            return Vec::new();
        };
        match phase {
            TouchPhase::Down => self.contacts[pointer] = Some(id),
            TouchPhase::Drag => {}
            TouchPhase::Up => self.contacts[pointer] = None,
            TouchPhase::Cancel => self.contacts.fill(None),
        }
        self.detector.handle(TouchEvent {
            phase,
            pointer,
            position,
            time_ns,
        })
    }
}
