// Source: Arc/arc-core/src/arc/math/Rand.java
// Original authors: Inferno and davebaol.
//! Arc's xorshift128+ generator, including its Java overflow and byte ordering.
use std::{
    fmt,
    sync::{Arc, Mutex},
};

enum RandState {
    Owned([i64; 2]),
    Shared(Arc<Mutex<[i64; 2]>>),
}

pub struct Rand {
    state: RandState,
}

impl Clone for Rand {
    fn clone(&self) -> Self {
        let [seed0, seed1] = self.snapshot();
        Self::from_state(seed0, seed1)
    }
}

impl fmt::Debug for Rand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [seed0, seed1] = self.snapshot();
        f.debug_struct("Rand")
            .field("seed0", &seed0)
            .field("seed1", &seed1)
            .finish()
    }
}

impl PartialEq for Rand {
    fn eq(&self, other: &Self) -> bool {
        if let (RandState::Shared(left), RandState::Shared(right)) = (&self.state, &other.state) {
            if Arc::ptr_eq(left, right) {
                return true;
            }
        }
        self.snapshot() == other.snapshot()
    }
}

impl Eq for Rand {}

impl Default for Rand {
    fn default() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::{SystemTime, UNIX_EPOCH};
        // Arc's no-argument constructor seeds itself with new Random().nextLong().
        static UNIQUIFIER: AtomicU64 = AtomicU64::new(8682522807148012);
        let unique = UNIQUIFIER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                Some(value.wrapping_mul(1181783497276652981))
            })
            .unwrap()
            .wrapping_mul(1181783497276652981);
        let seed = unique
            ^ SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64;
        const MASK: u64 = (1 << 48) - 1;
        let mut state = (seed ^ 0x5deece66d) & MASK;
        let mut next = || {
            state = state.wrapping_mul(0x5deece66d).wrapping_add(11) & MASK;
            (state >> 16) as i32 as i64
        };
        let high = next();
        let low = next();
        Self::new((high << 32).wrapping_add(low))
    }
}

impl Rand {
    pub fn new(seed: i64) -> Self {
        let mut result = Self::from_state(0, 0);
        result.set_seed(seed);
        result
    }
    pub const fn from_state(seed0: i64, seed1: i64) -> Self {
        Self { state: RandState::Owned([seed0, seed1]) }
    }
    fn snapshot(&self) -> [i64; 2] {
        match &self.state {
            RandState::Owned(state) => *state,
            RandState::Shared(state) => *state.lock().unwrap(),
        }
    }
    /// Explicit aliases advance and reseed the same generator. Clone remains
    /// an independent owned copy, as before this shared representation.
    pub fn share(&mut self) -> Self {
        match &self.state {
            RandState::Owned(state) => {
                let state = Arc::new(Mutex::new(*state));
                self.state = RandState::Shared(state.clone());
                Self { state: RandState::Shared(state) }
            }
            RandState::Shared(state) => Self { state: RandState::Shared(state.clone()) },
        }
    }
    fn murmur_hash3(mut x: u64) -> u64 {
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51afd7ed558ccd);
        x ^= x >> 33;
        x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
        x ^ (x >> 33)
    }
    pub fn set_seed(&mut self, seed: i64) {
        let seed0 = Self::murmur_hash3(if seed == 0 { i64::MIN } else { seed } as u64);
        self.set_state(seed0 as i64, Self::murmur_hash3(seed0) as i64);
    }
    pub fn set_state(&mut self, seed0: i64, seed1: i64) {
        match &mut self.state {
            RandState::Owned(state) => *state = [seed0, seed1],
            RandState::Shared(state) => *state.lock().unwrap() = [seed0, seed1],
        }
    }
    pub fn get_state(&self, seed: i32) -> i64 {
        self.snapshot()[if seed == 0 { 0 } else { 1 }]
    }
    pub fn next_long(&mut self) -> i64 {
        fn next(state: &mut [i64; 2]) -> i64 {
            let mut s1 = state[0] as u64;
            let s0 = state[1] as u64;
            state[0] = s0 as i64;
            s1 ^= s1 << 23;
            state[1] = (s1 ^ s0 ^ (s1 >> 17) ^ (s0 >> 26)) as i64;
            state[1].wrapping_add(s0 as i64)
        }
        match &mut self.state {
            RandState::Owned(state) => next(state),
            RandState::Shared(state) => next(&mut state.lock().unwrap()),
        }
    }
    pub fn next_bits(&mut self, bits: u32) -> i32 {
        (self.next_long() & (1i64.wrapping_shl(bits).wrapping_sub(1))) as i32
    }
    pub fn next_int(&mut self) -> i32 {
        self.next_long() as i32
    }
    pub fn next_int_bound(&mut self, n: i32) -> i32 {
        self.next_long_bound(n as i64) as i32
    }
    pub fn next_long_bound(&mut self, n: i64) -> i64 {
        assert!(n > 0, "n must be positive");
        loop {
            let bits = ((self.next_long() as u64) >> 1) as i64;
            let value = bits % n;
            if bits.wrapping_sub(value).wrapping_add(n - 1) >= 0 {
                return value;
            }
        }
    }
    pub fn next_double(&mut self) -> f64 {
        ((self.next_long() as u64) >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
    pub fn next_float(&mut self) -> f32 {
        (((self.next_long() as u64) >> 40) as f64 * (1.0 / (1u64 << 24) as f64)) as f32
    }
    pub fn next_boolean(&mut self) -> bool {
        self.next_long() & 1 != 0
    }
    pub fn next_bytes(&mut self, bytes: &mut [u8]) {
        let mut i = bytes.len();
        while i != 0 {
            let n = i.min(8);
            let mut bits = self.next_long();
            for _ in 0..n {
                i -= 1;
                bytes[i] = bits as u8;
                bits >>= 8;
            }
        }
    }
    pub fn chance(&mut self, chance: f64) -> bool {
        self.next_double() < chance
    }
    pub fn range(&mut self, amount: f32) -> f32 {
        self.next_float() * amount * 2.0 - amount
    }
    pub fn range_int(&mut self, amount: i32) -> i32 {
        self.next_int_bound(amount.wrapping_mul(2).wrapping_add(1)) - amount
    }
    pub fn random_max(&mut self, max: f32) -> f32 {
        self.next_float() * max
    }
    pub fn random(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_float()
    }
    pub fn random_int_max(&mut self, max: i32) -> i32 {
        self.next_int_bound(max.wrapping_add(1))
    }
    pub fn random_int(&mut self, min: i32, max: i32) -> i32 {
        if min >= max {
            min
        } else {
            min.wrapping_add(self.next_int_bound(max.wrapping_sub(min).wrapping_add(1)))
        }
    }
}
