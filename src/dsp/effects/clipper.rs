use crate::audio::AudioBuffer;
use crate::dsp::{AudioProcessor, ProcessError, effects::EffectError};

#[derive(Debug, Clone, Copy)]
pub struct Clipper {
    threshold: f32,
}

impl Clipper {
    pub fn new(threshold: f32) -> Result<Self, EffectError> {
        if !threshold.is_finite() || threshold <= 0. {
            Err(EffectError::InvalidThreshold(threshold))
        } else {
            Ok(Self { threshold })
        }
    }

    pub fn threshold(&self) -> f32 {
        self.threshold
    }

    pub fn set_threshold(&mut self, threshold: f32) -> Result<(), EffectError> {
        if !threshold.is_finite() || threshold <= 0. {
            Err(EffectError::InvalidThreshold(threshold))
        } else {
            self.threshold = threshold;
            Ok(())
        }
    }
}

impl AudioProcessor for Clipper {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError> {
        buffer.samples_mut().iter_mut().for_each(|sample| {
            if *sample > self.threshold {
                *sample = self.threshold;
            } else if *sample < -self.threshold {
                *sample = -self.threshold
            }
        });
        Ok(())
    }
}
