#[derive(Clone, Copy, Debug)]
pub struct Fade {
    place: f64,
    target: f64,
    step: f64,
}

impl Fade {
    pub fn silent() -> Self {
        Self { place: 0.0, target: 0.0, step: 1.0 }
    }

    pub fn rise(&mut self, seconds: f32, rate: f32) {
        self.head_for(1.0, seconds, rate);
    }

    pub fn fall(&mut self, seconds: f32, rate: f32) {
        self.head_for(0.0, seconds, rate);
    }

    pub fn restart(&mut self, seconds: f32, rate: f32) {
        self.place = 0.0;
        self.rise(seconds, rate);
    }

    fn head_for(&mut self, target: f64, seconds: f32, rate: f32) {
        self.target = target;
        let samples = f64::from(seconds) * f64::from(rate);
        self.step = (target - self.place) / samples.max(1.0);
    }

    pub fn change_rate(&mut self, from: f32, to: f32) {
        self.step *= f64::from(from) / f64::from(to);
    }

    pub fn next(&mut self) -> f32 {
        if self.place != self.target {
            self.place += self.step;
            let is_past = (self.target - self.place) * self.step <= 0.0;
            if is_past {
                self.place = self.target;
            }
        }
        (self.place * self.place * self.place) as f32
    }

    pub fn is_silent(&self) -> bool {
        self.place == 0.0 && self.target == 0.0
    }

    pub fn seconds_left_rising(&self, rate: f32) -> f32 {
        if self.target == 0.0 || self.place == self.target {
            return 0.0;
        }
        ((self.target - self.place) / self.step / f64::from(rate)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn run(fade: &mut Fade, seconds: f32) -> f32 {
        let samples = (seconds * RATE) as usize;
        (0..samples).map(|_| fade.next()).last().unwrap_or_default()
    }

    #[test]
    fn half_an_hour_ends_on_time() {
        let mut fade = Fade::silent();
        fade.rise(1800.0, RATE);
        assert!((run(&mut fade, 900.0) - 0.125).abs() < 0.001);
        assert!((fade.seconds_left_rising(RATE) - 900.0).abs() < 0.1);
        assert!(run(&mut fade, 899.0) < 1.0);
        assert_eq!(run(&mut fade, 2.0), 1.0);
        assert_eq!(fade.seconds_left_rising(RATE), 0.0);
    }

    #[test]
    fn no_fade_is_full_at_once() {
        let mut fade = Fade::silent();
        fade.rise(0.0, RATE);
        assert_eq!(fade.next(), 1.0);
    }

    #[test]
    fn pausing_halfway_goes_down_from_there() {
        let mut fade = Fade::silent();
        fade.rise(10.0, RATE);
        let halfway = run(&mut fade, 5.0);
        fade.fall(1.0, RATE);
        assert!(fade.next() <= halfway);
        assert!(!fade.is_silent());
        assert_eq!(run(&mut fade, 1.0), 0.0);
        assert!(fade.is_silent());
    }

    #[test]
    fn pausing_at_the_start_is_silent() {
        let mut fade = Fade::silent();
        fade.rise(10.0, RATE);
        fade.fall(1.0, RATE);
        fade.next();
        assert!(fade.is_silent());
    }

    #[test]
    fn another_sample_rate_keeps_the_time_left() {
        let mut fade = Fade::silent();
        fade.rise(10.0, RATE);
        run(&mut fade, 5.0);
        fade.change_rate(RATE, 96_000.0);
        assert!((fade.seconds_left_rising(96_000.0) - 5.0).abs() < 0.01);
    }
}
