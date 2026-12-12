use crate::audio::{AudioBuffer, ChannelCount, SampleRate};
use crate::dsp::{AudioProcessor, ProcessError, effects::EffectError};
use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub struct LowPassFilter {
    cutoff: f64,
    coefficient: f64,
    sample_rate: SampleRate,
    channels: ChannelCount,
    // Previous output for each channel
    history: Vec<f64>,
}

impl LowPassFilter {
    pub fn new(
        cutoff: f64,
        channels: ChannelCount,
        sample_rate: SampleRate,
    ) -> Result<Self, EffectError> {
        if !cutoff.is_finite() || !(0. < cutoff && cutoff < sample_rate.hz() as f64 / 2.) {
            Err(EffectError::InvalidCutoff(cutoff))
        } else {
            Ok(Self {
                cutoff,
                sample_rate,
                channels,
                coefficient: (-TAU * cutoff / sample_rate.hz() as f64).exp(),
                history: vec![0.; channels.count()],
            })
        }
    }

    pub fn cutoff(&self) -> f64 {
        self.cutoff
    }

    pub fn set_cutoff(&mut self, cutoff: f64) -> Result<(), EffectError> {
        if !cutoff.is_finite() || !(0. < cutoff && cutoff < self.sample_rate.hz() as f64 / 2.) {
            Err(EffectError::InvalidCutoff(cutoff))
        } else {
            self.cutoff = cutoff;
            self.coefficient = (-TAU * cutoff / self.sample_rate.hz() as f64).exp();
            Ok(())
        }
    }
}

impl AudioProcessor for LowPassFilter {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError> {
        if buffer.sample_rate() != self.sample_rate {
            Err(ProcessError::SampleRateMismatch {
                expected: self.sample_rate,
                actual: buffer.sample_rate(),
            })
        } else if buffer.channels() != self.channels {
            Err(ProcessError::ChannelCountMismatch {
                expected: self.channels,
                actual: buffer.channels(),
            })
        } else {
            let mut hist_index: usize = 0;
            for sample in buffer.samples_mut() {
                let new = (1. - self.coefficient) * (*sample as f64)
                    + self.coefficient * self.history[hist_index];
                self.history[hist_index] = new;
                *sample = new as f32;
                hist_index = (hist_index + 1) % self.channels.count();
            }
            Ok(())
        }
    }

    fn reset(&mut self) {
        self.history.fill(0.);
    }
}
