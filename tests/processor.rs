//! Step 4: public contracts for in-place processors and serial chains.
use resonance::audio::{AudioBuffer, ChannelCount, SampleRate};
use resonance::dsp::{AudioProcessor, ProcessError, ProcessorChain};

fn rate(hz: u32) -> SampleRate {
    SampleRate::new(hz).unwrap()
}

fn buffer(samples: &[f32], channels: ChannelCount) -> AudioBuffer {
    match AudioBuffer::from_samples(samples.to_vec(), channels, rate(48_000)) {
        Ok(buffer) => buffer,
        Err(_) => panic!("invalid test fixture"),
    }
}

struct Multiply(f32);
impl AudioProcessor for Multiply {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError> {
        for sample in buffer.samples_mut() {
            *sample *= self.0;
        }
        Ok(())
    }
}

struct Add(f32);
impl AudioProcessor for Add {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError> {
        for sample in buffer.samples_mut() {
            *sample += self.0;
        }
        Ok(())
    }
}

// A stateful test double: add an increasing offset once per frame.
#[derive(Default)]
struct Counter(u32);
impl AudioProcessor for Counter {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError> {
        let channels = buffer.channels().count();
        for frame in buffer.samples_mut().chunks_exact_mut(channels) {
            for sample in frame {
                *sample += self.0 as f32;
            }
            self.0 += 1;
        }
        Ok(())
    }
    fn reset(&mut self) {
        self.0 = 0;
    }
}

struct RequireRate(SampleRate);
impl AudioProcessor for RequireRate {
    fn process(&mut self, buffer: &mut AudioBuffer) -> Result<(), ProcessError> {
        let actual = buffer.sample_rate();
        if actual != self.0 {
            Err(ProcessError::SampleRateMismatch {
                expected: self.0,
                actual,
            })
        } else {
            Ok(())
        }
    }
}

#[test]
fn trait_supports_dynamic_dispatch_and_send() {
    fn require_send<T: Send>() {}
    require_send::<Box<dyn AudioProcessor>>();
    require_send::<ProcessorChain>();
    let mut processor: Box<dyn AudioProcessor> = Box::new(Multiply(2.0));
    let mut b = buffer(&[1.0, -2.0], ChannelCount::Mono);
    processor.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[2.0, -4.0]);
    processor.reset(); // default implementation is available
}

#[test]
fn new_and_default_are_empty() {
    for chain in [ProcessorChain::new(), ProcessorChain::default()] {
        assert!(chain.is_empty());
        assert_eq!(chain.len(), 0);
    }
}

#[test]
fn empty_chain_is_identity() {
    let mut chain = ProcessorChain::new();
    let mut b = buffer(&[1.0, -2.0, 0.5, 0.25], ChannelCount::Stereo);
    chain.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[1.0, -2.0, 0.5, 0.25]);
    chain.reset();
}

#[test]
fn push_tracks_heterogeneous_processors() {
    let mut chain = ProcessorChain::new();
    chain.push(Multiply(2.0));
    assert!(!chain.is_empty());
    assert_eq!(chain.len(), 1);
    chain.push(Add(1.0));
    assert_eq!(chain.len(), 2);
}

#[test]
fn processors_execute_in_insertion_order() {
    let mut chain = ProcessorChain::new();
    chain.push(Multiply(2.0));
    chain.push(Add(1.0));
    let mut b = buffer(&[1.0, -2.0, 0.5], ChannelCount::Mono);
    chain.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[3.0, -3.0, 2.0]);
}

#[test]
fn chain_processes_in_place_without_clipping_or_changing_metadata() {
    let mut chain = ProcessorChain::new();
    chain.push(Multiply(2.0));
    let mut b = buffer(&[0.25, -0.5, 2.0, -3.0], ChannelCount::Stereo);
    let ptr = b.samples().as_ptr();
    chain.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[0.5, -1.0, 4.0, -6.0]);
    assert_eq!(b.samples().as_ptr(), ptr);
    assert_eq!(b.channels(), ChannelCount::Stereo);
    assert_eq!(b.sample_rate(), rate(48_000));
    assert_eq!(b.frame_count(), 2);
}

#[test]
fn processor_state_persists_across_blocks() {
    let mut chain = ProcessorChain::new();
    chain.push(Counter::default());
    let mut first = buffer(&[0.0; 4], ChannelCount::Stereo);
    let mut second = buffer(&[0.0; 4], ChannelCount::Stereo);
    chain.process(&mut first).unwrap();
    chain.process(&mut second).unwrap();
    assert_eq!(first.samples(), &[0.0, 0.0, 1.0, 1.0]);
    assert_eq!(second.samples(), &[2.0, 2.0, 3.0, 3.0]);
}

#[test]
fn reset_reaches_every_processor_and_keeps_chain() {
    let mut chain = ProcessorChain::new();
    chain.push(Counter::default());
    chain.push(Counter::default());
    let mut b = buffer(&[0.0; 3], ChannelCount::Mono);
    chain.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[0.0, 2.0, 4.0]);
    chain.reset();
    assert_eq!(chain.len(), 2);
    b.clear();
    chain.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[0.0, 2.0, 4.0]);
}

#[test]
fn empty_buffer_is_supported() {
    let mut chain = ProcessorChain::new();
    chain.push(Counter::default());
    let mut empty = buffer(&[], ChannelCount::Stereo);
    chain.process(&mut empty).unwrap();
    assert!(empty.is_empty());
    let mut b = buffer(&[0.0; 2], ChannelCount::Mono);
    chain.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[0.0, 1.0]);
}

#[test]
fn chain_propagates_first_error_and_skips_later_processors() {
    let mut chain = ProcessorChain::new();
    chain.push(Multiply(2.0));
    chain.push(RequireRate(rate(44_100)));
    chain.push(Add(100.0));
    let mut b = buffer(&[1.0, -2.0], ChannelCount::Mono);
    let result = chain.process(&mut b);
    assert!(
        matches!(result, Err(ProcessError::SampleRateMismatch { expected, actual })
        if expected == rate(44_100) && actual == rate(48_000))
    );
    // Earlier changes remain; later processors are not called.
    assert_eq!(b.samples(), &[2.0, -4.0]);
}

#[test]
fn chain_can_be_used_as_a_processor_and_nested() {
    let mut inner = ProcessorChain::new();
    inner.push(Add(1.0));
    inner.push(Multiply(2.0));
    let mut outer = ProcessorChain::new();
    outer.push(inner);
    outer.push(Add(3.0));
    let p: &mut dyn AudioProcessor = &mut outer;
    let mut b = buffer(&[1.0, 2.0], ChannelCount::Mono);
    p.process(&mut b).unwrap();
    assert_eq!(b.samples(), &[7.0, 9.0]);
}

#[test]
fn process_error_implements_standard_error() {
    fn require_error<T: std::error::Error>() {}
    require_error::<ProcessError>();
    let error = ProcessError::SampleRateMismatch {
        expected: rate(44_100),
        actual: rate(48_000),
    };
    assert!(!error.to_string().trim().is_empty());
}
