use crate::audio::sample_rate::SampleRateError::InvalidSampleRate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRate(u32);

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SampleRateError {
    InvalidSampleRate(u32),
}

impl SampleRate {
    pub fn new(hz: u32) -> Result<Self, SampleRateError> {
        if hz == 0 {
            Err(InvalidSampleRate(hz))
        } else {
            Ok(Self(hz))
        }
    }

    pub fn hz(&self) -> u32 {
        self.0
    }

    pub fn sample_period(&self) -> f64 {
        1. / self.0 as f64
    }
}

impl Default for SampleRate {
    fn default() -> Self {
        Self(48000)
    }
}

#[cfg(test)]
mod tests {
    use super::{SampleRate, SampleRateError};

    #[test]
    fn reject_zero_sample_rate() {
        let sample = SampleRate::new(0);
        assert_eq!(sample, Err(SampleRateError::InvalidSampleRate(0)));
    }

    #[test]
    fn default_sample_rate_48000() {
        let sample = SampleRate::default();
        assert_eq!(sample.hz(), 48000);
    }

    #[test]
    fn sample_period_calculation() {
        let table = [
            (1, 1.),
            (2, 0.5),
            (4, 0.25),
            (8, 0.125),
            (5, 0.2),
            (100, 0.01),
            (250, 0.004),
        ];

        for (hz, period) in table {
            let sample_rate = SampleRate::new(hz).unwrap();
            assert_eq!(sample_rate.sample_period(), period);
        }
    }
}
