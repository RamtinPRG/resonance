//! Step 5: DSP effects, state, and public API contracts.
use resonance::audio::{AudioBuffer, ChannelCount, SampleRate};
use resonance::dsp::{
    AudioProcessor, Clipper, Delay, EffectError, Gain, LowPassFilter, Oscillator, OscillatorError,
    ProcessError, ProcessorChain, Waveform,
};

fn rate(hz: u32) -> SampleRate {
    SampleRate::new(hz).unwrap()
}

fn buffer(samples: &[f32], channels: ChannelCount, hz: u32) -> AudioBuffer {
    match AudioBuffer::from_samples(samples.to_vec(), channels, rate(hz)) {
        Ok(b) => b,
        Err(_) => panic!("invalid test fixture"),
    }
}

fn mono(samples: &[f32]) -> AudioBuffer {
    buffer(samples, ChannelCount::Mono, 48_000)
}

fn assert_samples(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        assert!((a - e).abs() <= 1e-5, "sample {i}: expected {e}, got {a}");
    }
}

#[test]
fn gain_scales_both_channels_without_clipping() {
    let mut gain = Gain::new(2.0).unwrap();
    let mut b = buffer(&[0.5, -0.75, 2.0, -3.0], ChannelCount::Stereo, 44_100);
    let ptr = b.samples().as_ptr();
    gain.process(&mut b).unwrap();
    assert_samples(b.samples(), &[1.0, -1.5, 4.0, -6.0]);
    assert_eq!(b.samples().as_ptr(), ptr);
    assert_eq!(b.channels(), ChannelCount::Stereo);
    assert_eq!(b.sample_rate(), rate(44_100));
    assert_eq!(b.frame_count(), 2);
}

#[test]
fn zero_and_unity_gain() {
    let mut b = mono(&[-2.0, 0.5, 1.0]);
    Gain::new(1.0).unwrap().process(&mut b).unwrap();
    assert_samples(b.samples(), &[-2.0, 0.5, 1.0]);
    Gain::new(0.0).unwrap().process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.0; 3]);
}

#[test]
fn decibel_conversion() {
    for (db, linear) in [(0.0, 1.0), (20.0, 10.0), (-20.0, 0.1), (6.0206, 2.0)] {
        let mut gain = Gain::from_db(db).unwrap();
        let mut b = mono(&[1.0]);
        gain.process(&mut b).unwrap();
        assert_samples(b.samples(), &[linear]);
        assert_samples(&[gain.linear()], &[linear]);
    }
}

#[test]
fn invalid_gain_and_db_rejected() {
    for g in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(Gain::new(g).is_err());
    }
    for db in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1000.0] {
        assert!(Gain::from_db(db).is_err());
    }
}

#[test]
fn gain_update_and_reset() {
    let mut g = Gain::new(2.0).unwrap();
    assert!(g.set_linear(-1.0).is_err());
    assert_eq!(g.linear(), 2.0);
    g.set_linear(0.5).unwrap();
    g.reset();
    let mut b = mono(&[2.0, -4.0]);
    g.process(&mut b).unwrap();
    assert_samples(b.samples(), &[1.0, -2.0]);
}

#[test]
fn clipper_symmetric_and_preserves_in_range_samples() {
    let mut c = Clipper::new(0.5).unwrap();
    let mut b = buffer(
        &[-2.0, -0.5, -0.25, 0.0, 0.25, 0.5, 2.0, 3.0],
        ChannelCount::Stereo,
        48_000,
    );
    c.process(&mut b).unwrap();
    assert_samples(b.samples(), &[-0.5, -0.5, -0.25, 0.0, 0.25, 0.5, 0.5, 0.5]);
    assert_eq!(b.frame_count(), 4);
}

#[test]
fn clipper_threshold_can_exceed_unity() {
    let mut c = Clipper::new(2.0).unwrap();
    let mut b = mono(&[-3.0, 1.5, 3.0]);
    c.process(&mut b).unwrap();
    assert_samples(b.samples(), &[-2.0, 1.5, 2.0]);
}

#[test]
fn clipper_validation_and_updates() {
    for t in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(Clipper::new(t).is_err());
    }
    let mut c = Clipper::new(1.0).unwrap();
    assert!(c.set_threshold(0.0).is_err());
    assert_eq!(c.threshold(), 1.0);
    c.set_threshold(0.25).unwrap();
    c.reset();
    let mut b = mono(&[1.0, -1.0]);
    c.process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.25, -0.25]);
}

fn delay(frames: usize, channels: ChannelCount, feedback: f32, wet: f32) -> Delay {
    Delay::new(frames, channels, rate(48_000), feedback, wet).unwrap()
}

#[test]
fn pure_delay_shifts_impulse_by_frames() {
    let mut d = delay(3, ChannelCount::Mono, 0.0, 1.0);
    let mut b = mono(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn feedback_produces_geometric_echoes() {
    let mut d = delay(2, ChannelCount::Mono, 0.5, 1.0);
    let mut b = mono(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    d.process(&mut b).unwrap();
    assert_samples(
        b.samples(),
        &[0.0, 0.0, 1.0, 0.0, 0.5, 0.0, 0.25, 0.0, 0.125],
    );
}

#[test]
fn negative_feedback_alternates_echo_sign() {
    let mut d = delay(1, ChannelCount::Mono, -0.5, 1.0);
    let mut b = mono(&[1.0, 0.0, 0.0, 0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.0, 1.0, -0.5, 0.25]);
}

#[test]
fn dry_wet_mix_and_dry_history() {
    let mut d = delay(1, ChannelCount::Mono, 0.0, 0.25);
    let mut b = mono(&[2.0, 4.0, 0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[1.5, 3.5, 1.0]);
    d.set_wet(0.0).unwrap();
    let mut b = mono(&[6.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[6.0]);
    d.set_wet(1.0).unwrap();
    let mut b = mono(&[0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[6.0]);
}

#[test]
fn delay_stereo_channels_independent() {
    let mut d = delay(2, ChannelCount::Stereo, 0.5, 1.0);
    let mut b = buffer(
        &[1.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ChannelCount::Stereo,
        48_000,
    );
    d.process(&mut b).unwrap();
    assert_samples(
        b.samples(),
        &[0.0, 0.0, 0.0, 0.0, 1.0, -2.0, 0.0, 0.0, 0.5, -1.0],
    );
}

#[test]
fn delay_chunking_preserves_history_and_wraps() {
    let input = [1.0, -2.0, 3.0, 0.0, 0.5, 0.0, 1.0, 0.0, -1.0, 2.0];
    let mut a = delay(3, ChannelCount::Mono, 0.25, 0.75);
    let mut b = delay(3, ChannelCount::Mono, 0.25, 0.75);
    let mut whole = mono(&input);
    a.process(&mut whole).unwrap();
    let mut chunked = Vec::new();
    for chunk in input.chunks(2) {
        let mut block = mono(chunk);
        b.process(&mut block).unwrap();
        chunked.extend_from_slice(block.samples());
    }
    assert_samples(&chunked, whole.samples());
}

#[test]
fn delay_reset_clears_state_not_configuration() {
    let mut d = delay(2, ChannelCount::Mono, 0.5, 1.0);
    d.process(&mut mono(&[1.0, 2.0, 3.0])).unwrap();
    d.reset();
    let mut b = mono(&[1.0, 0.0, 0.0, 0.0, 0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.0, 0.0, 1.0, 0.0, 0.5]);
}

#[test]
fn delay_configuration_validation() {
    let r = rate(48_000);
    let ch = ChannelCount::Mono;
    assert!(Delay::new(0, ch, r, 0.0, 1.0).is_err());
    assert!(Delay::new(usize::MAX / 2 + 1, ChannelCount::Stereo, r, 0.0, 1.0).is_err());
    for f in [
        -1.0,
        1.0,
        -1.1,
        1.1,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        assert!(Delay::new(2, ch, r, f, 1.0).is_err());
    }
    for w in [-0.1, 1.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(Delay::new(2, ch, r, 0.0, w).is_err());
    }
}

#[test]
fn delay_invalid_updates_preserve_configuration() {
    let mut d = delay(1, ChannelCount::Mono, 0.5, 1.0);
    assert!(d.set_feedback(1.0).is_err());
    assert!(d.set_wet(-1.0).is_err());
    let mut b = mono(&[1.0, 0.0, 0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.0, 1.0, 0.5]);
    d.set_feedback(0.0).unwrap();
    let mut b = mono(&[0.0, 0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.25, 0.0]);
}

#[test]
fn delay_rejects_mismatches_before_changing_buffer_or_state() {
    let mut d = delay(1, ChannelCount::Mono, 0.0, 1.0);
    d.process(&mut mono(&[2.0])).unwrap();
    let mut wrong_rate = buffer(&[3.0], ChannelCount::Mono, 44_100);
    assert!(
        matches!(d.process(&mut wrong_rate), Err(ProcessError::SampleRateMismatch { expected, actual }) if expected == rate(48_000) && actual == rate(44_100))
    );
    assert_samples(wrong_rate.samples(), &[3.0]);
    let mut wrong_ch = buffer(&[4.0, 5.0], ChannelCount::Stereo, 48_000);
    assert!(matches!(
        d.process(&mut wrong_ch),
        Err(ProcessError::ChannelCountMismatch {
            expected: ChannelCount::Mono,
            actual: ChannelCount::Stereo
        })
    ));
    assert_samples(wrong_ch.samples(), &[4.0, 5.0]);
    let mut b = mono(&[0.0]);
    d.process(&mut b).unwrap();
    assert_samples(b.samples(), &[2.0]);
}

fn low_pass(cutoff: f64, channels: ChannelCount) -> LowPassFilter {
    LowPassFilter::new(cutoff, channels, rate(48_000)).unwrap()
}

fn pole(cutoff: f64) -> f64 {
    (-std::f64::consts::TAU * cutoff / 48_000.0).exp()
}

#[test]
fn low_pass_impulse_matches_recurrence() {
    let mut lp = low_pass(1000.0, ChannelCount::Mono);
    let mut b = mono(&[1.0, 0.0, 0.0, 0.0, 0.0]);
    lp.process(&mut b).unwrap();
    let a = pole(1000.0);
    let expected: Vec<f32> = (0..5).map(|n| ((1.0 - a) * a.powi(n)) as f32).collect();
    assert_samples(b.samples(), &expected);
}

#[test]
fn low_pass_step_converges_to_dc() {
    let mut lp = low_pass(1000.0, ChannelCount::Mono);
    let mut b = mono(&[1.0; 256]);
    lp.process(&mut b).unwrap();
    let a = pole(1000.0);
    let expected: Vec<f32> = (1..=256).map(|n| (1.0 - a.powi(n)) as f32).collect();
    assert_samples(b.samples(), &expected);
}

#[test]
fn low_pass_stereo_state_is_independent() {
    let mut lp = low_pass(2000.0, ChannelCount::Stereo);
    let mut b = buffer(
        &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ChannelCount::Stereo,
        48_000,
    );
    lp.process(&mut b).unwrap();
    let a = pole(2000.0);
    assert_samples(
        b.samples(),
        &[
            (1.0 - a) as f32,
            0.0,
            ((1.0 - a) * a) as f32,
            0.0,
            ((1.0 - a) * a * a) as f32,
            0.0,
        ],
    );
}

#[test]
fn low_pass_chunking_and_reset() {
    let input = [1.0, -1.0, 2.0, 0.0, 0.5, 1.0];
    let mut a = low_pass(700.0, ChannelCount::Mono);
    let mut b = low_pass(700.0, ChannelCount::Mono);
    let mut whole = mono(&input);
    a.process(&mut whole).unwrap();
    let mut chunked = Vec::new();
    for chunk in input.chunks(2) {
        let mut block = mono(chunk);
        b.process(&mut block).unwrap();
        chunked.extend_from_slice(block.samples());
    }
    assert_samples(&chunked, whole.samples());
    b.reset();
    let mut after = mono(&input);
    b.process(&mut after).unwrap();
    assert_samples(after.samples(), whole.samples());
}

#[test]
fn low_pass_cutoff_validation_and_update_preserves_history() {
    for cutoff in [
        -1.0,
        0.0,
        24_000.0,
        25_000.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(LowPassFilter::new(cutoff, ChannelCount::Mono, rate(48_000)).is_err());
    }
    let mut lp = low_pass(1000.0, ChannelCount::Mono);
    lp.process(&mut mono(&[1.0])).unwrap();
    assert!(lp.set_cutoff(0.0).is_err());
    assert_eq!(lp.cutoff(), 1000.0);
    lp.set_cutoff(2000.0).unwrap();
    assert_eq!(lp.cutoff(), 2000.0);
    let mut b = mono(&[0.0]);
    lp.process(&mut b).unwrap();
    assert_samples(b.samples(), &[((1.0 - pole(1000.0)) * pole(2000.0)) as f32]);
}

#[test]
fn low_pass_mismatch_preserves_state() {
    let mut lp = low_pass(1000.0, ChannelCount::Mono);
    lp.process(&mut mono(&[1.0])).unwrap();
    let mut wrong = buffer(&[2.0], ChannelCount::Mono, 44_100);
    assert!(matches!(
        lp.process(&mut wrong),
        Err(ProcessError::SampleRateMismatch { .. })
    ));
    assert_samples(wrong.samples(), &[2.0]);
    let mut wrong = buffer(&[2.0, 3.0], ChannelCount::Stereo, 48_000);
    assert!(matches!(
        lp.process(&mut wrong),
        Err(ProcessError::ChannelCountMismatch { .. })
    ));
    assert_samples(wrong.samples(), &[2.0, 3.0]);
    let mut b = mono(&[0.0]);
    lp.process(&mut b).unwrap();
    let a = pole(1000.0);
    assert_samples(b.samples(), &[((1.0 - a) * a) as f32]);
}

#[test]
fn effects_support_empty_buffers_and_preserve_storage() {
    let mut effects: Vec<Box<dyn AudioProcessor>> = vec![
        Box::new(Gain::new(2.0).unwrap()),
        Box::new(Clipper::new(0.5).unwrap()),
        Box::new(delay(1, ChannelCount::Mono, 0.0, 1.0)),
        Box::new(low_pass(1000.0, ChannelCount::Mono)),
    ];
    for effect in &mut effects {
        effect.process(&mut mono(&[])).unwrap();
        let mut b = mono(&[1.0, 0.0, -1.0]);
        let ptr = b.samples().as_ptr();
        effect.process(&mut b).unwrap();
        assert_eq!(b.samples().as_ptr(), ptr);
        assert_eq!(b.frame_count(), 3);
        assert_eq!(b.sample_rate(), rate(48_000));
        assert_eq!(b.channels(), ChannelCount::Mono);
    }
}

#[test]
fn effects_compose_with_oscillator_and_chain() {
    let mut osc = Oscillator::new(12_000.0, rate(48_000), Waveform::Square).unwrap();
    let mut b = AudioBuffer::new(4, ChannelCount::Stereo, rate(48_000));
    osc.render(&mut b).unwrap();
    let mut chain = ProcessorChain::new();
    chain.push(Gain::new(2.0).unwrap());
    chain.push(Clipper::new(0.5).unwrap());
    chain.push(delay(1, ChannelCount::Stereo, 0.0, 1.0));
    chain.process(&mut b).unwrap();
    assert_samples(b.samples(), &[0.0, 0.0, 0.5, 0.5, 0.5, 0.5, -0.5, -0.5]);
}

#[test]
fn public_error_contracts_and_oscillator_setter_regression() {
    fn require_error<T: std::error::Error>() {}
    require_error::<EffectError>();
    require_error::<ProcessError>();
    let result: Result<Gain, EffectError> = Gain::new(-1.0);
    assert!(result.is_err());
    let mut osc = Oscillator::new(440.0, rate(48_000), Waveform::Sine).unwrap();
    let result: Result<(), OscillatorError> = osc.set_waveform(Waveform::Pulse { duty_cycle: 0.0 });
    assert!(result.is_err());
}
