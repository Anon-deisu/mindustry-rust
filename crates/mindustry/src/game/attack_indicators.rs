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
    pos_to_index: HashMap<TilePosition, usize>,
}
impl AttackIndicators {
    pub const DURATION: f32 = 15.0 * 60.0;
    pub fn list(&self) -> &[Indicator] {
        &self.indicators
    }
    pub fn clear(&mut self) {
        self.indicators.clear();
        self.pos_to_index.clear();
    }
    pub fn add(&mut self, x: i32, y: i32) {
        let position = (x << 16) | (y & 0xffff);
        match self.pos_to_index.get(&position).copied() {
            Some(index) => self.indicators[index] = self.indicators[index].with_time(0.0),
            None => {
                self.pos_to_index.insert(position, self.indicators.len());
                self.indicators.push(Indicator::new(position, 0.0));
            }
        }
    }
    pub fn update(&mut self, delta: f32) {
        let mut index = 0;
        while index < self.indicators.len() {
            let indicator = self.indicators[index];
            let next = indicator.with_time(indicator.time() + delta);
            self.indicators[index] = next;
            if next.time() >= Self::DURATION {
                self.indicators.swap_remove(index);
                self.pos_to_index.remove(&next.position());
                if index < self.indicators.len() {
                    self.pos_to_index
                        .insert(self.indicators[index].position(), index);
                }
            } else {
                index += 1;
            }
        }
    }
}
