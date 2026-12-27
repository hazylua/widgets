use std::f64::consts::TAU;

pub fn hann(index: usize, length: usize) -> f64 {
    1.0 - (TAU * index as f64 / length as f64).cos()
}

// https://en.wikipedia.org/wiki/A-weighting#A
pub fn a_weight(hertz: f64) -> f64 {
    let square = hertz * hertz;
    let [first, second, third, fourth] =
        [20.6_f64, 107.7, 737.9, 12_194.0].map(|corner| square + corner * corner);
    1.2589 * 12_194_f64.powi(2) * square * square / (first * (second * third).sqrt() * fourth)
}
