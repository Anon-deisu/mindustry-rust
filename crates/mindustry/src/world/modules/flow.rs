// Source: core/src/mindustry/world/modules/ItemModule.java
// Source: core/src/mindustry/world/modules/LiquidModule.java
use crate::arc::{math::WindowedMean, util::interval::Interval};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

#[derive(Clone, Copy, Debug)]
pub(crate) enum FlowClass {
    Items,
    Liquids,
}

/// A module's nullable flow field points at the original shared sample array.
/// The class owns sums, displayed values, seen bits and both timer slots.
#[derive(Clone, Debug)]
pub(crate) struct Flow {
    class: FlowClass,
    samples: Rc<RefCell<Vec<WindowedMean>>>,
}
struct FlowCache {
    timer: Interval,
    samples: Option<Rc<RefCell<Vec<WindowedMean>>>>,
    sums: Option<Vec<f32>>,
    display: Option<Vec<f32>>,
    seen: BTreeSet<usize>,
}
impl FlowCache {
    fn new() -> Self {
        Self {
            timer: Interval::new(2),
            samples: None,
            sums: None,
            display: None,
            seen: BTreeSet::new(),
        }
    }
}
thread_local! {
    static ITEM_FLOW: RefCell<FlowCache> = RefCell::new(FlowCache::new());
    static LIQUID_FLOW: RefCell<FlowCache> = RefCell::new(FlowCache::new());
}
impl FlowClass {
    fn with<R>(self, action: impl FnOnce(&mut FlowCache) -> R) -> R {
        match self {
            Self::Items => ITEM_FLOW.with(|cache| action(&mut cache.borrow_mut())),
            Self::Liquids => LIQUID_FLOW.with(|cache| action(&mut cache.borrow_mut())),
        }
    }
    pub fn invalidate_arrays(self) {
        self.with(|cache| {
            cache.samples = None;
            cache.sums = None;
            cache.display = None;
        });
    }
    fn window(self) -> usize {
        match self {
            Self::Items => 12,
            Self::Liquids => 6,
        }
    }
}
impl Flow {
    /// Poll before resizing or attaching flow, exactly like updateFlow(). The
    /// count is from the current canonical content registry, not an old module.
    pub fn update<T: Default + Clone>(
        slot: &mut Option<Self>,
        values: &mut Vec<T>,
        class: FlowClass,
        time: f32,
        count: usize,
    ) {
        class.with(|cache| {
            if !cache.timer.get(1, 10.0, time) {
                return;
            }
            if values.len() != count {
                values.resize(count, T::default());
            }
            let initialize = slot
                .as_ref()
                .is_none_or(|flow| flow.samples.borrow().len() != count)
                || cache.sums.is_none()
                || cache.samples.is_none();
            if initialize {
                if cache
                    .samples
                    .as_ref()
                    .is_none_or(|samples| samples.borrow().len() != values.len())
                {
                    cache.samples = Some(Rc::new(RefCell::new(
                        (0..values.len())
                            .map(|_| WindowedMean::new(class.window()))
                            .collect(),
                    )));
                    cache.sums = Some(vec![0.0; values.len()]);
                    cache.display = Some(vec![0.0; values.len()]);
                    // Java does not clear the static Bits on allocation.
                } else {
                    for mean in cache.samples.as_ref().unwrap().borrow_mut().iter_mut() {
                        mean.reset();
                    }
                    cache.sums.as_mut().unwrap().fill(0.0);
                    cache.seen.clear();
                }
                cache.display.as_mut().unwrap().fill(-1.0);
                *slot = Some(Self {
                    class,
                    samples: Rc::clone(cache.samples.as_ref().unwrap()),
                });
            }
            let refresh = cache.timer.get_first(15.0, time);
            let mut samples = slot.as_ref().unwrap().samples.borrow_mut();
            for id in 0..values.len() {
                let amount = cache.sums.as_ref().unwrap()[id];
                samples[id].add(amount);
                if amount > 0.0 {
                    cache.seen.insert(id);
                }
                cache.sums.as_mut().unwrap()[id] = 0.0;
                if refresh {
                    cache.display.as_mut().unwrap()[id] = if samples[id].has_enough_data() {
                        samples[id].mean() / 10.0
                    } else {
                        -1.0
                    };
                }
            }
        });
    }
    pub fn add(&self, id: usize, amount: f32) {
        self.class
            .with(|cache| cache.sums.as_mut().unwrap()[id] += amount);
    }
    pub fn rate(&self, id: usize) -> f32 {
        self.class.with(|cache| {
            cache
                .display
                .as_ref()
                .map_or(-1.0, |display| display[id] * 60.0)
        })
    }
    pub fn has(&self, id: usize) -> bool {
        self.class.with(|cache| cache.seen.contains(&id))
    }
}
