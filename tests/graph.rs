//! Step 6: graph construction, compilation, routing and state contracts.
use resonance::audio::{AudioBuffer, ChannelCount, SampleRate};
use resonance::dsp::{
    AudioGraph, AudioProcessor, Clipper, Delay, Gain, GraphBuilder, GraphError, NodeId, Oscillator,
    ProcessError, ProcessorChain, Waveform,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

fn rate(hz: u32) -> SampleRate {
    SampleRate::new(hz).unwrap()
}
fn mono(samples: &[f32]) -> AudioBuffer {
    buffer(samples, ChannelCount::Mono, 48_000)
}
fn buffer(samples: &[f32], channels: ChannelCount, hz: u32) -> AudioBuffer {
    match AudioBuffer::from_samples(samples.to_vec(), channels, rate(hz)) {
        Ok(b) => b,
        Err(_) => panic!("invalid test fixture"),
    }
}
fn compile(builder: GraphBuilder, output: NodeId, frames: usize) -> AudioGraph {
    builder
        .compile(output, frames, ChannelCount::Mono, rate(48_000))
        .unwrap()
}
fn connect(builder: &mut GraphBuilder, from: NodeId, to: NodeId) {
    builder.connect(from, to).unwrap();
}
struct Identity;
impl AudioProcessor for Identity {
    fn process(&mut self, _: &mut AudioBuffer) -> Result<(), ProcessError> {
        Ok(())
    }
}
struct Add(f32);
impl AudioProcessor for Add {
    fn process(&mut self, b: &mut AudioBuffer) -> Result<(), ProcessError> {
        for s in b.samples_mut() {
            *s += self.0;
        }
        Ok(())
    }
}
#[derive(Default)]
struct Counter(u32);
impl AudioProcessor for Counter {
    fn process(&mut self, b: &mut AudioBuffer) -> Result<(), ProcessError> {
        let c = b.channels().count();
        for frame in b.samples_mut().chunks_exact_mut(c) {
            for s in frame {
                *s += self.0 as f32;
            }
            self.0 += 1;
        }
        Ok(())
    }
    fn reset(&mut self) {
        self.0 = 0;
    }
}
struct Spy(Arc<AtomicUsize>);
impl AudioProcessor for Spy {
    fn process(&mut self, _: &mut AudioBuffer) -> Result<(), ProcessError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}
struct FailOnce(bool);
impl AudioProcessor for FailOnce {
    fn process(&mut self, b: &mut AudioBuffer) -> Result<(), ProcessError> {
        if !self.0 {
            self.0 = true;
            b.fill(99.0);
            Err(ProcessError::SampleRateMismatch {
                expected: rate(44_100),
                actual: b.sample_rate(),
            })
        } else {
            Ok(())
        }
    }
    fn reset(&mut self) {
        self.0 = false;
    }
}

#[test]
fn input_alone_is_identity() {
    let b = GraphBuilder::new();
    let input = b.input();
    let mut g = compile(b, input, 3);
    let mut audio = mono(&[1.0, -2.0, 0.25]);
    let ptr = audio.samples().as_ptr();
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[1.0, -2.0, 0.25]);
    assert_eq!(audio.samples().as_ptr(), ptr);
    g.reset();
}

#[test]
fn serial_graph_executes_in_dependency_order_not_creation_order() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let output = b.add_processor(Add(1.0));
    let gain = b.add_processor(Gain::new(2.0).unwrap());
    connect(&mut b, gain, output);
    connect(&mut b, input, gain);
    let mut g = compile(b, output, 3);
    let mut audio = mono(&[1.0, -2.0, 0.5]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[3.0, -3.0, 2.0]);
}

#[test]
fn parallel_branches_sum_before_processing_without_clipping() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Gain::new(2.0).unwrap());
    let c = b.add_processor(Gain::new(3.0).unwrap());
    let out = b.add_processor(Add(1.0));
    for (from, to) in [(input, a), (input, c), (a, out), (c, out)] {
        connect(&mut b, from, to);
    }
    let mut g = compile(b, out, 3);
    let mut audio = mono(&[1.0, -2.0, 0.5]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[6.0, -9.0, 3.5]);
}

#[test]
fn direct_input_and_processed_branch_can_mix() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let gain = b.add_processor(Gain::new(2.0).unwrap());
    let out = b.add_processor(Identity);
    for (from, to) in [(input, out), (input, gain), (gain, out)] {
        connect(&mut b, from, to);
    }
    let mut g = compile(b, out, 2);
    let mut audio = mono(&[1.0, -0.5]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[3.0, -1.5]);
}

#[test]
fn fan_out_runs_shared_stateful_node_exactly_once_per_block() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let counter = b.add_processor(Counter::default());
    let a = b.add_processor(Identity);
    let c = b.add_processor(Identity);
    let out = b.add_processor(Identity);
    for (from, to) in [
        (input, counter),
        (counter, a),
        (counter, c),
        (a, out),
        (c, out),
    ] {
        connect(&mut b, from, to);
    }
    let mut g = compile(b, out, 2);
    let mut audio = mono(&[0.0; 2]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[0.0, 2.0]);
    audio.clear();
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[4.0, 6.0]);
}

#[test]
fn fan_out_preserves_original_signal_for_other_branches() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Gain::new(0.0).unwrap());
    let c = b.add_processor(Identity);
    let out = b.add_processor(Identity);
    for (from, to) in [(input, a), (input, c), (a, out), (c, out)] {
        connect(&mut b, from, to);
    }
    let mut g = compile(b, out, 2);
    let mut audio = mono(&[0.75, -1.0]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[0.75, -1.0]);
}

#[test]
fn mixing_order_follows_connection_insertion_order() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Add(1e20));
    let c = b.add_processor(Add(1.0));
    let d = b.add_processor(Add(-1e20));
    let out = b.add_processor(Identity);
    for n in [a, c, d] {
        connect(&mut b, input, n);
    }
    for n in [a, d, c] {
        connect(&mut b, n, out);
    }
    let mut g = compile(b, out, 1);
    let mut audio = mono(&[0.0]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[1.0]);
}

#[test]
fn stereo_graph_preserves_channel_order_and_metadata() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Gain::new(2.0).unwrap());
    let out = b.add_processor(Identity);
    for (from, to) in [(input, a), (input, out), (a, out)] {
        connect(&mut b, from, to);
    }
    let mut g = b
        .compile(out, 2, ChannelCount::Stereo, rate(44_100))
        .unwrap();
    let mut audio = buffer(&[1.0, 0.25, -2.0, 0.5], ChannelCount::Stereo, 44_100);
    let ptr = audio.samples().as_ptr();
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[3.0, 0.75, -6.0, 1.5]);
    assert_eq!(audio.samples().as_ptr(), ptr);
    assert_eq!(audio.frame_count(), 2);
    assert_eq!(audio.channels(), ChannelCount::Stereo);
    assert_eq!(audio.sample_rate(), rate(44_100));
}

#[test]
fn scratch_buffers_do_not_leak_previous_block_into_mix() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Identity);
    let c = b.add_processor(Identity);
    let out = b.add_processor(Identity);
    for (from, to) in [(input, a), (input, c), (a, out), (c, out)] {
        connect(&mut b, from, to);
    }
    let mut g = compile(b, out, 2);
    for (input, expected) in [
        ([1.0, 2.0], [2.0, 4.0]),
        ([0.0, 0.0], [0.0, 0.0]),
        ([-1.0, 3.0], [-2.0, 6.0]),
    ] {
        let mut audio = mono(&input);
        g.process(&mut audio).unwrap();
        assert_eq!(audio.samples(), &expected);
    }
}

#[test]
fn reset_reaches_all_nodes_and_preserves_topology() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Counter::default());
    let c = b.add_processor(Counter::default());
    connect(&mut b, input, a);
    connect(&mut b, a, c);
    let mut g = compile(b, c, 3);
    let mut audio = mono(&[0.0; 3]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[0.0, 2.0, 4.0]);
    audio.clear();
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[6.0, 8.0, 10.0]);
    g.reset();
    audio.clear();
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[0.0, 2.0, 4.0]);
}

#[test]
fn duplicate_edge_rejected_without_changing_graph() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let out = b.add_processor(Identity);
    connect(&mut b, input, out);
    assert!(b.connect(input, out).is_err());
    let mut g = compile(b, out, 1);
    let mut audio = mono(&[2.0]);
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[2.0]);
}

#[test]
fn incoming_edge_to_external_input_is_rejected() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let out = b.add_processor(Identity);
    assert!(b.connect(out, input).is_err());
    connect(&mut b, input, out);
    let mut g = compile(b, out, 1);
    g.process(&mut mono(&[1.0])).unwrap();
}

#[test]
fn out_of_range_node_ids_are_rejected() {
    let mut other = GraphBuilder::new();
    let _a = other.add_processor(Identity);
    let _b = other.add_processor(Identity);
    let foreign = other.add_processor(Identity);
    let mut b = GraphBuilder::new();
    let input = b.input();
    let out = b.add_processor(Identity);
    assert!(b.connect(input, foreign).is_err());
    assert!(b.connect(foreign, out).is_err());
    connect(&mut b, input, out);
    assert!(
        b.compile(foreign, 1, ChannelCount::Mono, rate(48_000))
            .is_err()
    );
}

#[test]
fn multi_node_cycle_is_rejected_at_compile_time() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Identity);
    let c = b.add_processor(Identity);
    let out = b.add_processor(Identity);
    for (from, to) in [(input, a), (a, c), (c, a), (c, out)] {
        connect(&mut b, from, to);
    }
    assert!(b.compile(out, 1, ChannelCount::Mono, rate(48_000)).is_err());
}

#[test]
fn self_loop_is_rejected() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Identity);
    connect(&mut b, input, a);
    // Either an immediate self-loop error or compile-time rejection is valid.
    if b.connect(a, a).is_ok() {
        assert!(b.compile(a, 1, ChannelCount::Mono, rate(48_000)).is_err());
    }
}

#[test]
fn disconnected_processor_is_rejected() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let orphan = b.add_processor(Identity);
    let out = b.add_processor(Identity);
    connect(&mut b, input, out);
    connect(&mut b, orphan, out);
    assert!(b.compile(out, 1, ChannelCount::Mono, rate(48_000)).is_err());
}

#[test]
fn dead_end_processor_is_rejected() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let a = b.add_processor(Identity);
    let out = b.add_processor(Identity);
    connect(&mut b, input, a);
    connect(&mut b, input, out);
    assert!(b.compile(out, 1, ChannelCount::Mono, rate(48_000)).is_err());
}

#[test]
fn zero_and_overflowing_block_sizes_are_rejected() {
    for (frames, channels) in [
        (0, ChannelCount::Mono),
        (usize::MAX / 2 + 1, ChannelCount::Stereo),
        (
            isize::MAX as usize / std::mem::size_of::<f32>() + 1,
            ChannelCount::Mono,
        ),
    ] {
        let mut b = GraphBuilder::new();
        let input = b.input();
        let out = b.add_processor(Identity);
        connect(&mut b, input, out);
        assert!(b.compile(out, frames, channels, rate(48_000)).is_err());
    }
}

#[test]
fn metadata_mismatch_preserves_buffer_and_processor_state() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let out = b.add_processor(Counter::default());
    connect(&mut b, input, out);
    let mut g = compile(b, out, 2);
    let mut valid = mono(&[0.0; 2]);
    g.process(&mut valid).unwrap();
    assert_eq!(valid.samples(), &[0.0, 1.0]);
    for mut bad in [
        mono(&[7.0]),
        mono(&[7.0; 3]),
        mono(&[]),
        buffer(&[7.0; 4], ChannelCount::Stereo, 48_000),
        buffer(&[7.0; 2], ChannelCount::Mono, 44_100),
    ] {
        let original = bad.samples().to_vec();
        assert!(g.process(&mut bad).is_err());
        assert_eq!(bad.samples(), original.as_slice());
    }
    valid.clear();
    g.process(&mut valid).unwrap();
    assert_eq!(valid.samples(), &[2.0, 3.0]);
}

#[test]
fn processing_error_identifies_node_preserves_caller_and_stops_downstream() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let counter = b.add_processor(Counter::default());
    let failure = b.add_processor(FailOnce(false));
    let calls = Arc::new(AtomicUsize::new(0));
    let out = b.add_processor(Spy(calls.clone()));
    for (from, to) in [(input, counter), (counter, failure), (failure, out)] {
        connect(&mut b, from, to);
    }
    let mut g = compile(b, out, 2);
    let mut audio = mono(&[3.0, 4.0]);
    let error = g.process(&mut audio).unwrap_err();
    assert!(
        matches!(error, GraphError::Processing { node, source: ProcessError::SampleRateMismatch { expected, actual } } if node == failure && expected == rate(44_100) && actual == rate(48_000))
    );
    assert_eq!(audio.samples(), &[3.0, 4.0]);
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    // No rollback of internal processor state; scratch is rebuilt on retry.
    g.process(&mut audio).unwrap();
    assert_eq!(audio.samples(), &[5.0, 7.0]);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
fn real_effects_delay_and_chain_compose_with_oscillator() {
    let mut b = GraphBuilder::new();
    let input = b.input();
    let mut chain = ProcessorChain::new();
    chain.push(Gain::new(2.0).unwrap());
    chain.push(Clipper::new(1.0).unwrap());
    let a = b.add_processor(chain);
    let delay = b.add_processor(Delay::new(1, ChannelCount::Mono, rate(8), 0.0, 1.0).unwrap());
    let out = b.add_processor(Identity);
    for (from, to) in [(input, a), (input, delay), (a, out), (delay, out)] {
        connect(&mut b, from, to);
    }
    let mut g = b.compile(out, 4, ChannelCount::Mono, rate(8)).unwrap();
    let mut osc = Oscillator::new(2.0, rate(8), Waveform::Sine).unwrap();
    let mut audio = AudioBuffer::new(4, ChannelCount::Mono, rate(8));
    osc.render(&mut audio).unwrap();
    g.process(&mut audio).unwrap();
    for (&actual, expected) in audio.samples().iter().zip([0.0, 1.0, 1.0, -1.0]) {
        assert!((actual - expected).abs() < 1e-5);
    }
}

#[test]
fn public_graph_types_and_error_contract() {
    fn require_id<T: Copy + Eq + std::hash::Hash + std::fmt::Debug>() {}
    fn require_send<T: Send>() {}
    fn require_error<T: std::error::Error>() {}
    require_id::<NodeId>();
    require_send::<AudioGraph>();
    require_error::<GraphError>();
    let mut b = GraphBuilder::new();
    let input = b.input();
    assert_eq!(input, b.input());
    assert_ne!(input, b.add_processor(Identity));
    let error = GraphError::Processing {
        node: input,
        source: ProcessError::SampleRateMismatch {
            expected: rate(8),
            actual: rate(16),
        },
    };
    assert!(!error.to_string().trim().is_empty());
    assert!(std::error::Error::source(&error).is_some());
}
