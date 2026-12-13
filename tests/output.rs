//! Step 7: device-independent output rendering and callback adaptation.
use resonance::audio::{AudioBuffer, ChannelCount, SampleRate};
use resonance::dsp::{
    AudioGraph, AudioProcessor, GraphBuilder, GraphError, Oscillator, ProcessError, Waveform,
};
use resonance::io::{OutputError, OutputRenderer};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

fn rate(hz: u32) -> SampleRate {
    SampleRate::new(hz).unwrap()
}
fn graph(frames: usize, channels: ChannelCount, hz: u32) -> AudioGraph {
    let b = GraphBuilder::new();
    let input = b.input();
    b.compile(input, frames, channels, rate(hz)).unwrap()
}
fn oscillator(hz: u32) -> Oscillator {
    Oscillator::new(2.0, rate(hz), Waveform::Sine).unwrap()
}
fn renderer(frames: usize, channels: ChannelCount) -> OutputRenderer {
    OutputRenderer::new(oscillator(8), graph(frames, channels, 8)).unwrap()
}
fn assert_samples(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        assert!((a - e).abs() <= 1e-5, "sample {i}: expected {e}, got {a}");
    }
}

#[test]
fn graph_exposes_compiled_configuration() {
    let g = graph(13, ChannelCount::Stereo, 44_100);
    assert_eq!(g.block_frames(), 13);
    assert_eq!(g.channels(), ChannelCount::Stereo);
    assert_eq!(g.sample_rate(), rate(44_100));
}

#[test]
fn renderer_exposes_configuration() {
    let r = renderer(7, ChannelCount::Stereo);
    assert_eq!(r.block_frames(), 7);
    assert_eq!(r.channels(), ChannelCount::Stereo);
    assert_eq!(r.sample_rate(), rate(8));
}

#[test]
fn constructor_rejects_mismatched_sample_rate() {
    let result = OutputRenderer::new(oscillator(16), graph(4, ChannelCount::Mono, 8));
    assert!(
        matches!(result, Err(OutputError::SampleRateMismatch { expected, actual }) if expected == rate(8) && actual == rate(16))
    );
}

#[test]
fn exact_block_mono() {
    let mut r = renderer(4, ChannelCount::Mono);
    let mut out = [99.; 4];
    r.fill(&mut out).unwrap();
    assert_samples(&out, &[0., 1., 0., -1.]);
}

#[test]
fn smaller_callbacks_preserve_unconsumed_samples() {
    let mut r = renderer(8, ChannelCount::Mono);
    let mut a = [99.; 3];
    let mut b = [99.; 2];
    let mut c = [99.; 3];
    r.fill(&mut a).unwrap();
    r.fill(&mut b).unwrap();
    r.fill(&mut c).unwrap();
    assert_samples(&a, &[0., 1., 0.]);
    assert_samples(&b, &[-1., 0.]);
    assert_samples(&c, &[1., 0., -1.]);
}

#[test]
fn callback_can_span_multiple_blocks() {
    let mut r = renderer(3, ChannelCount::Mono);
    let mut a = [99.; 11];
    let mut b = [99.; 5];
    r.fill(&mut a).unwrap();
    r.fill(&mut b).unwrap();
    assert_samples(&a, &[0., 1., 0., -1., 0., 1., 0., -1., 0., 1., 0.]);
    assert_samples(&b, &[-1., 0., 1., 0., -1.]);
}

#[test]
fn stereo_callbacks_preserve_frame_alignment() {
    let mut r = renderer(3, ChannelCount::Stereo);
    let mut a = [99.; 4];
    let mut b = [99.; 10];
    r.fill(&mut a).unwrap();
    r.fill(&mut b).unwrap();
    assert_samples(&a, &[0., 0., 1., 1.]);
    assert_samples(&b, &[0., 0., -1., -1., 0., 0., 1., 1., 0., 0.]);
}

#[test]
fn empty_callback_preserves_cached_state() {
    let mut r = renderer(3, ChannelCount::Mono);
    let mut a = [0.; 1];
    r.fill(&mut a).unwrap();
    r.fill(&mut []).unwrap();
    let mut b = [99.; 3];
    r.fill(&mut b).unwrap();
    assert_samples(&b, &[1., 0., -1.]);
}

#[test]
fn incomplete_stereo_frame_is_silenced_without_advancing() {
    let mut r = renderer(3, ChannelCount::Stereo);
    let mut first = [99.; 2];
    r.fill(&mut first).unwrap();
    let mut invalid = [99.; 3];
    assert!(matches!(
        r.fill(&mut invalid),
        Err(OutputError::IncompleteFrame {
            samples: 3,
            channels: ChannelCount::Stereo
        })
    ));
    assert_eq!(invalid, [0.; 3]);
    let mut next = [99.; 4];
    r.fill(&mut next).unwrap();
    assert_samples(&next, &[1., 1., 0., 0.]);
}

struct Counter {
    calls: Arc<AtomicUsize>,
    frame: usize,
}
impl AudioProcessor for Counter {
    fn process(&mut self, b: &mut AudioBuffer) -> Result<(), ProcessError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let c = b.channels().count();
        for frame in b.samples_mut().chunks_exact_mut(c) {
            frame.fill(self.frame as f32 / 64.);
            self.frame += 1;
        }
        Ok(())
    }
    fn reset(&mut self) {
        self.frame = 0;
    }
}
fn processor_graph<P: AudioProcessor + 'static>(
    p: P,
    frames: usize,
    channels: ChannelCount,
) -> AudioGraph {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let node = b.add_processor(p);
    b.connect(input, node).unwrap();
    b.compile(node, frames, channels, rate(8)).unwrap()
}

#[test]
fn graph_runs_only_when_cache_is_exhausted() {
    let calls = Arc::new(AtomicUsize::new(0));
    let g = processor_graph(
        Counter {
            calls: calls.clone(),
            frame: 0,
        },
        4,
        ChannelCount::Mono,
    );
    let mut r = OutputRenderer::new(oscillator(8), g).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    r.fill(&mut []).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let mut a = [99.; 1];
    let mut b = [99.; 3];
    let mut c = [99.; 5];
    r.fill(&mut a).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    r.fill(&mut b).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    r.fill(&mut c).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    assert_samples(&a, &[0.]);
    assert_samples(&b, &[1. / 64., 2. / 64., 3. / 64.]);
    assert_samples(&c, &[4. / 64., 5. / 64., 6. / 64., 7. / 64., 8. / 64.]);
}

#[test]
fn reset_discards_cache_and_resets_graph_state() {
    let calls = Arc::new(AtomicUsize::new(0));
    let g = processor_graph(
        Counter {
            calls: calls.clone(),
            frame: 0,
        },
        4,
        ChannelCount::Mono,
    );
    let mut r = OutputRenderer::new(oscillator(8), g).unwrap();
    r.fill(&mut [0.; 3]).unwrap();
    r.reset();
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let mut out = [99.; 5];
    r.fill(&mut out).unwrap();
    assert_samples(&out, &[0., 1. / 64., 2. / 64., 3. / 64., 4. / 64.]);
}

#[test]
fn reset_restores_oscillator_phase() {
    let mut r = renderer(3, ChannelCount::Mono);
    r.fill(&mut [0.; 2]).unwrap();
    r.reset();
    let mut out = [99.; 4];
    r.fill(&mut out).unwrap();
    assert_samples(&out, &[0., 1., 0., -1.]);
}

struct UnsafeValues;
impl AudioProcessor for UnsafeValues {
    fn process(&mut self, b: &mut AudioBuffer) -> Result<(), ProcessError> {
        let values = [2., -2., 0.25, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
        for (i, sample) in b.samples_mut().iter_mut().enumerate() {
            *sample = values[i % values.len()];
        }
        Ok(())
    }
}

#[test]
fn device_boundary_clamps_finite_samples_and_silences_nonfinite_samples() {
    let g = processor_graph(UnsafeValues, 6, ChannelCount::Mono);
    let mut r = OutputRenderer::new(oscillator(8), g).unwrap();
    let mut out = [99.; 6];
    r.fill(&mut out).unwrap();
    assert_samples(&out, &[1., -1., 0.25, 0., 0., 0.]);
}

struct FailOnSecond {
    calls: usize,
}
impl AudioProcessor for FailOnSecond {
    fn process(&mut self, b: &mut AudioBuffer) -> Result<(), ProcessError> {
        self.calls += 1;
        if self.calls == 2 {
            b.fill(99.);
            return Err(ProcessError::SampleRateMismatch {
                expected: rate(16),
                actual: rate(8),
            });
        }
        Ok(())
    }
}

#[test]
fn failed_block_silences_whole_callback_and_next_call_recovers() {
    let g = processor_graph(FailOnSecond { calls: 0 }, 3, ChannelCount::Mono);
    let mut r = OutputRenderer::new(oscillator(8), g).unwrap();
    let mut out = [99.; 5]; // first block succeeds; second fails
    let error = r.fill(&mut out).unwrap_err();
    assert!(
        matches!(&error, OutputError::Graph(GraphError::Processing { source: ProcessError::SampleRateMismatch { expected, actual }, .. }) if *expected == rate(16) && *actual == rate(8))
    );
    assert_eq!(out, [0.; 5]);
    assert!(std::error::Error::source(&error).is_some());
    let mut next = [99.; 3];
    r.fill(&mut next).unwrap();
    // The failed render already advanced the oscillator: samples 6, 7, 8.
    assert_samples(&next, &[0., -1., 0.]);
}

#[test]
fn real_gain_and_graph_are_applied_before_output() {
    use resonance::dsp::Gain;
    let g = processor_graph(Gain::new(0.25).unwrap(), 3, ChannelCount::Stereo);
    let mut r = OutputRenderer::new(oscillator(8), g).unwrap();
    let mut out = [99.; 8];
    r.fill(&mut out).unwrap();
    assert_samples(&out, &[0., 0., 0.25, 0.25, 0., 0., -0.25, -0.25]);
}

#[test]
fn public_error_and_send_contracts() {
    fn require_error<T: std::error::Error>() {}
    fn require_send<T: Send>() {}
    require_error::<OutputError>();
    require_send::<OutputRenderer>();
    let e = OutputError::IncompleteFrame {
        samples: 1,
        channels: ChannelCount::Stereo,
    };
    assert!(!e.to_string().trim().is_empty());
}
