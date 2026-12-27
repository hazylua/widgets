use std::f64::consts::{PI, TAU};

use realfft::num_complex::Complex64;

use super::drive::PILOT_OFFSETS;

const LEAST_AGREEMENT: f64 = 0.5;
const MOST_SPREAD: f64 = 0.35;
const LEAST_CHANGE: f64 = 0.3;
const FOLLOW_SHARE: f64 = 0.5;

pub struct Path {
    pub response: Complex64,
    pub delay: f64,
    pilots: [Complex64; 4],
}

impl Path {
    pub fn measure(pilots: [Complex64; 4]) -> Option<Self> {
        let delay = delay(pilots);
        let aligned: Complex64 = pilots
            .iter()
            .zip(PILOT_OFFSETS)
            .map(|(pilot, offset)| pilot * Complex64::cis(TAU * offset * delay))
            .sum();
        let together: f64 = pilots.iter().map(|pilot| pilot.norm()).sum();
        let response = aligned / 4.0;
        (aligned.norm() > together * LEAST_AGREEMENT).then_some(Self { response, delay, pilots })
    }

    pub fn follow(&mut self, pilots: [Complex64; 4]) {
        let mut changes = pilots;
        for (change, before) in changes.iter_mut().zip(self.pilots) {
            *change /= before;
        }
        let change = changes.iter().sum::<Complex64>() / 4.0;
        let spread = changes.iter().map(|one| (one - change).norm_sqr()).sum::<f64>() / 4.0;
        let is_clear = spread.sqrt() < MOST_SPREAD * change.norm();
        if is_clear && (LEAST_CHANGE..1.0 / LEAST_CHANGE).contains(&change.norm()) {
            self.response *= 1.0 + (change - 1.0) * FOLLOW_SHARE;
            for (before, now) in self.pilots.iter_mut().zip(pilots) {
                *before += (now - *before) * FOLLOW_SHARE;
            }
        }
    }
}

fn delay([lowest, low, high, highest]: [Complex64; 4]) -> f64 {
    let one_hertz = low * lowest.conj() + highest * high.conj();
    let rough = (-one_hertz.arg() / TAU).rem_euclid(1.0);
    let turn = |pilot: Complex64, offset: f64| pilot * Complex64::cis(TAU * offset * rough);
    let below = turn(lowest, -4.0) + turn(low, -3.0);
    let above = turn(high, 3.0) + turn(highest, 4.0);
    let seven_hertz = above * below.conj();
    rough - seven_hertz.arg() / (14.0 * PI)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pilots(response: Complex64, delay: f64) -> [Complex64; 4] {
        PILOT_OFFSETS.map(|offset| response * Complex64::cis(-TAU * offset * delay))
    }

    #[test]
    fn finds_the_response_between_the_pilots() {
        let response = Complex64::from_polar(0.3, 2.0);
        for delay in [0.02, 0.13, 0.4, 0.8] {
            let path = Path::measure(pilots(response, delay)).unwrap();
            assert!((path.response - response).norm() < 1e-6 && (path.delay - delay).abs() < 1e-6);
        }
    }

    #[test]
    fn follows_a_slow_drift_but_not_noise() {
        let response = Complex64::from_polar(0.3, 2.0);
        let mut path = Path::measure(pilots(response, 0.1)).unwrap();
        let drifted = Complex64::from_polar(0.4, 2.5);
        for _ in 0..10 {
            path.follow(pilots(drifted, 0.1));
        }
        assert!((path.response - drifted).norm() < 0.001);
        path.follow([1.0, 0.2, -0.5, -1.0].map(|part| Complex64::new(part, 0.1)));
        assert!((path.response - drifted).norm() < 0.001);
    }
}
