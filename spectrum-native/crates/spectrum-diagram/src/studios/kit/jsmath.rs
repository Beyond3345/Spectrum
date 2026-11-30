//! `Math.hypot` and `Math.atan2` as V8 works them out, to the last bit. A label's side hangs on
//! `Math.round(atan2(…) / (π/4))` and a coordinate's third decimal on a member's length, and
//! libm's answers aren't always V8's: its `atan2` is fdlibm's, and its `hypot` its own.

#![allow(
    clippy::excessive_precision,
    clippy::approx_constant,
    reason = "fdlibm's constants, digit for digit"
)]

/// V8's `Math.hypot`: each over the larger, squared and summed with Kahan's compensation, then
/// the root times the larger.
pub(crate) fn js_hypot(x: f64, y: f64) -> f64 {
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    let max = x.abs().max(y.abs());
    if max == 0. {
        return 0.;
    }
    let (mut sum, mut compensation) = (0., 0.);
    for value in [x.abs(), y.abs()] {
        let n = value / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

const ATAN_HI: [f64; 4] = [
    4.636_476_090_008_060_935_15e-1,
    7.853_981_633_974_482_789_99e-1,
    9.827_937_232_473_290_540_82e-1,
    1.570_796_326_794_896_558_00,
];
const ATAN_LO: [f64; 4] = [
    2.269_877_745_296_168_709_24e-17,
    3.061_616_997_868_383_017_93e-17,
    1.390_331_103_123_099_845_16e-17,
    6.123_233_995_736_766_035_87e-17,
];
const AT: [f64; 11] = [
    3.333_333_333_333_293_180_27e-1,
    -1.999_999_999_987_648_324_76e-1,
    1.428_571_427_250_346_637_11e-1,
    -1.111_111_040_546_235_578_80e-1,
    9.090_887_133_436_506_561_96e-2,
    -7.691_876_205_044_829_994_95e-2,
    6.661_073_137_387_531_206_69e-2,
    -5.833_570_133_790_573_486_45e-2,
    4.976_877_994_615_932_360_17e-2,
    -3.653_157_274_421_691_552_70e-2,
    1.628_582_011_536_578_236_23e-2,
];

/// The high word of a double with its sign cleared: fdlibm's `ix`.
#[allow(clippy::cast_possible_truncation, reason = "the high 32 bits")]
fn high(x: f64) -> u32 {
    ((x.to_bits() >> 32) as u32) & 0x7fff_ffff
}

/// fdlibm's `atan` (`s_atan.c`), as V8's `ieee754::atan`.
#[allow(
    clippy::excessive_precision,
    reason = "fdlibm's constants, digit for digit"
)]
fn atan(x: f64) -> f64 {
    let ix = high(x);
    let negative = x.is_sign_negative();
    if ix >= 0x4410_0000 {
        // |x| >= 2^66
        if x.is_nan() {
            return x + x;
        }
        let quarter = ATAN_HI[3] + ATAN_LO[3];
        return if negative { -quarter } else { quarter };
    }
    let (id, x) = if ix < 0x3fdc_0000 {
        // |x| < 0.4375
        if ix < 0x3e40_0000 {
            return x;
        }
        (None, x)
    } else {
        let x = x.abs();
        if ix < 0x3ff3_0000 {
            if ix < 0x3fe6_0000 {
                (Some(0), (2. * x - 1.) / (2. + x))
            } else {
                (Some(1), (x - 1.) / (x + 1.))
            }
        } else if ix < 0x4003_8000 {
            (Some(2), (x - 1.5) / (1. + 1.5 * x))
        } else {
            (Some(3), -1. / x)
        }
    };
    let z = x * x;
    let w = z * z;
    let s1 = z * (AT[0] + w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10])))));
    let s2 = w * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * AT[9]))));
    match id {
        None => x - x * (s1 + s2),
        Some(id) => {
            let z = ATAN_HI[id] - ((x * (s1 + s2) - ATAN_LO[id]) - x);
            if negative { -z } else { z }
        }
    }
}

/// fdlibm's `atan2` (`e_atan2.c`), as V8's `Math.atan2`.
#[allow(
    clippy::excessive_precision,
    clippy::float_cmp,
    reason = "fdlibm's constants and its exact cases"
)]
pub(crate) fn js_atan2(y: f64, x: f64) -> f64 {
    const PI: f64 = 3.141_592_653_589_793_116_0;
    const PI_LO: f64 = 1.224_646_799_147_353_177_2e-16;
    const PI_O_2: f64 = 1.570_796_326_794_896_558_0;
    const PI_O_4: f64 = 7.853_981_633_974_482_790_0e-1;
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    if x == 1. {
        return atan(y);
    }
    // 2·sign(x) + sign(y)
    let m = u8::from(y.is_sign_negative()) | (u8::from(x.is_sign_negative()) << 1);
    if y == 0. {
        return match m {
            0 | 1 => y,
            2 => PI,
            _ => -PI,
        };
    }
    if x == 0. {
        return if y < 0. { -PI_O_2 } else { PI_O_2 };
    }
    if x.is_infinite() {
        return match (y.is_infinite(), m) {
            (true, 0) => PI_O_4,
            (true, 1) => -PI_O_4,
            (true, 2) => 3. * PI_O_4,
            (true, _) => -3. * PI_O_4,
            (false, 0) => 0.,
            (false, 1) => -0.,
            (false, 2) => PI,
            (false, _) => -PI,
        };
    }
    if y.is_infinite() {
        return if y < 0. { -PI_O_2 } else { PI_O_2 };
    }
    let k = (i64::from(high(y)) - i64::from(high(x))) >> 20;
    let (z, m) = if k > 60 {
        (PI_O_2 + 0.5 * PI_LO, m & 1)
    } else if x < 0. && k < -60 {
        (0., m)
    } else {
        (atan((y / x).abs()), m)
    };
    match m {
        0 => z,
        1 => -z,
        2 => PI - (z - PI_LO),
        _ => (z - PI_LO) - PI,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::float_cmp, reason = "to the last bit")]
    fn as_v8_has_them() {
        // node: Math.atan2(-0.9238795325112867, -0.3826834323650897), where libm has …6207
        assert_eq!(
            js_atan2(-0.923_879_532_511_286_7, -0.382_683_432_365_089_7),
            -1.963_495_408_493_621
        );
        assert_eq!(js_atan2(1., 1.), std::f64::consts::FRAC_PI_4);
        assert_eq!(js_atan2(0., -1.), std::f64::consts::PI);
        assert_eq!(js_atan2(-1., 0.), -std::f64::consts::FRAC_PI_2);
        assert_eq!(js_atan2(0., 1.), 0.);
        assert_eq!(js_hypot(3., 4.), 5.);
        assert_eq!(js_hypot(3., 3.), 4.242_640_687_119_286);
        assert_eq!(js_hypot(0., 0.), 0.);
    }
}
