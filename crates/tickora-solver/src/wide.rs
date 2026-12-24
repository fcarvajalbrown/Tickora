use std::ops::{Shl, Shr};

const SQRT_CHORD: [u32; 193] = [
    1073741824, 1082097917, 1090389976, 1098619451, 1106787738, 1114896182, 1122946078, 1130938678,
    1138875187, 1146756770, 1154584552, 1162359620, 1170083025, 1177755783, 1185378877, 1192953260,
    1200479854, 1207959552, 1215393219, 1222781696, 1230125796, 1237426310, 1244684004, 1251899624,
    1259073893, 1266207513, 1273301168, 1280355522, 1287371221, 1294348894, 1301289153, 1308192592,
    1315059792, 1321891317, 1328687718, 1335449531, 1342177280, 1348871472, 1355532606, 1362161167,
    1368757628, 1375322450, 1381856085, 1388358973, 1394831545, 1401274219, 1407687407, 1414071509,
    1420426919, 1426754019, 1433053184, 1439324782, 1445569170, 1451786701, 1457977717, 1464142555,
    1470281544, 1476395008, 1482483260, 1488546612, 1494585365, 1500599817, 1506590260, 1512556977,
    1518500249, 1524420351, 1530317550, 1536192111, 1542044293, 1547874349, 1553682528, 1559469075,
    1565234230, 1570978228, 1576701301, 1582403675, 1588085574, 1593747216, 1599388817, 1605010587,
    1610612736, 1616195465, 1621758977, 1627303469, 1632829133, 1638336161, 1643824740, 1649295053,
    1654747283, 1660181608, 1665598201, 1670997237, 1676378885, 1681743311, 1687090680, 1692421154,
    1697734891, 1703032049, 1708312781, 1713577239, 1718825574, 1724057932, 1729274458, 1734475295,
    1739660584, 1744830464, 1749985070, 1755124538, 1760249000, 1765358587, 1770453427, 1775533649,
    1780599375, 1785650731, 1790687838, 1795710815, 1800719781, 1805714852, 1810696144, 1815663770,
    1820617841, 1825558469, 1830485761, 1835399825, 1840300768, 1845188694, 1850063706, 1854925905,
    1859775393, 1864612268, 1869436629, 1874248571, 1879048192, 1883835583, 1888610839, 1893374052,
    1898125312, 1902864708, 1907592330, 1912308264, 1917012596, 1921705413, 1926386797, 1931056832,
    1935715601, 1940363184, 1944999662, 1949625114, 1954239617, 1958843251, 1963436090, 1968018211,
    1972589688, 1977150595, 1981701005, 1986240990, 1990770622, 1995289971, 1999799107, 2004298098,
    2008787013, 2013265920, 2017734884, 2022193972, 2026643249, 2031082779, 2035512627, 2039932855,
    2044343526, 2048744701, 2053136442, 2057518809, 2061891861, 2066255658, 2070610259, 2074955720,
    2079292101, 2083619456, 2087937843, 2092247317, 2096547933, 2100839745, 2105122807, 2109397172,
    2113662894, 2117920024, 2122168614, 2126408715, 2130640378, 2134863654, 2139078591, 2143285239,
    2147483648,
];

pub fn div_i128(a: i128, b: i128) -> i128 {
    let quotient = div_u128(a.unsigned_abs(), b.unsigned_abs()) as i128;
    if (a < 0) != (b < 0) {
        quotient.wrapping_neg()
    } else {
        quotient
    }
}

fn div_u128(a: u128, b: u128) -> u128 {
    if (a | b) >> 64 == 0 {
        (a as u64 / b as u64) as u128
    } else {
        a / b
    }
}

fn isqrt_normalized_u64(x: u64) -> u64 {
    let segment = ((x >> 56) - 64) as usize;
    let along = (x >> 32) & 0xFFFFFF;
    let below = SQRT_CHORD[segment] as u64;
    let above = SQRT_CHORD[segment + 1] as u64;
    let guess = (below + (((above - below) * along) >> 24)) << 1;
    let root = ((guess + x / guess) >> 1).min(0xFFFFFFFF);
    root - (root * root > x) as u64
}

pub fn isqrt_u128(value: u128) -> u64 {
    let high = (value >> 64) as u64;
    let low = value as u64;
    if high == 0 {
        if low == 0 {
            return 0;
        }
        let shift = low.leading_zeros() & !1;
        return isqrt_normalized_u64(low << shift) >> (shift >> 1);
    }
    let shift = high.leading_zeros() & !1;
    let normalized = value << shift;
    let high = (normalized >> 64) as u64;
    let low = normalized as u64;
    let upper = isqrt_normalized_u64(high);
    let remainder = high - upper * upper;
    let lower = (((remainder << 31) | (low >> 33)) / upper).min(0xFFFFFFFF);
    let root = (upper << 32) + lower;
    let root = root - (root as u128 * root as u128 > normalized) as u64;
    root >> (shift >> 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct U256 {
    pub high: u128,
    pub low: u128,
}

impl U256 {
    pub const ZERO: U256 = U256 { high: 0, low: 0 };

    pub const fn from_u128(low: u128) -> U256 {
        U256 { high: 0, low }
    }

    pub fn from_i128(value: i128) -> U256 {
        U256 {
            high: if value < 0 { u128::MAX } else { 0 },
            low: value as u128,
        }
    }

    pub fn is_zero(self) -> bool {
        self == U256::ZERO
    }

    pub fn is_negative(self) -> bool {
        self.high >> 127 == 1
    }

    pub fn wrapping_add(self, other: U256) -> U256 {
        let (low, carry) = self.low.overflowing_add(other.low);
        U256 {
            high: self
                .high
                .wrapping_add(other.high)
                .wrapping_add(carry as u128),
            low,
        }
    }

    pub fn wrapping_sub(self, other: U256) -> U256 {
        let (low, borrow) = self.low.overflowing_sub(other.low);
        U256 {
            high: self
                .high
                .wrapping_sub(other.high)
                .wrapping_sub(borrow as u128),
            low,
        }
    }

    pub fn wrapping_neg(self) -> U256 {
        U256::ZERO.wrapping_sub(self)
    }

    pub fn signed_abs(self) -> U256 {
        if self.is_negative() {
            self.wrapping_neg()
        } else {
            self
        }
    }

    pub fn mul_u128_by_u64(a: u128, b: u64) -> U256 {
        let low = (a as u64) as u128 * b as u128;
        let high = (a >> 64) * b as u128;
        U256 {
            high: high >> 64,
            low: high << 64,
        }
        .wrapping_add(U256::from_u128(low))
    }

    pub fn mul_i128_by_i64(a: i128, b: i64) -> U256 {
        let product = U256::mul_u128_by_u64(a.unsigned_abs(), b.unsigned_abs());
        if (a < 0) != (b < 0) {
            product.wrapping_neg()
        } else {
            product
        }
    }

    pub fn mul_i128(a: i128, b: i128) -> U256 {
        let (left, right) = (a.unsigned_abs(), b.unsigned_abs());
        let low = U256::mul_u128_by_u64(left, right as u64);
        let high = U256::mul_u128_by_u64(left, (right >> 64) as u64);
        let product = low.wrapping_add(high << 64);
        if (a < 0) != (b < 0) {
            product.wrapping_neg()
        } else {
            product
        }
    }

    pub fn div_rem(self, divisor: U256) -> (U256, U256) {
        let dividend_limbs = self.limbs();
        let divisor_limbs = divisor.limbs();
        let divisor_length = used_limbs(&divisor_limbs);
        let dividend_length = used_limbs(&dividend_limbs);
        if divisor_length == 0 {
            return (U256::ZERO, U256::ZERO);
        }
        if dividend_length < divisor_length {
            return (U256::ZERO, self);
        }
        if divisor_length == 1 {
            return div_rem_by_limb(&dividend_limbs, divisor_limbs[0]);
        }
        div_rem_long(
            &dividend_limbs,
            dividend_length,
            &divisor_limbs,
            divisor_length,
        )
    }

    fn limbs(self) -> [u64; 4] {
        [
            self.low as u64,
            (self.low >> 64) as u64,
            self.high as u64,
            (self.high >> 64) as u64,
        ]
    }

    fn from_limbs(limbs: [u64; 4]) -> U256 {
        U256 {
            high: join(limbs[3], limbs[2]),
            low: join(limbs[1], limbs[0]),
        }
    }
}

impl Shl<u32> for U256 {
    type Output = U256;
    fn shl(self, shift: u32) -> U256 {
        match shift {
            0 => self,
            1..=127 => U256 {
                high: (self.high << shift) | (self.low >> (128 - shift)),
                low: self.low << shift,
            },
            128..=255 => U256 {
                high: self.low << (shift - 128),
                low: 0,
            },
            _ => U256::ZERO,
        }
    }
}

impl Shr<u32> for U256 {
    type Output = U256;
    fn shr(self, shift: u32) -> U256 {
        match shift {
            0 => self,
            1..=127 => U256 {
                high: self.high >> shift,
                low: (self.low >> shift) | (self.high << (128 - shift)),
            },
            128..=255 => U256 {
                high: 0,
                low: self.high >> (shift - 128),
            },
            _ => U256::ZERO,
        }
    }
}

fn join(high: u64, low: u64) -> u128 {
    (high as u128) << 64 | low as u128
}

fn used_limbs(limbs: &[u64; 4]) -> usize {
    limbs
        .iter()
        .rposition(|&limb| limb != 0)
        .map_or(0, |index| index + 1)
}

fn div_rem_by_limb(dividend: &[u64; 4], divisor: u64) -> (U256, U256) {
    let mut quotient = [0; 4];
    let mut rest = 0;
    for index in (0..4).rev() {
        let numerator = join(rest, dividend[index]);
        let digit = div_u128(numerator, divisor as u128) as u64;
        quotient[index] = digit;
        rest = (numerator as u64).wrapping_sub(digit.wrapping_mul(divisor));
    }
    (U256::from_limbs(quotient), U256::from_u128(rest as u128))
}

fn div_rem_long(
    dividend: &[u64; 4],
    dividend_length: usize,
    divisor: &[u64; 4],
    divisor_length: usize,
) -> (U256, U256) {
    let shift = divisor[divisor_length - 1].leading_zeros();
    let scaled_divisor = (U256::from_limbs(*divisor) << shift).limbs();
    let mut rest = [0; 5];
    rest[..4].copy_from_slice(&(U256::from_limbs(*dividend) << shift).limbs());
    rest[dividend_length] = (join(0, dividend[dividend_length - 1]) << shift >> 64) as u64;

    let mut quotient = [0; 4];
    let top = scaled_divisor[divisor_length - 1];
    let next = scaled_divisor[divisor_length - 2];
    for position in (0..=dividend_length - divisor_length).rev() {
        let window = &mut rest[position..=position + divisor_length];
        let mut digit = estimate_digit(window, top, next);
        if subtract_multiple(window, &scaled_divisor[..divisor_length], digit) {
            digit -= 1;
            add_back(window, &scaled_divisor[..divisor_length]);
        }
        quotient[position] = digit;
    }

    let remainder = U256::from_limbs([rest[0], rest[1], rest[2], rest[3]]) >> shift;
    (U256::from_limbs(quotient), remainder)
}

fn estimate_digit(window: &[u64], top: u64, next: u64) -> u64 {
    let last = window.len() - 1;
    let numerator = join(window[last], window[last - 1]);
    let mut digit = if window[last] >= top {
        u64::MAX
    } else {
        div_u128(numerator, top as u128) as u64
    };
    let mut rest = numerator - digit as u128 * top as u128;
    while rest >> 64 == 0 && digit as u128 * next as u128 > join(rest as u64, window[last - 2]) {
        digit -= 1;
        rest += top as u128;
    }
    digit
}

fn subtract_multiple(window: &mut [u64], divisor: &[u64], digit: u64) -> bool {
    let mut carry = 0;
    let mut borrow = false;
    for (limb, &part) in window.iter_mut().zip(divisor.iter().chain(&[0])) {
        let product = digit as u128 * part as u128 + carry as u128;
        carry = (product >> 64) as u64;
        let (partial, first) = limb.overflowing_sub(product as u64);
        let (result, second) = partial.overflowing_sub(borrow as u64);
        *limb = result;
        borrow = first || second;
    }
    borrow
}

fn add_back(window: &mut [u64], divisor: &[u64]) {
    let mut carry = 0;
    for (limb, &part) in window.iter_mut().zip(divisor.iter().chain(&[0])) {
        let sum = *limb as u128 + part as u128 + carry as u128;
        *limb = sum as u64;
        carry = (sum >> 64) as u64;
    }
}

pub fn cofactor_i128(a: i64, b: i64, c: i64, d: i64) -> i128 {
    a as i128 * b as i128 - c as i128 * d as i128
}

pub fn in_range_i128(value: i128, limit: i128) -> bool {
    -limit < value && value < limit
}

pub fn div_shifted(numerator: i128, shift: u32, denominator: i128) -> i64 {
    let quotient = div_i128(numerator << shift, denominator);
    quotient.clamp(-(i64::MAX as i128), i64::MAX as i128) as i64
}

pub fn div_shifted_256(numerator: U256, shift: u32, denominator: U256) -> i64 {
    let negative = numerator.is_negative() != denominator.is_negative();
    let (quotient, _) = (numerator.signed_abs() << shift).div_rem(denominator.signed_abs());
    let magnitude = if quotient.high != 0 || quotient.low > i64::MAX as u128 {
        i64::MAX
    } else {
        quotient.low as i64
    };
    if negative { -magnitude } else { magnitude }
}

pub fn div_shifted_wide(numerator: i128, shift: u32, denominator: U256) -> i64 {
    div_shifted_256(U256::from_i128(numerator), shift, denominator)
}
