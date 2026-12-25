pub const RAPID_SECRET: [u64; 8] = [
    0x2d358dccaa6c78a5,
    0x8bb84b93962eacc9,
    0x4b33a62ed433d4a3,
    0x4d5a2da51de1aa47,
    0xa0761d6478bd642f,
    0xe7037ed1a0b428db,
    0x90ed1765281c388c,
    0xaaaaaaaaaaaaaaaa,
];

#[inline]
fn rapid_mum(a: &mut u64, b: &mut u64) {
    let r = (*a as u128) * (*b as u128);
    *a = r as u64;
    *b = (r >> 64) as u64;
}

#[inline]
fn rapid_mix(a: u64, b: u64) -> u64 {
    let mut a = a;
    let mut b = b;
    rapid_mum(&mut a, &mut b);
    a ^ b
}

#[inline]
fn rapid_read64(p: &[u8]) -> u64 {
    u64::from_le_bytes(p[0..8].try_into().unwrap())
}

#[inline]
fn rapid_read32(p: &[u8]) -> u64 {
    u32::from_le_bytes(p[0..4].try_into().unwrap()) as u64
}

pub fn rapidhash_internal(key: &[u8], seed: u64, secret: &[u64; 8]) -> u64 {
    let p = key;
    let len = key.len();
    let mut seed = seed ^ rapid_mix(seed ^ secret[2], secret[1]);
    let mut a: u64 = 0;
    let mut b: u64 = 0;
    let mut i = len;

    let mut pos = 0usize;

    if len <= 16 {
        if len >= 4 {
            seed ^= len as u64;
            if len >= 8 {
                a = rapid_read64(p);
                b = rapid_read64(&p[len - 8..]);
            } else {
                a = rapid_read32(p);
                b = rapid_read32(&p[len - 4..]);
            }
        } else if len > 0 {
            a = ((p[0] as u64) << 45) | p[len - 1] as u64;
            b = p[len >> 1] as u64;
        }
    } else {
        if len > 112 {
            let mut see1 = seed;
            let mut see2 = seed;
            let mut see3 = seed;
            let mut see4 = seed;
            let mut see5 = seed;
            let mut see6 = seed;

            loop {
                seed = rapid_mix(
                    rapid_read64(&p[pos..]) ^ secret[0],
                    rapid_read64(&p[pos + 8..]) ^ seed,
                );
                see1 = rapid_mix(
                    rapid_read64(&p[pos + 16..]) ^ secret[1],
                    rapid_read64(&p[pos + 24..]) ^ see1,
                );
                see2 = rapid_mix(
                    rapid_read64(&p[pos + 32..]) ^ secret[2],
                    rapid_read64(&p[pos + 40..]) ^ see2,
                );
                see3 = rapid_mix(
                    rapid_read64(&p[pos + 48..]) ^ secret[3],
                    rapid_read64(&p[pos + 56..]) ^ see3,
                );
                see4 = rapid_mix(
                    rapid_read64(&p[pos + 64..]) ^ secret[4],
                    rapid_read64(&p[pos + 72..]) ^ see4,
                );
                see5 = rapid_mix(
                    rapid_read64(&p[pos + 80..]) ^ secret[5],
                    rapid_read64(&p[pos + 88..]) ^ see5,
                );
                see6 = rapid_mix(
                    rapid_read64(&p[pos + 96..]) ^ secret[6],
                    rapid_read64(&p[pos + 104..]) ^ see6,
                );
                pos += 112;
                i -= 112;

                if i <= 112 {
                    break;
                }
            }

            seed ^= see1;
            see2 ^= see3;
            see4 ^= see5;
            seed ^= see6;
            see2 ^= see4;
            seed ^= see2;
        }

        if i > 16 {
            seed = rapid_mix(
                rapid_read64(&p[pos..]) ^ secret[2],
                rapid_read64(&p[pos + 8..]) ^ seed,
            );
            if i > 32 {
                seed = rapid_mix(
                    rapid_read64(&p[pos + 16..]) ^ secret[2],
                    rapid_read64(&p[pos + 24..]) ^ seed,
                );
                if i > 48 {
                    seed = rapid_mix(
                        rapid_read64(&p[pos + 32..]) ^ secret[1],
                        rapid_read64(&p[pos + 40..]) ^ seed,
                    );
                    if i > 64 {
                        seed = rapid_mix(
                            rapid_read64(&p[pos + 48..]) ^ secret[1],
                            rapid_read64(&p[pos + 56..]) ^ seed,
                        );
                        if i > 80 {
                            seed = rapid_mix(
                                rapid_read64(&p[pos + 64..]) ^ secret[2],
                                rapid_read64(&p[pos + 72..]) ^ seed,
                            );
                            if i > 96 {
                                seed = rapid_mix(
                                    rapid_read64(&p[pos + 80..]) ^ secret[1],
                                    rapid_read64(&p[pos + 88..]) ^ seed,
                                );
                            }
                        }
                    }
                }
            }
        }

        a = rapid_read64(&p[pos + i - 16..]) ^ i as u64;
        b = rapid_read64(&p[pos + i - 8..]);
    }

    a ^= secret[1];
    b ^= seed;
    rapid_mum(&mut a, &mut b);
    rapid_mix(a ^ secret[7], b ^ secret[1] ^ i as u64)
}

pub fn rapidhash_with_seed(key: &[u8], seed: u64) -> u64 {
    rapidhash_internal(key, seed, &RAPID_SECRET)
}

pub fn rapidhash(key: &[u8]) -> u64 {
    rapidhash_with_seed(key, 0)
}
