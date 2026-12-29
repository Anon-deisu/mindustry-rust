// Source: core/src/mindustry/game/AttackIndicators.java
use crate::TilePosition;
use std::collections::HashMap;

/// Packed position (low 32 bits) and IEEE-754 elapsed ticks (high 32 bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Indicator(pub i64);
impl Indicator {
    pub fn new(position: TilePosition, time: f32) -> Self {
        let time = if time.is_nan() {
            0x7fc00000
        } else {
            time.to_bits()
        };
        Self((((time as u64) << 32) | (position as u32 as u64)) as i64)
    }
    pub fn position(self) -> TilePosition {
        self.0 as i32
    }
    pub fn time(self) -> f32 {
        f32::from_bits(((self.0 as u64) >> 32) as u32)
    }
    pub fn with_time(self, time: f32) -> Self {
        Self::new(self.position(), time)
    }
}

#[derive(Clone, Debug, Default)]
pub struct AttackIndicators {
    indicators: Vec<Indicator>,
    size: usize,
    pos_to_index: HashMap<TilePosition, usize>,
}
impl AttackIndicators {
    pub const DURATION: f32 = 15.0 * 60.0;
    pub fn list(&self) -> &[Indicator] {
        &self.indicators[..self.size]
    }
    pub fn clear(&mut self) {
        self.size = 0;
        self.pos_to_index.clear();
    }
    pub fn add(&mut self, x: i32, y: i32) {
        let position = (x << 16) | (y & 0xffff);
        match self.pos_to_index.get(&position).copied() {
            Some(index) => self.indicators[index] = self.indicators[index].with_time(0.0),
            None => {
                self.pos_to_index.insert(position, self.size);
                let indicator = Indicator::new(position, 0.0);
                if self.size == self.indicators.len() {
                    self.indicators.push(indicator);
                } else {
                    self.indicators[self.size] = indicator;
                }
                self.size += 1;
            }
        }
    }
    pub fn update(&mut self, delta: f32) {
        let mut index = 0;
        while index < self.size {
            let indicator = self.indicators[index];
            let next = indicator.with_time(indicator.time() + delta);
            self.indicators[index] = next;
            if next.time() >= Self::DURATION {
                // LongSeq.removeIndex leaves the old last slot in its backing
                // array. AttackIndicators reads that slot even for a tail
                // removal, as long as another indicator is still active.
                self.size -= 1;
                self.indicators[index] = self.indicators[self.size];
                self.pos_to_index.remove(&next.position());
                if self.size > 0 {
                    self.pos_to_index
                        .insert(self.indicators[index].position(), index);
                }
            } else {
                index += 1;
            }
        }
    }
}
