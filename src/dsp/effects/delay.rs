use crate::audio::{AudioBuffer, ChannelCount, Sample, SampleRate};
use crate::dsp::{AudioProcessor, ProcessError, effects::EffectError};

#[derive(Debug, Clone)]
pub struct Delay {
    delay_line: Vec<Sample>,
    position: usize,
    delay_frames: usize,
    channels: ChannelCount,
    sample_rate: SampleRate,
    feedback: f32,
    wet: f32,
}

impl Delay {
    pub fn new(
        delay_frames: usize,
        channels: ChannelCount,
        sample_rate: SampleRate,
        feedback: f32,
        wet: f32,
    ) -> Result<Self, EffectError> {
        if delay_frames < 1 {
            Err(EffectError::InvalidDelayLength(delay_frames))
        } else if !feedback.is_finite() || !(-1. < feedback && feedback < 1.) {
            Err(EffectError::InvalidFeedback(feedback))
        } else if !wet.is_finite() || !(0. ..=1.).contains(&wet) {
            Err(EffectError::InvalidWetMix(wet))
        } else {
            if let Some(delay_line_len) = delay_frames.checked_mul(channels.count()) {
                let mut delay_line = vec![0.; 0];
                if delay_line.try_reserve_exact(delay_line_len).is_err() {
                    return Err(EffectError::SizeOverflow);
                }
                delay_line.resize(delay_line_len, 0.);
                Ok(Self {
                    delay_frames,
                    channels,
                    sample_rate,
                    feedback,
                    wet,
                    delay_line,
                    position: 0,
                })
            } else {
                Err(EffectError::SizeOverflow)
            }
        }
    }

    pub fn delay_frames(&self) -> usize {
        self.delay_frames
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), EffectError> {
        if !feedback.is_finite() || !(-1. < feedback && feedback < 1.) {
            Err(EffectError::InvalidFeedback(feedback))
        } else {
            self.feedback = feedback;
            Ok(())
        }
    }

    pub fn set_wet(&mut self, wet: f32) -> Result<(), EffectError> {
        if !wet.is_finite() || !(0. ..=1.).contains(&wet) {
            Err(EffectError::InvalidWetMix(wet))
        } else {
            self.wet = wet;
            Ok(())
        }
    }
}

impl AudioProcessor for Delay {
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
            for sample in buffer.samples_mut() {
                let delayed = self.delay_line[self.position];
                self.delay_line[self.position] = *sample + self.feedback * delayed;
                self.position = (self.position + 1) % self.delay_line.len();
                *sample = (1. - self.wet) * *sample + self.wet * delayed;
            }
            Ok(())
        }
    }

    fn reset(&mut self) {
        self.delay_line.fill(0.);
        self.position = 0;
    }
}
