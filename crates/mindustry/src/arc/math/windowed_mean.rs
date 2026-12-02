// Source: Arc/arc-core/src/arc/math/WindowedMean.java
#[derive(Clone, Debug)]
pub struct WindowedMean {
    values: Vec<f32>,
    added_values: usize,
    last_value: usize,
    mean: f32,
    dirty: bool,
}
impl WindowedMean {
    pub fn new(window_size: usize) -> Self {
        Self {
            values: vec![0.0; window_size],
            added_values: 0,
            last_value: 0,
            mean: 0.0,
            dirty: true,
        }
    }
    pub fn reset(&mut self) {
        self.added_values = 0;
        self.last_value = 0;
        self.mean = 0.0;
    }
    pub fn get(&self, index: i32) -> f32 {
        self.values[index
            .wrapping_add(self.last_value as i32)
            .rem_euclid(self.values.len() as i32) as usize]
    }
    pub fn has_enough_data(&self) -> bool {
        self.added_values >= self.values.len()
    }
    pub fn clear(&mut self) {
        self.added_values = 0;
        self.last_value = 0;
        self.values.fill(0.0);
        self.dirty = true;
    }
    pub fn fill(&mut self, value: f32) {
        self.dirty = true;
        self.values.fill(value);
        self.added_values = self.values.len();
    }
    pub fn add(&mut self, value: f32) {
        if self.added_values < self.values.len() {
            self.added_values += 1;
        }
        self.values[self.last_value] = value;
        self.last_value += 1;
        if self.last_value > self.values.len() - 1 {
            self.last_value = 0;
        }
        self.dirty = true;
    }
    pub fn mean(&mut self) -> f32 {
        if !self.has_enough_data() {
            return 0.0;
        }
        if self.dirty {
            self.mean =
                self.values.iter().fold(0.0, |sum, value| sum + value) / self.values.len() as f32;
            self.dirty = false;
        }
        self.mean
    }
    pub fn raw_mean(&mut self) -> f32 {
        if self.has_enough_data() {
            self.mean()
        } else if self.added_values == 0 {
            0.0
        } else {
            self.values[..self.last_value]
                .iter()
                .fold(0.0, |sum, value| sum + value)
                / self.added_values as f32
        }
    }
    pub fn oldest(&self) -> f32 {
        self.values[if self.added_values < self.values.len() {
            0
        } else {
            self.last_value
        }]
    }
    pub fn latest(&self) -> f32 {
        self.values[if self.last_value == 0 {
            self.values.len() - 1
        } else {
            self.last_value - 1
        }]
    }
    pub fn standard_deviation(&mut self) -> f32 {
        if !self.has_enough_data() {
            return 0.0;
        }
        let mean = self.mean();
        let sum = self
            .values
            .iter()
            .fold(0.0, |sum, &value| sum + (value - mean) * (value - mean));
        ((sum / self.values.len() as f32) as f64).sqrt() as f32
    }
    pub fn lowest(&self) -> f32 {
        self.values.iter().copied().fold(f32::MAX, |lowest, value| {
            if lowest.is_nan() || value.is_nan() {
                f32::NAN
            } else {
                lowest.min(value)
            }
        })
    }
    /// The upstream starts at Float.MIN_NORMAL, including for entirely negative windows.
    pub fn highest(&self) -> f32 {
        self.values
            .iter()
            .copied()
            .fold(f32::MIN_POSITIVE, |highest, value| {
                if highest.is_nan() || value.is_nan() {
                    f32::NAN
                } else {
                    highest.max(value)
                }
            })
    }
    pub fn get_count(&self) -> usize {
        self.added_values
    }
    pub fn get_window_size(&self) -> usize {
        self.values.len()
    }
    pub fn get_window_values(&self) -> Vec<f32> {
        if self.has_enough_data() {
            (0..self.added_values)
                .map(|index| self.values[(index + self.last_value) % self.values.len()])
                .collect()
        } else {
            self.values[..self.added_values].to_vec()
        }
    }
}
