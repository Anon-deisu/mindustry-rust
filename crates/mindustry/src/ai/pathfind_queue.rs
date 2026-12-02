// Source: core/src/mindustry/ai/PathfindQueue.java

/// Array-backed min-heap with the same equal-weight ordering as Mindustry.
#[derive(Clone, Debug)]
pub struct PathfindQueue {
    pub queue: Vec<i32>,
    pub weights: Vec<f32>,
    pub size: usize,
}

impl Default for PathfindQueue {
    fn default() -> Self {
        Self::new(12)
    }
}

impl PathfindQueue {
    pub fn new(initial_capacity: usize) -> Self {
        Self {
            queue: vec![0; initial_capacity],
            weights: vec![0.0; initial_capacity],
            size: 0,
        }
    }

    pub fn empty(&self) -> bool {
        self.size == 0
    }

    pub fn add(&mut self, value: i32, weight: f32) -> bool {
        self.add_by(value, weight, f32::partial_cmp)
    }

    pub(crate) fn add_by(
        &mut self,
        value: i32,
        weight: f32,
        compare: impl Fn(&f32, &f32) -> Option<std::cmp::Ordering>,
    ) -> bool {
        let index = self.size;
        if index >= self.queue.len() {
            self.grow_to_size(index + 1);
        }
        self.size += 1;
        self.sift_up(index, value, weight, compare);
        true
    }

    pub fn peek(&self) -> i32 {
        if self.empty() {
            0
        } else {
            self.queue[0]
        }
    }

    pub fn clear(&mut self) {
        self.size = 0;
    }

    pub fn poll(&mut self) -> i32 {
        self.poll_by(f32::partial_cmp)
    }

    pub(crate) fn poll_by(
        &mut self,
        compare: impl Fn(&f32, &f32) -> Option<std::cmp::Ordering>,
    ) -> i32 {
        if self.empty() {
            return 0;
        }
        self.size -= 1;
        let result = self.queue[0];
        if self.size != 0 {
            self.sift_down(0, self.queue[self.size], self.weights[self.size], compare);
        }
        result
    }

    fn sift_up(
        &mut self,
        mut index: usize,
        value: i32,
        weight: f32,
        compare: impl Fn(&f32, &f32) -> Option<std::cmp::Ordering>,
    ) {
        while index > 0 {
            let parent = (index - 1) >> 1;
            if matches!(
                compare(&weight, &self.weights[parent]),
                Some(std::cmp::Ordering::Equal | std::cmp::Ordering::Greater)
            ) {
                break;
            }
            self.queue[index] = self.queue[parent];
            self.weights[index] = self.weights[parent];
            index = parent;
        }
        self.queue[index] = value;
        self.weights[index] = weight;
    }

    fn sift_down(
        &mut self,
        mut index: usize,
        value: i32,
        weight: f32,
        compare: impl Fn(&f32, &f32) -> Option<std::cmp::Ordering>,
    ) {
        let half = self.size >> 1;
        while index < half {
            let mut child = (index << 1) + 1;
            let right = child + 1;
            if right < self.size
                && compare(&self.weights[child], &self.weights[right])
                    == Some(std::cmp::Ordering::Greater)
            {
                child = right;
            }
            if matches!(
                compare(&weight, &self.weights[child]),
                Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
            ) {
                break;
            }
            self.queue[index] = self.queue[child];
            self.weights[index] = self.weights[child];
            index = child;
        }
        self.queue[index] = value;
        self.weights[index] = weight;
    }

    fn grow_to_size(&mut self, minimum: usize) {
        let old = self.queue.len();
        let capacity = if old < 64 { (old + 1) * 2 } else { old * 3 / 2 }.max(minimum);
        self.queue.resize(capacity, 0);
        self.weights.resize(capacity, 0.0);
    }
}
