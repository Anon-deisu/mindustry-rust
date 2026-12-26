/*
 * Copyright (c) 2013, 2020, Oracle and/or its affiliates. All rights reserved.
 * DO NOT ALTER OR REMOVE COPYRIGHT NOTICES OR THIS FILE HEADER.
 *
 * This code is free software; you can redistribute it and/or modify it
 * under the terms of the GNU General Public License version 2 only, as
 * published by the Free Software Foundation.  Oracle designates this
 * particular file as subject to the "Classpath" exception as provided
 * by Oracle in the LICENSE file that accompanied this code.
 *
 * This code is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
 * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License
 * version 2 for more details (a copy is included in the LICENSE file that
 * accompanied this code).
 *
 * You should have received a copy of the GNU General Public License version
 * 2 along with this work; if not, write to the Free Software Foundation,
 * Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301 USA.
 *
 * Please contact Oracle, 500 Oracle Parkway, Redwood Shores, CA 94065 USA
 * or visit www.oracle.com if you need additional information or have any
 * questions.
 */
// SPDX-License-Identifier: GPL-2.0-only WITH Classpath-exception-2.0
// License: docs/licenses/OPENJDK17-LICENSE
// Source: OpenJDK17/src/java.base/share/classes/jdk/internal/math/FDBigInteger.java
// Baseline: OpenJDK 17 GA, jdk-17+35, dfacda488bfbe2e11e8d607a6d08527710286982.
// This baseline is selected by this port, not pinned by Mindustry upstream.
// Scope: the exact integer operations used by FloatingDecimal's binary-to-ASCII
// conversion. Rust ownership replaces Java's mutable/immutable instance flag;
// Vec length replaces nWords, while offset keeps the source's zero-word padding.

use std::sync::OnceLock;

pub(crate) const SMALL_5_POW: [u32; 14] = [
    1, 5, 25, 125, 625, 3125, 15625, 78125, 390625, 1953125, 9765625, 48828125, 244140625,
    1220703125,
];

pub(crate) const LONG_5_POW: [u64; 27] = [
    1,
    5,
    25,
    125,
    625,
    3125,
    15625,
    78125,
    390625,
    1953125,
    9765625,
    48828125,
    244140625,
    1220703125,
    6103515625,
    30517578125,
    152587890625,
    762939453125,
    3814697265625,
    19073486328125,
    95367431640625,
    476837158203125,
    2384185791015625,
    11920928955078125,
    59604644775390625,
    298023223876953125,
    1490116119384765625,
];

const MAX_FIVE_POW: usize = 340;
static POW_5_CACHE: OnceLock<Vec<FDBigInteger>> = OnceLock::new();

/// Nonnegative base-2^32 integer used by the Java 17 decimal digit generator.
#[derive(Clone, Debug)]
pub(crate) struct FDBigInteger {
    data: Vec<u32>,
    offset: usize,
}

impl FDBigInteger {
    fn new(data: Vec<u32>, offset: usize) -> Self {
        let mut result = Self { data, offset };
        result.trim_leading_zeros();
        result
    }

    /// FDBigInteger.valueOfPow52: 5^p5 * 2^p2.
    pub(crate) fn value_of_pow52(p5: usize, p2: usize) -> Self {
        if p5 == 0 {
            return Self::new(vec![1 << (p2 & 31)], p2 >> 5);
        }
        if p2 == 0 {
            return Self::big5pow(p5);
        }
        if p5 < SMALL_5_POW.len() {
            let pow5 = SMALL_5_POW[p5];
            let bitcount = p2 & 31;
            return if bitcount == 0 {
                Self::new(vec![pow5], p2 >> 5)
            } else {
                Self::new(vec![pow5 << bitcount, pow5 >> (32 - bitcount)], p2 >> 5)
            };
        }
        let mut result = Self::big5pow(p5);
        result.left_shift(p2);
        result
    }

    /// FDBigInteger.valueOfMulPow52: value * 5^p5 * 2^p2.
    pub(crate) fn value_of_mul_pow52(value: u64, p5: usize, p2: usize) -> Self {
        let mut result = Self::new(vec![value as u32, (value >> 32) as u32], 0);
        if p5 != 0 {
            result = if p5 < SMALL_5_POW.len() {
                result.mult(SMALL_5_POW[p5])
            } else {
                Self::big5pow(p5).mult_big(&result)
            };
        }
        result.left_shift(p2);
        result
    }

    fn trim_leading_zeros(&mut self) {
        while self.data.last() == Some(&0) {
            self.data.pop();
        }
        if self.data.is_empty() {
            self.offset = 0;
        }
    }

    /// Shift that places the highest set bit at bit 27 of the highest word.
    pub(crate) fn get_normalization_bias(&self) -> usize {
        assert!(!self.data.is_empty(), "Zero value cannot be normalized");
        let zeros = self.data[self.data.len() - 1].leading_zeros() as usize;
        if zeros < 4 { 28 + zeros } else { zeros - 4 }
    }

    pub(crate) fn left_shift(&mut self, shift: usize) {
        if shift == 0 || self.data.is_empty() {
            return;
        }
        let bitcount = shift & 31;
        if bitcount != 0 {
            let anticount = 32 - bitcount;
            if self.data[0] << bitcount == 0 {
                let mut prev = self.data[0];
                for i in 0..self.data.len() - 1 {
                    let mut value = prev >> anticount;
                    prev = self.data[i + 1];
                    value |= prev << bitcount;
                    self.data[i] = value;
                }
                let last = self.data.len() - 1;
                self.data[last] = prev >> anticount;
                if self.data[last] == 0 {
                    self.data.pop();
                }
                self.offset += 1;
            } else {
                let mut carry = 0;
                for word in &mut self.data {
                    let prev = *word;
                    *word = (prev << bitcount) | carry;
                    carry = prev >> anticount;
                }
                if carry != 0 {
                    self.data.push(carry);
                }
            }
        }
        self.offset += shift >> 5;
    }

    fn size(&self) -> usize {
        self.data.len() + self.offset
    }

    /// Return floor(self / divisor), then replace self by 10 * (self % divisor).
    /// The digit generator supplies a normalized divisor and a quotient < 10.
    pub(crate) fn quo_rem_iteration(&mut self, divisor: &Self) -> u32 {
        let th_size = self.size();
        let s_size = divisor.size();
        if th_size < s_size {
            self.mult_by_10();
            return 0;
        }
        assert_eq!(th_size, s_size, "disparate values");
        let mut q =
            self.data[self.data.len() - 1] as u64 / divisor.data[divisor.data.len() - 1] as u64;
        let diff = self.mult_diff_me(q, divisor);
        if diff != 0 {
            let mut sum = 0_u64;
            let t_start = divisor.offset - self.offset;
            while sum == 0 {
                for (s_index, t_index) in (t_start..self.data.len()).enumerate() {
                    sum += self.data[t_index] as u64 + divisor.data[s_index] as u64;
                    self.data[t_index] = sum as u32;
                    sum >>= 32;
                }
                q -= 1;
            }
        }
        self.mult_by_10();
        q as u32
    }

    /// Subtract q * divisor; return the signed borrow beyond the highest word.
    fn mult_diff_me(&mut self, q: u64, divisor: &Self) -> i64 {
        let mut diff = 0_i64;
        if q != 0 {
            if divisor.offset >= self.offset {
                let delta_size = divisor.offset - self.offset;
                for (s_index, &word) in divisor.data.iter().enumerate() {
                    let t_index = delta_size + s_index;
                    diff += self.data[t_index] as i64 - (q * word as u64) as i64;
                    self.data[t_index] = diff as u32;
                    diff >>= 32;
                }
            } else {
                let delta_size = self.offset - divisor.offset;
                let mut result = vec![0; self.data.len() + delta_size];
                let mut s_index = 0;
                while s_index < delta_size && s_index < divisor.data.len() {
                    diff -= (q * divisor.data[s_index] as u64) as i64;
                    result[s_index] = diff as u32;
                    diff >>= 32;
                    s_index += 1;
                }
                for t_index in 0..divisor.data.len() - s_index {
                    let r_index = s_index + t_index;
                    diff += self.data[t_index] as i64 - (q * divisor.data[r_index] as u64) as i64;
                    result[r_index] = diff as u32;
                    diff >>= 32;
                }
                self.offset -= delta_size;
                self.data = result;
            }
        }
        diff
    }

    pub(crate) fn mult_by_10(&mut self) {
        let mut carry = 0_u64;
        for word in &mut self.data {
            let product = *word as u64 * 10 + carry;
            *word = product as u32;
            carry = product >> 32;
        }
        if carry != 0 {
            self.data.push(carry as u32);
        } else {
            self.trim_leading_zeros();
        }
    }

    pub(crate) fn cmp(&self, other: &Self) -> i32 {
        if self.size() > other.size() {
            return 1;
        }
        if self.size() < other.size() {
            return -1;
        }
        let mut a_len = self.data.len();
        let mut b_len = other.data.len();
        while a_len > 0 && b_len > 0 {
            a_len -= 1;
            b_len -= 1;
            let a = self.data[a_len];
            let b = other.data[b_len];
            if a != b {
                return if a < b { -1 } else { 1 };
            }
        }
        if self.data[..a_len].iter().any(|&word| word != 0) {
            return 1;
        }
        if other.data[..b_len].iter().any(|&word| word != 0) {
            return -1;
        }
        0
    }

    /// Compare self with x + y, retaining the source's leading-word shortcuts.
    pub(crate) fn add_and_cmp(&self, x: &Self, y: &Self) -> i32 {
        let (big, small) = if x.size() >= y.size() { (x, y) } else { (y, x) };
        let b_size = big.size();
        let s_size = small.size();
        let th_size = self.size();
        if b_size == 0 {
            return if th_size == 0 { 0 } else { 1 };
        }
        if s_size == 0 {
            return self.cmp(big);
        }
        if b_size > th_size {
            return -1;
        }
        if b_size + 1 < th_size {
            return 1;
        }
        let mut top = big.data[big.data.len() - 1] as u64;
        if s_size == b_size {
            top += small.data[small.data.len() - 1] as u64;
        }
        if top >> 32 == 0 {
            if (top + 1) >> 32 == 0 {
                if b_size < th_size {
                    return 1;
                }
                let value = self.data[self.data.len() - 1] as u64;
                if value < top {
                    return -1;
                }
                if value > top + 1 {
                    return 1;
                }
            }
        } else {
            if b_size + 1 > th_size {
                return -1;
            }
            top >>= 32;
            let value = self.data[self.data.len() - 1] as u64;
            if value < top {
                return -1;
            }
            if value > top + 1 {
                return 1;
            }
        }
        self.cmp(&big.add(small))
    }

    fn mult(&self, value: u32) -> Self {
        if self.data.is_empty() {
            return self.clone();
        }
        let mut result = Vec::with_capacity(self.data.len() + 1);
        let mut carry = 0_u64;
        for &word in &self.data {
            let product = word as u64 * value as u64 + carry;
            result.push(product as u32);
            carry = product >> 32;
        }
        result.push(carry as u32);
        Self::new(result, self.offset)
    }

    fn mult_big(&self, other: &Self) -> Self {
        if self.data.is_empty() {
            return self.clone();
        }
        if self.size() == 1 {
            return other.mult(self.data[0]);
        }
        if other.data.is_empty() {
            return other.clone();
        }
        if other.size() == 1 {
            return self.mult(other.data[0]);
        }
        let mut result = vec![0_u32; self.data.len() + other.data.len()];
        for (i, &a) in self.data.iter().enumerate() {
            let mut carry = 0_u64;
            for (j, &b) in other.data.iter().enumerate() {
                let product = a as u64 * b as u64 + result[i + j] as u64 + carry;
                result[i + j] = product as u32;
                carry = product >> 32;
            }
            result[i + other.data.len()] = carry as u32;
        }
        Self::new(result, self.offset + other.offset)
    }

    fn add(&self, other: &Self) -> Self {
        let (big, small) = if self.size() >= other.size() {
            (self, other)
        } else {
            (other, self)
        };
        let mut result = Vec::with_capacity(big.size() + 1);
        let mut carry = 0_u64;
        for i in 0..small.size() {
            carry += if i < big.offset {
                0
            } else {
                big.data[i - big.offset] as u64
            };
            carry += if i < small.offset {
                0
            } else {
                small.data[i - small.offset] as u64
            };
            result.push(carry as u32);
            carry >>= 32;
        }
        for i in small.size()..big.size() {
            carry += if i < big.offset {
                0
            } else {
                big.data[i - big.offset] as u64
            };
            result.push(carry as u32);
            carry >>= 32;
        }
        result.push(carry as u32);
        Self::new(result, 0)
    }

    fn big5pow(power: usize) -> Self {
        if power < MAX_FIVE_POW {
            let cache = POW_5_CACHE.get_or_init(|| {
                let mut cache = Vec::with_capacity(MAX_FIVE_POW);
                for value in SMALL_5_POW {
                    cache.push(Self::new(vec![value], 0));
                }
                for i in SMALL_5_POW.len()..MAX_FIVE_POW {
                    cache.push(cache[i - 1].mult(5));
                }
                cache
            });
            return cache[power].clone();
        }
        let q = power >> 1;
        let r = power - q;
        let big_q = Self::big5pow(q);
        if r < SMALL_5_POW.len() {
            big_q.mult(SMALL_5_POW[r])
        } else {
            big_q.mult_big(&Self::big5pow(r))
        }
    }
}
