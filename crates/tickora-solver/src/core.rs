use crate::rapidhash::rapidhash;

pub const NULL_INDEX: i32 = -1;

pub const SECRET_COOKIE: i32 = 1152023;

const _: () = assert!(
    crate::constants::MAX_MANIFOLD_POINTS >= 4,
    "MAX_MANIFOLD_POINTS must be at least 4"
);

pub fn get_max_manifold_points() -> i32 {
    crate::constants::MAX_MANIFOLD_POINTS as i32
}

pub fn ctz32(block: u32) -> u32 {
    block.trailing_zeros()
}

pub fn clz32(value: u32) -> u32 {
    value.leading_zeros()
}

pub fn ctz64(block: u64) -> u32 {
    block.trailing_zeros()
}

pub fn pop_count64(block: u64) -> i32 {
    block.count_ones() as i32
}

pub fn is_power_of2(x: i32) -> bool {
    (x & (x - 1)) == 0
}

pub fn bounding_power_of2(x: i32) -> i32 {
    if x <= 1 {
        return 1;
    }

    32 - clz32((x as u32) - 1) as i32
}

pub fn round_up_power_of2(x: i32) -> i32 {
    if x <= 1 {
        return 1;
    }

    1 << (32 - clz32((x as u32) - 1))
}

pub fn lower_power_of_2_exponent(x: i32) -> i32 {
    debug_assert!(x > 0);
    let clz = clz32(x as u32) as i32;

    31 - clz
}

pub const HASH_INIT: u32 = 5381;

pub fn hash(hash: u32, data: &[u8]) -> u32 {
    let mut result = hash;
    let mut i = 0;
    let count = data.len();

    while i + 8 <= count {
        let word = u64::from_le_bytes(data[i..i + 8].try_into().unwrap());
        result = result
            .wrapping_shl(5)
            .wrapping_add(result)
            .wrapping_add(word as u32);
        result = result
            .wrapping_shl(5)
            .wrapping_add(result)
            .wrapping_add((word >> 32) as u32);
        i += 8;
    }

    while i < count {
        result = result
            .wrapping_shl(5)
            .wrapping_add(result)
            .wrapping_add(data[i] as u32);
        i += 1;
    }

    result
}

pub fn hash64_non_zero(bytes: &[u8]) -> u64 {
    if bytes.is_empty() {
        return 1;
    }

    let h = rapidhash(bytes);
    if h == 0 { 1 } else { h }
}
