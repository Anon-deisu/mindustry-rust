/*
 * Copyright (c) 1996, 2016, Oracle and/or its affiliates. All rights reserved.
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
// Source: OpenJDK17/src/java.base/share/classes/jdk/internal/math/FloatingDecimal.java
// Baseline: OpenJDK 17 GA, jdk-17+35, dfacda488bfbe2e11e8d607a6d08527710286982.
// This baseline is selected by this port, not pinned by Mindustry upstream.
// Scope: BinaryToASCIIBuffer, dtoa, and both binary-to-ASCII entry points in
// compatible (Double.toString/Float.toString) mode. ASCII-to-binary parsing and
// the noncompatible FormattedFloatingDecimal mode are not part of this module.

use super::fd_big_integer::{FDBigInteger, LONG_5_POW, SMALL_5_POW};

const EXP_SHIFT: i32 = 52;
const FRACT_HOB: u64 = 1 << EXP_SHIFT;
const EXP_ONE: u64 = 1023 << EXP_SHIFT;
const SIGNIF_BIT_MASK: u64 = 0x000f_ffff_ffff_ffff;
const EXP_BIT_MASK: u64 = 0x7ff0_0000_0000_0000;
const SIGN_BIT_MASK: u64 = 0x8000_0000_0000_0000;

const INSIGNIFICANT_DIGITS_NUMBER: [i32; 64] = [
    0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9,
    9, 9, 10, 10, 10, 11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 14, 14, 14, 15, 15, 15, 15, 16, 16,
    16, 17, 17, 17, 18, 18, 18, 19,
];

const N_5_BITS: [i32; 27] = [
    0, 3, 5, 7, 10, 12, 14, 17, 19, 21, 24, 26, 28, 31, 33, 35, 38, 40, 42, 45, 47, 49, 52, 54, 56,
    59, 61,
];

/// The OpenJDK 17 `Double.toString` representation, including signed zero.
pub fn double_to_java_string(value: f64) -> String {
    let bits = value.to_bits();
    let negative = bits & SIGN_BIT_MASK != 0;
    let mut fract_bits = bits & SIGNIF_BIT_MASK;
    let mut bin_exp = ((bits & EXP_BIT_MASK) >> EXP_SHIFT) as i32;
    if bin_exp == 0x7ff {
        return exceptional_image(negative, fract_bits != 0);
    }
    let n_significant_bits;
    if bin_exp == 0 {
        if fract_bits == 0 {
            return if negative { "-0.0" } else { "0.0" }.into();
        }
        let leading_zeros = fract_bits.leading_zeros() as i32;
        let shift = leading_zeros - (63 - EXP_SHIFT);
        fract_bits <<= shift;
        bin_exp = 1 - shift;
        n_significant_bits = 64 - leading_zeros;
    } else {
        fract_bits |= FRACT_HOB;
        n_significant_bits = EXP_SHIFT + 1;
    }
    bin_exp -= 1023;
    let mut buffer = BinaryToAsciiBuffer::new(negative);
    buffer.dtoa(bin_exp, fract_bits, n_significant_bits);
    buffer.to_java_format_string()
}

/// The OpenJDK 17 `Float.toString` representation, using 24-bit precision.
/// This is not a conversion to double followed by `Double.toString`.
pub fn float_to_java_string(value: f32) -> String {
    let bits = value.to_bits();
    let negative = bits & 0x8000_0000 != 0;
    let mut fract_bits = bits & 0x007f_ffff;
    let mut bin_exp = ((bits & 0x7f80_0000) >> 23) as i32;
    if bin_exp == 0xff {
        return exceptional_image(negative, fract_bits != 0);
    }
    let n_significant_bits;
    if bin_exp == 0 {
        if fract_bits == 0 {
            return if negative { "-0.0" } else { "0.0" }.into();
        }
        let leading_zeros = fract_bits.leading_zeros() as i32;
        let shift = leading_zeros - (31 - 23);
        fract_bits <<= shift;
        bin_exp = 1 - shift;
        n_significant_bits = 32 - leading_zeros;
    } else {
        fract_bits |= 1 << 23;
        n_significant_bits = 24;
    }
    bin_exp -= 127;
    let mut buffer = BinaryToAsciiBuffer::new(negative);
    buffer.dtoa(
        bin_exp,
        (fract_bits as u64) << (EXP_SHIFT - 23),
        n_significant_bits,
    );
    buffer.to_java_format_string()
}

/// Double-precision spelling of the source `toJavaFormatString` entry point.
pub fn to_java_format_string(value: f64) -> String {
    double_to_java_string(value)
}

fn exceptional_image(negative: bool, nan: bool) -> String {
    if nan {
        "NaN"
    } else if negative {
        "-Infinity"
    } else {
        "Infinity"
    }
    .into()
}

struct BinaryToAsciiBuffer {
    negative: bool,
    dec_exponent: i32,
    first_digit_index: usize,
    n_digits: usize,
    digits: [u8; 20],
}

impl BinaryToAsciiBuffer {
    fn new(negative: bool) -> Self {
        Self {
            negative,
            dec_exponent: 0,
            first_digit_index: 0,
            n_digits: 0,
            digits: [0; 20],
        }
    }

    fn develop_long_digits(&mut self, mut dec_exponent: i32, mut value: u64, insignificant: i32) {
        if insignificant != 0 {
            let pow10 = LONG_5_POW[insignificant as usize] << insignificant;
            let residue = value % pow10;
            value /= pow10;
            dec_exponent += insignificant;
            if residue >= pow10 >> 1 {
                value += 1;
            }
        }
        // The source has separate int/long loops with the same positive-integer
        // operations. Both are represented by this unsigned loop.
        let mut digit_no = self.digits.len() - 1;
        let mut digit = (value % 10) as u8;
        value /= 10;
        while digit == 0 {
            dec_exponent += 1;
            digit = (value % 10) as u8;
            value /= 10;
        }
        while value != 0 {
            self.digits[digit_no] = digit + b'0';
            digit_no -= 1;
            dec_exponent += 1;
            digit = (value % 10) as u8;
            value /= 10;
        }
        self.digits[digit_no] = digit + b'0';
        self.dec_exponent = dec_exponent + 1;
        self.first_digit_index = digit_no;
        self.n_digits = self.digits.len() - digit_no;
    }

    fn dtoa(&mut self, bin_exp: i32, mut fract_bits: u64, n_significant_bits: i32) {
        let tail_zeros = fract_bits.trailing_zeros() as i32;
        let n_fract_bits = EXP_SHIFT + 1 - tail_zeros;
        let n_tiny_bits = 0.max(n_fract_bits - bin_exp - 1);
        if (-21..=62).contains(&bin_exp)
            && n_tiny_bits < LONG_5_POW.len() as i32
            && n_fract_bits + N_5_BITS[n_tiny_bits as usize] < 64
            && n_tiny_bits == 0
        {
            let insignificant = if bin_exp > n_significant_bits {
                insignificant_digits_for_pow2(bin_exp - n_significant_bits - 1)
            } else {
                0
            };
            if bin_exp >= EXP_SHIFT {
                fract_bits <<= bin_exp - EXP_SHIFT;
            } else {
                fract_bits >>= EXP_SHIFT - bin_exp;
            }
            self.develop_long_digits(0, fract_bits, insignificant);
            return;
        }

        let mut dec_exp = estimate_dec_exp(fract_bits, bin_exp);
        let b5 = 0.max(-dec_exp);
        let mut b2 = b5 + n_tiny_bits + bin_exp;
        let s5 = 0.max(dec_exp);
        let mut s2 = s5 + n_tiny_bits;
        let m5 = b5;
        let mut m2 = b2 - n_significant_bits;

        fract_bits >>= tail_zeros;
        b2 -= n_fract_bits - 1;
        let common2factor = b2.min(s2);
        b2 -= common2factor;
        s2 -= common2factor;
        m2 -= common2factor;
        // Preserve Java 17's symmetric half-ULP rule at exact powers of two.
        if n_fract_bits == 1 {
            m2 -= 1;
        }
        if m2 < 0 {
            b2 -= m2;
            s2 -= m2;
            m2 = 0;
        }

        let b_bits = n_fract_bits + b2 + five_bits(b5);
        let ten_s_bits = s2 + 1 + five_bits(s5 + 1);
        let mut n_digit = 0;
        let (mut low, mut high);
        let low_digit_difference;

        if b_bits < 64 && ten_s_bits < 64 {
            if b_bits < 32 && ten_s_bits < 32 {
                // Signed wrapping is observable in the source's margin tests.
                let mut b = (fract_bits as i32)
                    .wrapping_mul(SMALL_5_POW[b5 as usize] as i32)
                    .wrapping_shl(b2 as u32);
                let s = (SMALL_5_POW[s5 as usize] as i32).wrapping_shl(s2 as u32);
                let mut m = (SMALL_5_POW[m5 as usize] as i32).wrapping_shl(m2 as u32);
                let ten_s = s.wrapping_mul(10);
                let mut q = b / s;
                b = (b % s).wrapping_mul(10);
                m = m.wrapping_mul(10);
                low = b < m;
                high = b.wrapping_add(m) > ten_s;
                if q == 0 && !high {
                    dec_exp -= 1;
                } else {
                    self.digits[n_digit] = b'0' + q as u8;
                    n_digit += 1;
                }
                if dec_exp < -3 || dec_exp >= 8 {
                    high = false;
                    low = false;
                }
                while !low && !high {
                    q = b / s;
                    b = (b % s).wrapping_mul(10);
                    m = m.wrapping_mul(10);
                    if m > 0 {
                        low = b < m;
                        high = b.wrapping_add(m) > ten_s;
                    } else {
                        // Java's m *= 10 overflow is the stopping condition.
                        low = true;
                        high = true;
                    }
                    self.digits[n_digit] = b'0' + q as u8;
                    n_digit += 1;
                }
                low_digit_difference = b.wrapping_shl(1).wrapping_sub(ten_s) as i64;
            } else {
                let mut b = (fract_bits as i64)
                    .wrapping_mul(LONG_5_POW[b5 as usize] as i64)
                    .wrapping_shl(b2 as u32);
                let s = (LONG_5_POW[s5 as usize] as i64).wrapping_shl(s2 as u32);
                let mut m = (LONG_5_POW[m5 as usize] as i64).wrapping_shl(m2 as u32);
                let ten_s = s.wrapping_mul(10);
                let mut q = b / s;
                b = (b % s).wrapping_mul(10);
                m = m.wrapping_mul(10);
                low = b < m;
                high = b.wrapping_add(m) > ten_s;
                if q == 0 && !high {
                    dec_exp -= 1;
                } else {
                    self.digits[n_digit] = b'0' + q as u8;
                    n_digit += 1;
                }
                if dec_exp < -3 || dec_exp >= 8 {
                    high = false;
                    low = false;
                }
                while !low && !high {
                    q = b / s;
                    b = (b % s).wrapping_mul(10);
                    m = m.wrapping_mul(10);
                    if m > 0 {
                        low = b < m;
                        high = b.wrapping_add(m) > ten_s;
                    } else {
                        low = true;
                        high = true;
                    }
                    self.digits[n_digit] = b'0' + q as u8;
                    n_digit += 1;
                }
                low_digit_difference = b.wrapping_shl(1).wrapping_sub(ten_s);
            }
        } else {
            let mut s = FDBigInteger::value_of_pow52(s5 as usize, s2 as usize);
            let shift_bias = s.get_normalization_bias();
            s.left_shift(shift_bias);
            let mut b =
                FDBigInteger::value_of_mul_pow52(fract_bits, b5 as usize, b2 as usize + shift_bias);
            let mut m = FDBigInteger::value_of_pow52(m5 as usize + 1, m2 as usize + shift_bias + 1);
            let ten_s = FDBigInteger::value_of_pow52(s5 as usize + 1, s2 as usize + shift_bias + 1);
            let mut q = b.quo_rem_iteration(&s);
            low = b.cmp(&m) < 0;
            // This is intentionally inclusive, unlike the int/long branches.
            high = ten_s.add_and_cmp(&b, &m) <= 0;
            if q == 0 && !high {
                dec_exp -= 1;
            } else {
                self.digits[n_digit] = b'0' + q as u8;
                n_digit += 1;
            }
            if dec_exp < -3 || dec_exp >= 8 {
                high = false;
                low = false;
            }
            while !low && !high {
                q = b.quo_rem_iteration(&s);
                m.mult_by_10();
                low = b.cmp(&m) < 0;
                high = ten_s.add_and_cmp(&b, &m) <= 0;
                self.digits[n_digit] = b'0' + q as u8;
                n_digit += 1;
            }
            low_digit_difference = if high && low {
                b.left_shift(1);
                b.cmp(&ten_s) as i64
            } else {
                0
            };
        }

        self.dec_exponent = dec_exp + 1;
        self.first_digit_index = 0;
        self.n_digits = n_digit;
        if high
            && (!low
                || low_digit_difference > 0
                || (low_digit_difference == 0 && self.digits[n_digit - 1] & 1 != 0))
        {
            self.roundup();
        }
    }

    fn roundup(&mut self) {
        let mut i = self.first_digit_index + self.n_digits - 1;
        let mut q = self.digits[i];
        if q == b'9' {
            while q == b'9' && i > self.first_digit_index {
                self.digits[i] = b'0';
                i -= 1;
                q = self.digits[i];
            }
            if q == b'9' {
                self.dec_exponent += 1;
                self.digits[self.first_digit_index] = b'1';
                return;
            }
        }
        self.digits[i] = q + 1;
    }

    fn to_java_format_string(&self) -> String {
        let mut result = String::with_capacity(26);
        let digits = &self.digits[self.first_digit_index..self.first_digit_index + self.n_digits];
        if self.negative {
            result.push('-');
        }
        if self.dec_exponent > 0 && self.dec_exponent < 8 {
            let char_length = self.n_digits.min(self.dec_exponent as usize);
            append_digits(&mut result, &digits[..char_length]);
            if char_length < self.dec_exponent as usize {
                for _ in char_length..self.dec_exponent as usize {
                    result.push('0');
                }
                result.push_str(".0");
            } else {
                result.push('.');
                if char_length < self.n_digits {
                    append_digits(&mut result, &digits[char_length..]);
                } else {
                    result.push('0');
                }
            }
        } else if self.dec_exponent <= 0 && self.dec_exponent > -3 {
            result.push_str("0.");
            for _ in 0..-self.dec_exponent {
                result.push('0');
            }
            append_digits(&mut result, digits);
        } else {
            result.push(digits[0] as char);
            result.push('.');
            if self.n_digits > 1 {
                append_digits(&mut result, &digits[1..]);
            } else {
                result.push('0');
            }
            result.push('E');
            let mut exponent = if self.dec_exponent <= 0 {
                result.push('-');
                -self.dec_exponent + 1
            } else {
                self.dec_exponent - 1
            };
            if exponent <= 9 {
                result.push((b'0' + exponent as u8) as char);
            } else if exponent <= 99 {
                result.push((b'0' + (exponent / 10) as u8) as char);
                result.push((b'0' + (exponent % 10) as u8) as char);
            } else {
                result.push((b'0' + (exponent / 100) as u8) as char);
                exponent %= 100;
                result.push((b'0' + (exponent / 10) as u8) as char);
                result.push((b'0' + (exponent % 10) as u8) as char);
            }
        }
        result
    }
}

fn append_digits(target: &mut String, digits: &[u8]) {
    for &digit in digits {
        target.push(digit as char);
    }
}

fn five_bits(power: i32) -> i32 {
    if power < N_5_BITS.len() as i32 {
        N_5_BITS[power as usize]
    } else {
        power * 3
    }
}

fn insignificant_digits_for_pow2(power: i32) -> i32 {
    if power > 1 && power < INSIGNIFICANT_DIGITS_NUMBER.len() as i32 {
        INSIGNIFICANT_DIGITS_NUMBER[power as usize]
    } else {
        0
    }
}

fn estimate_dec_exp(fract_bits: u64, bin_exp: i32) -> i32 {
    let d2 = f64::from_bits(EXP_ONE | (fract_bits & SIGNIF_BIT_MASK));
    let d = (d2 - 1.5) * 0.289529654 + 0.176091259 + bin_exp as f64 * 0.301029995663981;
    let bits = d.to_bits();
    let exponent = ((bits & EXP_BIT_MASK) >> EXP_SHIFT) as i32 - 1023;
    let negative = bits & SIGN_BIT_MASK != 0;
    if (0..52).contains(&exponent) {
        let mask = SIGNIF_BIT_MASK >> exponent;
        let r = (((bits & SIGNIF_BIT_MASK) | FRACT_HOB) >> (EXP_SHIFT - exponent)) as i32;
        if negative {
            if mask & bits == 0 { -r } else { -r - 1 }
        } else {
            r
        }
    } else if exponent < 0 {
        if bits & !SIGN_BIT_MASK == 0 || !negative {
            0
        } else {
            -1
        }
    } else {
        d as i32
    }
}
