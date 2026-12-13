use crate::audio::{
    ChannelCount, Sample, SampleRate,
    buffer::AudioBufferError::BufferSizeNotDivisibleByChannelCount,
};

pub enum AudioBufferError {
    BufferSizeNotDivisibleByChannelCount,
}

#[derive(Debug, Clone)]
pub struct AudioBuffer {
    samples: Vec<Sample>,
    sample_rate: SampleRate,
    channels: ChannelCount,
}

impl AudioBuffer {
    pub fn new(frame_count: usize, channels: ChannelCount, sample_rate: SampleRate) -> Self {
        let total_samples = frame_count
            .checked_mul(channels.count())
            .expect("frame_count * channels overflowed usize");
        Self {
            samples: vec![0.0_f32; total_samples],
            sample_rate,
            channels,
        }
    }

    pub fn from_samples(
        samples: Vec<Sample>,
        channels: ChannelCount,
        sample_rate: SampleRate,
    ) -> Result<Self, AudioBufferError> {
        if !samples.len().is_multiple_of(channels.count()) {
            Err(BufferSizeNotDivisibleByChannelCount)
        } else {
            Ok(Self {
                samples,
                sample_rate,
                channels,
            })
        }
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn frame_count(&self) -> usize {
        self.samples.len() / self.channels.count()
    }

    pub fn channels(&self) -> ChannelCount {
        self.channels
    }

    pub fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn duration(&self) -> f64 {
        self.frame_count() as f64 / self.sample_rate().hz() as f64
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    pub fn samples_mut(&mut self) -> &mut [Sample] {
        &mut self.samples
    }

    pub fn frame(&self, index: usize) -> Option<&[Sample]> {
        if index >= self.frame_count() {
            None
        } else {
            let frame_start = index * self.channels.count();
            let frame_end = frame_start + self.channels.count();
            Some(&self.samples[frame_start..frame_end])
        }
    }

    pub fn frame_mut(&mut self, index: usize) -> Option<&mut [Sample]> {
        if index >= self.frame_count() {
            None
        } else {
            let frame_start = index * self.channels.count();
            let frame_end = frame_start + self.channels.count();
            Some(&mut self.samples[frame_start..frame_end])
        }
    }

    pub fn get(&self, frame: usize, channel: usize) -> Option<Sample> {
        if frame >= self.frame_count() || channel >= self.channels.count() {
            None
        } else {
            Some(self.samples[frame * self.channels.count() + channel])
        }
    }

    pub fn clear(&mut self) {
        self.samples.fill(0.);
    }

    pub fn fill(&mut self, value: Sample) {
        self.samples.fill(value);
    }
}
