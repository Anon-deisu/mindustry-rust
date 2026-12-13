// Source: core/src/mindustry/world/modules/ItemModule.java
// Source: core/src/mindustry/world/modules/LiquidModule.java
/// Per-observed-module flow samples. Java's static arrays are an allocation cache;
/// ownership here lets independently observed inventories retain their own samples.
#[derive(Clone, Debug)]
pub(crate) struct Flow {
    samples: Vec<Vec<f32>>,
    sums: Vec<f32>,
    display: Vec<f32>,
    seen: Vec<bool>,
    index: usize,
    added: usize,
    window: usize,
    poll_time: f32,
    display_time: f32,
    active: bool,
}

impl Flow {
    pub fn new(count: usize, window: usize) -> Self {
        Self {
            samples: vec![vec![0.0; window]; count],
            sums: vec![0.0; count],
            display: vec![-1.0; count],
            seen: vec![false; count],
            index: 0,
            added: 0,
            window,
            poll_time: 0.0,
            display_time: 0.0,
            active: false,
        }
    }
    pub fn add(&mut self, id: usize, amount: f32) {
        if self.active {
            self.sums[id] += amount;
        }
    }
    pub fn update(&mut self, time: f32) {
        if time - self.poll_time < 10.0 && time >= self.poll_time {
            return;
        }
        self.poll_time = time;
        self.active = true;
        let refresh = time - self.display_time >= 15.0 || time < self.display_time;
        if refresh {
            self.display_time = time;
        }
        self.added = (self.added + 1).min(self.window);
        for id in 0..self.sums.len() {
            self.samples[id][self.index] = self.sums[id];
            self.seen[id] |= self.sums[id] > 0.0;
            self.sums[id] = 0.0;
            if refresh {
                self.display[id] = if self.added == self.window {
                    self.samples[id].iter().sum::<f32>() / self.window as f32 / 10.0
                } else {
                    -1.0
                };
            }
        }
        self.index = (self.index + 1) % self.window;
    }
    pub fn rate(&self, id: usize) -> f32 {
        if self.active {
            self.display[id] * 60.0
        } else {
            -1.0
        }
    }
    pub fn has(&self, id: usize) -> bool {
        self.seen[id]
    }
}
