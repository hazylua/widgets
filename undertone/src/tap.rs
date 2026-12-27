use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

pub struct Tap {
    samples: Box<[AtomicU32]>,
    written: AtomicUsize,
}

impl Tap {
    pub fn new(length: usize) -> Self {
        let samples = (0..length.next_power_of_two()).map(|_| AtomicU32::new(0)).collect();
        Self { samples, written: AtomicUsize::new(0) }
    }

    pub fn push(&self, sample: f32) {
        let written = self.written.load(Ordering::Relaxed);
        self.at(written).store(sample.to_bits(), Ordering::Relaxed);
        self.written.store(written.wrapping_add(1), Ordering::Release);
    }

    pub fn copy_latest(&self, into: &mut [f32]) {
        let start = self.written.load(Ordering::Acquire).wrapping_sub(into.len());
        for (index, sample) in into.iter_mut().enumerate() {
            let bits = self.at(start.wrapping_add(index)).load(Ordering::Relaxed);
            *sample = f32::from_bits(bits);
        }
    }

    fn at(&self, position: usize) -> &AtomicU32 {
        &self.samples[position & (self.samples.len() - 1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_latest_samples_in_order() {
        let tap = Tap::new(6);
        let mut latest = [9.0; 4];
        tap.copy_latest(&mut latest);
        assert_eq!(latest, [0.0; 4]);
        for sample in 1..=20 {
            tap.push(sample as f32);
        }
        tap.copy_latest(&mut latest);
        assert_eq!(latest, [17.0, 18.0, 19.0, 20.0]);
    }
}
