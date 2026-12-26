// Source: core/src/mindustry/entities/comp/HealthComp.java
/// The entity owner consumes Killed by running killed hooks and removing the entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum HealthEvent {
    Unchanged,
    Killed,
}

#[derive(Clone, Debug)]
pub struct HealthComp {
    pub health: f32,
    pub hit_time: f32,
    pub max_health: f32,
    pub dead: bool,
}
impl Default for HealthComp {
    fn default() -> Self {
        Self {
            health: 0.0,
            hit_time: 0.0,
            max_health: 1.0,
            dead: false,
        }
    }
}
impl HealthComp {
    pub const HIT_DURATION: f32 = 9.0;
    pub fn is_valid(&self, added: bool) -> bool {
        !self.dead && added
    }
    pub fn health_fraction(&self) -> f32 {
        self.health / self.max_health
    }
    pub fn update(&mut self, delta: f32) {
        self.hit_time -= delta / Self::HIT_DURATION;
    }
    pub fn kill(&mut self) -> HealthEvent {
        if self.dead {
            return HealthEvent::Unchanged;
        }
        self.health = if self.health.is_nan() {
            f32::NAN
        } else {
            self.health.min(0.0)
        };
        self.dead = true;
        HealthEvent::Killed
    }
    pub fn heal_full(&mut self) {
        self.dead = false;
        self.health = self.max_health;
    }
    pub fn damaged(&self) -> bool {
        self.health < self.max_health - 0.001
    }
    pub fn damage(&mut self, amount: f32) -> HealthEvent {
        if self.health.is_nan() {
            self.health = 0.0;
        }
        self.health -= amount;
        self.hit_time = 1.0;
        if self.health <= 0.0 && !self.dead {
            self.kill()
        } else {
            HealthEvent::Unchanged
        }
    }
    pub fn damage_with_effect(&mut self, amount: f32, with_effect: bool) -> HealthEvent {
        let previous = self.hit_time;
        let event = self.damage(amount);
        if !with_effect {
            self.hit_time = previous;
        }
        event
    }
    pub fn damage_pierce(&mut self, amount: f32, with_effect: bool) -> HealthEvent {
        self.damage_with_effect(amount, with_effect)
    }
    pub fn damage_armor_mult(
        &mut self,
        amount: f32,
        _armor_mult: f32,
        with_effect: bool,
    ) -> HealthEvent {
        self.damage_with_effect(amount, with_effect)
    }
    pub fn damage_continuous(&mut self, amount: f32, delta: f32) -> HealthEvent {
        self.damage_with_effect(amount * delta, self.hit_time <= -10.0 + Self::HIT_DURATION)
    }
    pub fn damage_continuous_pierce(&mut self, amount: f32, delta: f32) -> HealthEvent {
        self.damage_pierce(amount * delta, self.hit_time <= -20.0 + Self::HIT_DURATION)
    }
    pub fn damage_continuous_armor_mult(
        &mut self,
        amount: f32,
        armor_mult: f32,
        delta: f32,
    ) -> HealthEvent {
        self.damage_armor_mult(
            amount * delta,
            armor_mult,
            self.hit_time <= -20.0 + Self::HIT_DURATION,
        )
    }
    pub fn clamp_health(&mut self) {
        if self.health.is_nan() || self.max_health.is_nan() {
            self.health = 0.0;
        } else {
            self.health = self.health.min(self.max_health);
        }
    }
    pub fn heal(&mut self, amount: f32) {
        self.health += amount;
        self.clamp_health();
    }
    pub fn heal_fraction(&mut self, amount: f32) {
        self.heal(amount * self.max_health);
    }
}
