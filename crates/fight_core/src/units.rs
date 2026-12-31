pub const TICKS_PER_SECOND: i32 = 60;
pub const CENTITICKS_PER_TICK: i32 = 100;
const CENTITICKS_PER_SECOND: i64 = 6000;
const WHOLE: i64 = 1 << 16;

pub const fn centiticks_from_ms(milliseconds: i32) -> i32 {
    milliseconds * 6
}

pub const fn um_from_mm(millimetres: i32) -> i32 {
    millimetres * 1000
}

pub const fn amount_over(amount_per_second: i32, centiticks: i32) -> i32 {
    (amount_per_second as i64 * centiticks as i64 / CENTITICKS_PER_SECOND) as i32
}

// Series for 1 - exp(-rate * seconds), good while rate * seconds stays under 0.5.
pub const fn approach(current: i32, target: i32, rate_per_second: i32, centiticks: i32) -> i32 {
    let exponent = rate_per_second as i64 * centiticks as i64 * WHOLE / CENTITICKS_PER_SECOND;
    let square = exponent * exponent / WHOLE;
    let cube = square * exponent / WHOLE;
    let fourth = cube * exponent / WHOLE;
    let covered = exponent - square / 2 + cube / 6 - fourth / 24;
    current + ((target - current) as i64 * covered / WHOLE) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approach_follows_the_exponential_curve() {
        for rate in [3, 6, 13, 22] {
            for centiticks in [6, 28, 100] {
                let expected =
                    1_000_000.0 * (1.0 - (-f64::from(rate) * f64::from(centiticks) / 6000.0).exp());
                let covered = f64::from(approach(0, 1_000_000, rate, centiticks));
                assert!(
                    (covered - expected).abs() < 120.0,
                    "rate {rate}, {centiticks}: {covered} against {expected}"
                );
            }
        }
    }

    #[test]
    fn approach_is_the_same_in_both_directions() {
        assert_eq!(
            approach(0, 777_777, 13, 100),
            -approach(0, -777_777, 13, 100)
        );
    }
}
