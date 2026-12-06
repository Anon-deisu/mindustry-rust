// Source: core/src/mindustry/audio/SoundControl.java (addAmbientSource/AudioThread)
//! Ambient sources retain the original Building objects on their owning thread.
//!
//! The 20 Hz worker requests a complete doLoop and waits for its owner-thread
//! acknowledgement. The owner reads canonical bodies when servicing that request;
//! no entity ID lookup, cached Building projection, Rc, or World crosses threads.
use super::{
    building_ambient::{read_source, AmbientReading},
    SoundData, SoundId,
};
use crate::{
    arc::util::TaskQueue,
    core::World,
    entities::{application_tasks::ApplicationTask, UnitWorld},
    game::GameState,
    world::BuildingRef,
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fmt,
    rc::Rc,
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TickState {
    Idle,
    Requested,
    Complete,
    Exit,
    Stopped,
}

struct TickBridge {
    state: Mutex<TickState>,
    changed: Condvar,
}

impl TickBridge {
    fn new() -> Self {
        Self { state: Mutex::new(TickState::Idle), changed: Condvar::new() }
    }

    fn run(&self) {
        let target = Duration::from_nanos(1_000_000_000 / 20);
        loop {
            let started = Instant::now();
            let mut state = self.state.lock().unwrap();
            if *state == TickState::Stopped {
                break;
            }
            *state = TickState::Requested;
            state = self.changed.wait_while(state, |state| *state == TickState::Requested).unwrap();
            if matches!(*state, TickState::Exit | TickState::Stopped) {
                break;
            }
            // Completion includes the owner-thread reads, not just posting the
            // request. A slow frame therefore does not queue obsolete read jobs.
            *state = TickState::Idle;
            let elapsed = started.elapsed();
            if elapsed < target {
                state = self.changed.wait_timeout_while(
                    state, target - elapsed, |state| *state == TickState::Idle,
                ).unwrap().0;
            }
            if *state == TickState::Stopped {
                break;
            }
        }
    }
}

/// Seq(false, 16, AmbientSource.class), including the backing-array identity
/// cached by AudioThread before it drains inputSources.
struct SourceSeq {
    items: Rc<RefCell<Vec<Option<BuildingRef>>>>,
    size: usize,
}

impl SourceSeq {
    fn new() -> Self {
        Self { items: Rc::new(RefCell::new(vec![None; 16])), size: 0 }
    }

    fn add(&mut self, source: BuildingRef) {
        if self.size == self.items.borrow().len() {
            // Arc Seq.add uses a float multiply and Java's truncating cast.
            let capacity = 8.max((self.size as f32 * 1.75) as usize);
            let mut items = vec![None; capacity];
            items[..self.size].clone_from_slice(&self.items.borrow()[..self.size]);
            self.items = Rc::new(RefCell::new(items));
        }
        self.items.borrow_mut()[self.size] = Some(source);
        self.size += 1;
    }

    fn remove(&mut self, index: usize) {
        self.size -= 1;
        let mut items = self.items.borrow_mut();
        items.swap(index, self.size);
        items[self.size] = None;
    }
}

struct AmbientSession {
    launching: bool,
    // These are the actual source references. Duplicate registrations retain
    // duplicate slots; invalid unordered removal drops that slot's Rc root.
    sources: SourceSeq,
    input_sources: Vec<BuildingRef>,
    sounds: BTreeMap<SoundId, SoundData>,
    output: Vec<SoundData>,
    bridge: Arc<TickBridge>,
    thread: Option<JoinHandle<()>>,
}

impl AmbientSession {
    fn new() -> Self {
        Self {
            launching: true,
            sources: SourceSeq::new(),
            input_sources: Vec::new(),
            sounds: BTreeMap::new(),
            output: Vec::new(),
            bridge: Arc::new(TickBridge::new()),
            thread: None,
        }
    }

    fn start(&mut self) {
        let bridge = Arc::clone(&self.bridge);
        self.thread = Some(thread::Builder::new().name("AmbientAudio".into())
            .spawn(move || bridge.run()).unwrap());
        self.launching = false;
    }

    fn stop(&mut self) {
        *self.bridge.state.lock().unwrap() = TickState::Stopped;
        self.bridge.changed.notify_one();
        if let Some(thread) = self.thread.take() {
            thread.join().unwrap();
        }
    }

    fn do_loop(
        &mut self,
        world: &World,
        units: &UnitWorld,
        state: &GameState,
        calc_falloff: &impl Fn(SoundId, f32, f32) -> f32,
    ) {
        // Both the old array reference and size precede inputSources.poll().
        // If add reallocates, invalid removal edits the new array while this
        // round still reads the old one, exactly like the source local items.
        let items = Rc::clone(&self.sources.items);
        let mut size = self.sources.size;
        for source in self.input_sources.drain(..) {
            self.sources.add(source);
        }
        let mut local = Vec::new();
        let mut index = 0;
        while index < size {
            let reading = read_source(world, units, state, items.borrow()[index].as_ref().unwrap());
            match reading {
                AmbientReading::Invalid => {
                    self.sources.remove(index);
                    size -= 1;
                    continue;
                }
                AmbientReading::Silent => {}
                AmbientReading::Playing { sound, x, y, volume } => {
                    let data = self.sounds.entry(sound).or_insert_with(|| SoundData {
                        sound, ..SoundData::default()
                    });
                    let silent = data.volume == 0.0;
                    data.accumulate(calc_falloff(sound, x, y), x, y, volume, 1.0);
                    if silent && data.volume > 0.0 {
                        local.push(sound);
                    }
                }
            }
            index += 1;
        }
        self.output.clear();
        for sound in local {
            self.output.push(self.sounds[&sound].clone());
        }
        for data in self.sounds.values_mut() {
            data.clear_accumulation();
        }
    }
}

impl Drop for AmbientSession {
    fn drop(&mut self) {
        self.stop();
    }
}

/// SoundControl's ambientThread reference, including its deferred start phase.
/// Its source handles are ordinary external references for retired-object GC;
/// neither this owner nor the worker installs an immortal root registration.
#[derive(Default)]
pub struct AmbientSources {
    active: Rc<RefCell<Option<Rc<RefCell<AmbientSession>>>>>,
}

impl fmt::Debug for AmbientSources {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("AmbientSources")
            .field("has_thread", &self.active.borrow().is_some())
            .finish()
    }
}

impl AmbientSources {
    pub fn add_source(&mut self, source: BuildingRef, tasks: &TaskQueue<ApplicationTask>) {
        let mut active = self.active.borrow_mut();
        if let Some(session) = active.as_ref() {
            let mut session = session.borrow_mut();
            if session.launching {
                session.sources.add(source);
            } else {
                session.input_sources.push(source);
            }
        } else {
            let session = Rc::new(RefCell::new(AmbientSession::new()));
            *active = Some(Rc::clone(&session));
            let owner = Rc::downgrade(&self.active);
            // The original first add only creates/posts the AudioThread: it
            // does not put that first argument into either source sequence.
            tasks.post(ApplicationTask::Runnable(Rc::new(move || {
                if let Some(owner) = owner.upgrade() {
                    if owner.borrow().as_ref().is_some_and(|current| Rc::ptr_eq(current, &session)) {
                        session.borrow_mut().start();
                    }
                }
            })));
        }
    }

    /// Service a worker request with current owner data. Call every app frame,
    /// including pause/menu; only updateLoops' game/unpaused branch copies the
    /// returned output into its next loop accumulator.
    pub fn update(
        &mut self,
        world: &World,
        units: &UnitWorld,
        state: &GameState,
        calc_falloff: impl Fn(SoundId, f32, f32) -> f32,
    ) -> Vec<SoundData> {
        let active = self.active.borrow();
        let Some(session) = active.as_ref() else { return Vec::new() };
        let mut session = session.borrow_mut();
        let requested = *session.bridge.state.lock().unwrap() == TickState::Requested;
        if requested {
            if state.is_menu() {
                *session.bridge.state.lock().unwrap() = TickState::Exit;
            } else {
                if state.is_playing() {
                    session.do_loop(world, units, state, &calc_falloff);
                }
                *session.bridge.state.lock().unwrap() = TickState::Complete;
            }
            session.bridge.changed.notify_one();
        }
        session.output.clone()
    }

    pub fn reset(&mut self) {
        if let Some(session) = self.active.borrow_mut().take() {
            session.borrow_mut().stop();
        }
        // An already-posted start runnable still retains its original session
        // until the app queue releases it, exactly like the captured Java Thread.
    }
}

impl Drop for AmbientSources {
    fn drop(&mut self) {
        self.reset();
    }
}
