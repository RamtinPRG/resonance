use crate::audio::AudioBuffer;
use crate::dsp::{AudioProcessor, ProcessError, effects::EffectError};

#[derive(Debug, Clone, Copy)]
pub struct Gain {
    linear: f32,
}

impl Gain {
    pub fn new(linear: f32) -> Result<Self, EffectError> {
        if !linear.is_finite() || linear < 0. {
            Err(EffectError::InvalidGain(linear))
        } else {
            Ok(Self { linear })
        }
    }

    pub fn from_db(db: f32) -> Result<Self, EffectError> {
        let linear = 10_f32.powf(db / 20.);
        if !db.is_finite() || !linear.is_finite() {
            Err(EffectError::InvalidDecibels(db))
        } else {
            Ok(Self { linear })
        }
    }

    pub fn linear(&self) -> f32 {
        self.linear
    }

    pub fn set_linear(&mut self, linear: f32) -> Result<(), EffectError> {
        if !linear.is_finite() || linear < 0. {
            Err(EffectError::InvalidGain(linear))
        } else {
            self.linear = linear;
            Ok(())
        }
    }
}

impl AudioProcessor for Gain {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError> {
        buffer
            .samples_mut()
            .iter_mut()
            .for_each(|sample| *sample *= self.linear);
        Ok(())
    }
}
