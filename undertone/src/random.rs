pub struct White(u64);

impl White {
    pub fn new(seed: u64) -> Self {
        let mixed = (seed ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        Self((mixed ^ (mixed >> 31)) | 1)
    }

    pub fn next(&mut self) -> f32 {
        (self.share() * 2.0 - 1.0) * 3_f32.sqrt()
    }

    pub fn share(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1_u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_no_offset_and_a_level_of_one() {
        for seed in [0, 1, u64::MAX] {
            let mut white = White::new(seed);
            let samples: Vec<f64> = (0..200_000).map(|_| f64::from(white.next())).collect();
            let count = samples.len() as f64;
            let mean = samples.iter().sum::<f64>() / count;
            let power = samples.iter().map(|sample| sample * sample).sum::<f64>() / count;
            assert!(mean.abs() < 0.01, "{mean}");
            assert!((power - 1.0).abs() < 0.01, "{power}");
        }
    }
}
