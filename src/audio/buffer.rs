use crate::audio::{
    ChannelCount, Sample, SampleRate,
    buffer::AudioBufferError::BufferSizeNotDivisibleByChannelCount,
};

pub enum AudioBufferError {
    BufferSizeNotDivisibleByChannelCount,
}

pub struct AudioBuffer {
    samples: Vec<Sample>,
    sample_rate: SampleRate,
    channels: ChannelCount,
}

impl AudioBuffer {
    pub fn new(frame_count: usize, channels: ChannelCount, sample_rate: SampleRate) -> Self {
        Self {
            samples: vec![0.0_f32; frame_count * channels.count()],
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

#[cfg(test)]
mod tests {

    use super::super::{ChannelCount, SampleRate};
    use super::{AudioBuffer, AudioBufferError};

    #[test]
    fn only_zeros_in_newly_created_buffer() {
        let table = [10, 20, 100, 150, 0, 1, 11, 98];

        for frame_count in table {
            let buffer = AudioBuffer::new(frame_count, ChannelCount::Mono, SampleRate::default());
            buffer.samples().iter().all(|x| *x == 0.);
        }
    }

    #[test]
    fn stereo_buffer_has_twice_samples() {
        let table = [10, 20, 100, 150, 0, 1, 11, 98];

        for frame_count in table {
            let buffer = AudioBuffer::new(frame_count, ChannelCount::Stereo, SampleRate::default());
            assert_eq!(buffer.samples().iter().len(), frame_count * 2);
        }
    }

    #[test]
    fn invalid_interleaved_sample_lengths_rejected() {
        let offset_table = [1_i32, 3, 5, 11, -1, -7, 9];
        let base_length = 20;

        for offset in offset_table {
            let buffer = AudioBuffer::from_samples(
                vec![0.0_f32; (base_length + offset) as usize],
                ChannelCount::Stereo,
                SampleRate::default(),
            );
            assert!(matches!(
                buffer,
                Err(AudioBufferError::BufferSizeNotDivisibleByChannelCount)
            ));
        }
    }
}
