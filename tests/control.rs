//! Step 8A: hardware-independent, block-boundary control and gain automation.
use resonance::audio::{ChannelCount, SampleRate};
use resonance::dsp::{GraphBuilder, Oscillator, Waveform};
use resonance::io::{ControlCommand, ControlError, ControlHandle, OutputRenderer};

fn renderer(block: usize, channels: ChannelCount, waveform: Waveform, freq: f64) -> OutputRenderer {
    let rate = SampleRate::new(8).unwrap();
    let builder = GraphBuilder::new();
    let input = builder.input();
    let graph = builder.compile(input, block, channels, rate).unwrap();
    let osc = Oscillator::new(freq, rate, waveform).unwrap();
    OutputRenderer::new(osc, graph).unwrap()
}

fn controlled(
    block: usize,
    channels: ChannelCount,
    waveform: Waveform,
    freq: f64,
    capacity: usize,
) -> (OutputRenderer, ControlHandle) {
    let mut r = renderer(block, channels, waveform, freq);
    let handle = r.enable_control(capacity).unwrap();
    (r, handle)
}

fn close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        assert!((a - e).abs() <= 1e-5, "sample {i}: expected {e}, got {a}");
    }
}

fn gain(gain: f32, ramp_frames: usize) -> ControlCommand {
    ControlCommand::SetMasterGain { gain, ramp_frames }
}

#[test]
fn control_api_traits() {
    fn send<T: Send>() {}
    fn copy<T: Copy>() {}
    fn error<T: std::error::Error>() {}
    send::<ControlHandle>();
    send::<OutputRenderer>();
    copy::<ControlCommand>();
    error::<ControlError>();
}

#[test]
fn invalid_capacity_and_repeated_attachment() {
    let mut r = renderer(4, ChannelCount::Mono, Waveform::Square, 0.0);
    for capacity in [0, 4097, usize::MAX] {
        assert!(matches!(
            r.enable_control(capacity),
            Err(ControlError::InvalidCapacity)
        ));
    }
    let mut h = r.enable_control(1).unwrap();
    assert!(matches!(
        r.enable_control(2),
        Err(ControlError::AlreadyEnabled)
    ));
    h.send(gain(0.5, 0)).unwrap();
    let mut out = [0.0; 4];
    r.fill(&mut out).unwrap();
    close(&out, &[0.5; 4]);
}

#[test]
fn no_control_preserves_existing_output() {
    let mut r = renderer(3, ChannelCount::Mono, Waveform::Sine, 2.0);
    let mut out = [0.0; 5];
    r.fill(&mut out).unwrap();
    close(&out, &[0., 1., 0., -1., 0.]);
}

#[test]
fn bounded_queue_rejects_newest_and_recovers_space() {
    let (mut r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 2);
    h.send(gain(0.5, 0)).unwrap();
    h.send(gain(0.25, 0)).unwrap();
    assert!(matches!(
        h.send(gain(0.75, 0)),
        Err(ControlError::QueueFull)
    ));
    let mut out = [0.; 2];
    r.fill(&mut out).unwrap();
    close(&out, &[0.25; 2]);
    h.send(gain(0.75, 0)).unwrap();
    r.fill(&mut out).unwrap();
    close(&out, &[0.75; 2]);
}

#[test]
fn invalid_commands_do_not_consume_capacity() {
    let (mut r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 1);
    for f in [-1., 4., 8., f64::NAN, f64::INFINITY] {
        assert!(matches!(
            h.send(ControlCommand::SetFrequency(f)),
            Err(ControlError::Oscillator(_))
        ));
    }
    for d in [0., 1., -0.5, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            h.send(ControlCommand::SetWaveform(Waveform::Pulse {
                duty_cycle: d
            })),
            Err(ControlError::Oscillator(_))
        ));
    }
    for g in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert!(matches!(
            h.send(gain(g, 0)),
            Err(ControlError::InvalidGain(_))
        ));
    }
    h.send(gain(0.5, 0)).unwrap();
    let mut out = [0.; 2];
    r.fill(&mut out).unwrap();
    close(&out, &[0.5; 2]);
}

#[test]
fn frequency_update_waits_for_next_internal_block_and_preserves_phase() {
    let (mut r, mut h) = controlled(3, ChannelCount::Mono, Waveform::Sine, 2., 4);
    let mut first = [0.; 1];
    r.fill(&mut first).unwrap();
    close(&first, &[0.]);
    h.send(ControlCommand::SetFrequency(1.)).unwrap();
    let mut out = [0.; 5];
    r.fill(&mut out).unwrap();
    let s = std::f32::consts::FRAC_1_SQRT_2;
    close(&out, &[1., 0., -1., -s, 0.]);
}

#[test]
fn waveform_update_preserves_phase() {
    let (mut r, mut h) = controlled(1, ChannelCount::Mono, Waveform::Sine, 2., 4);
    let mut out = [0.; 1];
    r.fill(&mut out).unwrap();
    h.send(ControlCommand::SetWaveform(Waveform::Sawtooth))
        .unwrap();
    r.fill(&mut out).unwrap();
    close(&out, &[-0.5]);
}

#[test]
fn reset_command_resets_phase_and_keeps_settings() {
    let (mut r, mut h) = controlled(3, ChannelCount::Mono, Waveform::Sine, 2., 4);
    h.send(gain(0.5, 0)).unwrap();
    let mut out = [0.; 3];
    r.fill(&mut out).unwrap();
    close(&out, &[0., 0.5, 0.]);
    h.send(ControlCommand::SetFrequency(1.)).unwrap();
    h.send(ControlCommand::Reset).unwrap();
    r.fill(&mut out).unwrap();
    close(&out, &[0., std::f32::consts::FRAC_1_SQRT_2 * 0.5, 0.5]);
}

#[test]
fn gain_ramp_is_per_frame_and_spans_blocks() {
    let (mut r, mut h) = controlled(2, ChannelCount::Stereo, Waveform::Square, 0., 4);
    h.send(gain(0., 4)).unwrap();
    let mut a = [0.; 2];
    let mut b = [0.; 8];
    r.fill(&mut a).unwrap();
    r.fill(&mut b).unwrap();
    close(&a, &[0.75; 2]);
    close(&b, &[0.5, 0.5, 0.25, 0.25, 0., 0., 0., 0.]);
}

#[test]
fn interrupted_ramp_starts_at_last_generated_gain() {
    let (mut r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 4);
    h.send(gain(0., 4)).unwrap();
    let mut a = [0.; 2];
    r.fill(&mut a).unwrap();
    close(&a, &[0.75, 0.5]);
    h.send(gain(1., 2)).unwrap();
    r.fill(&mut a).unwrap();
    close(&a, &[0.75, 1.]);
}

#[test]
fn immediate_gain_replaces_active_ramp() {
    let (mut r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 4);
    h.send(gain(0., 4)).unwrap();
    let mut a = [0.; 2];
    r.fill(&mut a).unwrap();
    h.send(gain(0.125, 0)).unwrap();
    let mut out = [0.; 5];
    r.fill(&mut out).unwrap();
    close(&out, &[0.125; 5]);
}

#[test]
fn gain_changes_before_output_clipping() {
    use resonance::dsp::Gain;
    let rate = SampleRate::new(8).unwrap();
    let mut b = GraphBuilder::new();
    let input = b.input();
    let node = b.add_processor(Gain::new(2.).unwrap());
    b.connect(input, node).unwrap();
    let graph = b.compile(node, 2, ChannelCount::Mono, rate).unwrap();
    let osc = Oscillator::new(0., rate, Waveform::Square).unwrap();
    let mut r = OutputRenderer::new(osc, graph).unwrap();
    let mut h = r.enable_control(2).unwrap();
    h.send(gain(0.25, 0)).unwrap();
    let mut out = [0.; 2];
    r.fill(&mut out).unwrap();
    close(&out, &[0.5; 2]);
}

#[test]
fn command_processing_is_bounded_per_internal_block() {
    let (mut r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 40);
    for _ in 0..32 {
        h.send(gain(0.5, 0)).unwrap();
    }
    h.send(gain(0.25, 0)).unwrap();
    let mut out = [0.; 4];
    r.fill(&mut out).unwrap();
    close(&out, &[0.5, 0.5, 0.25, 0.25]);
}

#[test]
fn invalid_and_empty_callbacks_do_not_drain_commands() {
    let (mut r, mut h) = controlled(2, ChannelCount::Stereo, Waveform::Square, 0., 1);
    h.send(gain(0.5, 0)).unwrap();
    r.fill(&mut []).unwrap();
    let mut invalid = [99.; 3];
    assert!(r.fill(&mut invalid).is_err());
    close(&invalid, &[0.; 3]);
    assert!(matches!(
        h.send(gain(0.25, 0)),
        Err(ControlError::QueueFull)
    ));
    let mut out = [0.; 4];
    r.fill(&mut out).unwrap();
    close(&out, &[0.5; 4]);
}

#[test]
fn dropping_control_handle_keeps_pending_commands_and_playback() {
    let (mut r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 1);
    h.send(gain(0.5, 0)).unwrap();
    drop(h);
    let mut out = [0.; 5];
    r.fill(&mut out).unwrap();
    close(&out, &[0.5; 5]);
}

#[test]
fn dropping_renderer_reports_disconnection() {
    let (r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 1);
    drop(r);
    assert!(matches!(
        h.send(ControlCommand::Reset),
        Err(ControlError::Disconnected)
    ));
}

#[test]
fn commands_cross_thread_ownership_boundary() {
    let (mut r, mut h) = controlled(2, ChannelCount::Mono, Waveform::Square, 0., 2);
    let worker = std::thread::spawn(move || {
        h.send(gain(0.5, 0)).unwrap();
        h
    });
    let _handle = worker.join().unwrap();
    let mut out = [0.; 2];
    r.fill(&mut out).unwrap();
    close(&out, &[0.5; 2]);
}

#[test]
fn direct_reset_discards_cache_without_removing_control() {
    let (mut r, mut h) = controlled(3, ChannelCount::Mono, Waveform::Sine, 2., 2);
    let mut first = [0.; 1];
    r.fill(&mut first).unwrap();
    h.send(gain(0.5, 0)).unwrap();
    r.reset();
    let mut out = [0.; 3];
    r.fill(&mut out).unwrap();
    close(&out, &[0., 0.5, 0.]);
}
