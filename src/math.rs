//! Functions that give the same bits on every platform.
//!
//! Addition, multiplication, division, square root and rounding are exact by the IEEE
//! standard. Sine and its family are not, so they are implemented here.

const HALF_PI_HIGH: f64 = 1.570_796_326_734_125_6;
const HALF_PI_LOW: f64 = 6.077_100_506_506_192e-11;

/// The bits of 2 / π, after 64 zeros.
const TWO_OVER_PI: [u64; 21] = [
    0, 0xA2F9_836E_4E44_1529, 0xFC27_57D1_F534_DDC0, 0xDB62_9599_3C43_9041,
    0xFE51_63AB_DEBB_C561, 0xB724_6E3A_424D_D2E0, 0x0649_2EEA_09D1_921C, 0xFE1D_EB1C_B129_A73E,
    0xE882_35F5_2EBB_4484, 0xE99C_7026_B45F_7E41, 0x3991_D639_8353_39F4, 0x9C84_5F8B_BDF9_283B,
    0x1FF8_97FF_DE05_980F, 0xEF2F_118B_5A0A_6D1F, 0x6D36_7ECF_27CB_09B7, 0x4F46_3F66_9E5F_EA2D,
    0x7527_BAC7_EBE5_F17B, 0x3D07_39F7_8A52_92EA, 0x6BFB_5FB1_1F8D_5D08, 0x5603_3046_FC7B_6BAB,
    0xF0CF_BC20_9AF4_361D,
];

/// Splits an angle into quarter turns and a remainder of at most an eighth of a turn.
fn reduce(x: f64) -> (i64, f64) {
    if x.is_finite() && x.abs() >= 1e6 {
        let (quarter, rest) = reduce_large(x.abs());
        return if x < 0.0 { ((-quarter).rem_euclid(4), -rest) } else { (quarter, rest) };
    }
    let quarter = (x * std::f64::consts::FRAC_2_PI + 0.5).floor();
    ((quarter as i64).rem_euclid(4), (x - quarter * HALF_PI_HIGH) - quarter * HALF_PI_LOW)
}

/// The same for large angles, where two numbers for half of π are not precise enough. It only
/// multiplies by the bits of 2 / π that matter: those before them add whole turns.
fn reduce_large(x: f64) -> (i64, f64) {
    let exponent = (x.to_bits() >> 52) as usize;
    let digits = x.to_bits() & ((1 << 52) - 1) | 1 << 52;
    // An angle is its digits times 2 to the power of its exponent - 1075.
    let first = exponent + 62 - 1075;
    let word = |i: usize| {
        let (word, shift) = (first / 64 + i, first % 64);
        ((u128::from(TWO_OVER_PI[word]) << 64 | u128::from(TWO_OVER_PI[word + 1])) >> (64 - shift)) as u64
    };
    let low = u128::from(digits) * u128::from(word(2));
    let middle = u128::from(digits) * u128::from(word(1)) + (low >> 64);
    let high = digits.wrapping_mul(word(0)).wrapping_add((middle >> 64) as u64);
    let turns = u128::from(high) << 64 | u128::from(middle as u64);
    // The first two bits are the quarter, and the others a part of one, from -0.5 to 0.5.
    let part = (turns << 2) as i128;
    let quarter = (turns >> 126) as i64 + i64::from(part < 0);
    (quarter % 4, part as f64 / (2.0 * (1u128 << 127) as f64) * std::f64::consts::FRAC_PI_2)
}

fn sin_near_zero(x: f64) -> f64 {
    let z = x * x;
    let tail = 8.333_333_333_322_49e-3
        + z * (-1.984_126_982_985_795e-4
            + z * (2.755_731_370_707_006_8e-6 + z * (-2.505_076_025_340_686_3e-8 + z * 1.589_690_995_211_55e-10)));
    x + x * z * (-1.666_666_666_666_663_2e-1 + z * tail)
}

fn cos_near_zero(x: f64) -> f64 {
    let z = x * x;
    let tail = 4.166_666_666_666_66e-2
        + z * (-1.388_888_888_887_411e-3
            + z * (2.480_158_728_947_673e-5
                + z * (-2.755_731_435_139_066_3e-7 + z * (2.087_572_321_298_175e-9 + z * -1.135_964_755_778_819_5e-11))));
    1.0 - 0.5 * z + z * z * tail
}

/// Sine of an angle in radians.
pub fn sin(x: f64) -> f64 {
    let (quarter, r) = reduce(x);
    match quarter {
        0 => sin_near_zero(r),
        1 => cos_near_zero(r),
        2 => -sin_near_zero(r),
        _ => -cos_near_zero(r),
    }
}

/// Cosine of an angle in radians.
pub fn cos(x: f64) -> f64 {
    let (quarter, r) = reduce(x);
    match quarter {
        0 => cos_near_zero(r),
        1 => -sin_near_zero(r),
        2 => -cos_near_zero(r),
        _ => sin_near_zero(r),
    }
}

/// Tangent of an angle in radians.
pub fn tan(x: f64) -> f64 {
    sin(x) / cos(x)
}

/// Mixes some whole numbers into one that looks random, such as a seed and the number of a block.
pub fn hash(values: &[u32]) -> u32 {
    let mut h = 0x9E37_79B9u32;
    for &value in values {
        h ^= value;
        h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
        h ^= h >> 16;
    }
    h
}

/// A number from 0 up to, and not including, 1. That is also true once stored as 32 bits.
pub(crate) fn unit(hash: u32) -> f64 {
    const HIGHEST: f64 = 1.0 - f32::EPSILON as f64 / 2.0;
    (hash as f64 / 4_294_967_296.0).min(HIGHEST)
}

/// Gives every NaN the same bits. Platforms differ in the ones that calculations produce.
pub(crate) fn same_nan(x: f32) -> f32 {
    if x.is_nan() { f32::from_bits(0x7FC0_0000) } else { x }
}

/// Gradient noise, from about -1 to 1. It is 0 at whole coordinates.
pub(crate) fn noise(p: [f64; 3], seed: u32) -> f64 {
    let cell = p.map(f64::floor);
    let f = [p[0] - cell[0], p[1] - cell[1], p[2] - cell[2]];
    // Wraps around for coordinates beyond the 32-bit range.
    let c = cell.map(|x| x.rem_euclid(4_294_967_296.0) as u32);
    let fade = f.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let corner = |x: u32, y: u32, z: u32| {
        let h = hash(&[seed, c[0].wrapping_add(x), c[1].wrapping_add(y), c[2].wrapping_add(z)]);
        let (x, y, z) = (f[0] - x as f64, f[1] - y as f64, f[2] - z as f64);
        // The twelve directions towards the edges of a cube, four of them twice.
        let h = h & 15;
        let a = if h < 8 { x } else { y };
        let b = if h < 4 {
            y
        } else if h == 12 || h == 14 {
            x
        } else {
            z
        };
        (if h & 1 == 0 { a } else { -a }) + (if h & 2 == 0 { b } else { -b })
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let plane = |z: u32| {
        mix(
            mix(corner(0, 0, z), corner(1, 0, z), fade[0]),
            mix(corner(0, 1, z), corner(1, 1, z), fade[0]),
            fade[1],
        )
    };
    mix(plane(0), plane(1), fade[2])
}

/// Whether it is finite and above 0, as sizes and distances have to be.
pub(crate) fn is_positive(x: f64) -> bool {
    x.is_finite() && x > 0.0
}
