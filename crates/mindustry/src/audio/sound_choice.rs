// Source: Arc/arc-core/src/arc/audio/RandomSound.java
// A named Sound is resolved by the host's one audio object registry. Inline
// RandomSound objects retain their one child-array allocation across patch undo.
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum SoundChoice {
    Named(String),
    Random(Rc<[SoundChoice]>),
}
