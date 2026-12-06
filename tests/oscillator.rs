//! Public API and behavior tests for the Step 3 oscillator.
use resonance::audio::{AudioBuffer, ChannelCount, Sample, SampleRate};
use resonance::dsp::{Oscillator, OscillatorError, Waveform};

fn rate(hz: u32) -> SampleRate {
    SampleRate::new(hz).unwrap()
}

fn osc(waveform: Waveform) -> Oscillator {
    Oscillator::new(2.0, rate(8), waveform).unwrap()
}

fn assert_close(actual: Sample, expected: Sample) {
    assert!(
        (actual - expected).abs() <= 1e-5,
        "expected {expected}, got {actual}"
    );
}

fn assert_samples(actual: &[Sample], expected: &[Sample]) {
    assert_eq!(actual.len(), expected.len());
    for (&a, &e) in actual.iter().zip(expected) {
        assert_close(a, e);
    }
}

#[test]
fn sine_cycle() {
    let mut oscillator = osc(Waveform::Sine);
    let mut samples = [0.0; 8];
    oscillator.fill_buffer(&mut samples);
    assert_samples(&samples, &[0.0, 1.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0]);
}

#[test]
fn square_cycle() {
    let mut oscillator = osc(Waveform::Square);
    let mut samples = [0.0; 4];
    oscillator.fill_buffer(&mut samples);
    assert_samples(&samples, &[1.0, 1.0, -1.0, -1.0]);
}

#[test]
fn triangle_cycle() {
    let mut oscillator = osc(Waveform::Triangle);
    let mut samples = [0.0; 4];
    oscillator.fill_buffer(&mut samples);
    assert_samples(&samples, &[-1.0, 0.0, 1.0, 0.0]);
}

#[test]
fn sawtooth_cycle() {
    let mut oscillator = osc(Waveform::Sawtooth);
    let mut samples = [0.0; 4];
    oscillator.fill_buffer(&mut samples);
    assert_samples(&samples, &[-1.0, -0.5, 0.0, 0.5]);
}

#[test]
fn pulse_duty_cycles() {
    for (duty_cycle, expected) in [
        (0.25, [1.0, -1.0, -1.0, -1.0]),
        (0.5, [1.0, 1.0, -1.0, -1.0]),
        (0.75, [1.0, 1.0, 1.0, -1.0]),
    ] {
        let mut oscillator = osc(Waveform::Pulse { duty_cycle });
        let mut samples = [0.0; 4];
        oscillator.fill_buffer(&mut samples);
        assert_samples(&samples, &expected);
    }
}

#[test]
fn invalid_frequencies_are_rejected() {
    for frequency in [
        -1.0,
        24_000.0,
        25_000.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(Oscillator::new(frequency, rate(48_000), Waveform::Sine).is_err());
    }
    assert!(Oscillator::new(23_999.0, rate(48_000), Waveform::Sine).is_ok());
}

#[test]
fn zero_frequency_is_valid_and_holds_phase() {
    let mut oscillator = osc(Waveform::Sine);
    assert_close(oscillator.next_sample(), 0.0);
    oscillator.set_frequency(0.0).unwrap();
    for _ in 0..10 {
        assert_close(oscillator.next_sample(), 1.0);
    }
    let mut dc = Oscillator::new(0.0, rate(8), Waveform::Square).unwrap();
    assert_close(dc.next_sample(), 1.0);
    assert_close(dc.next_sample(), 1.0);
}

#[test]
fn invalid_pulse_duties_are_rejected() {
    for duty_cycle in [
        -0.1,
        0.0,
        1.0,
        1.1,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(Oscillator::new(1.0, rate(8), Waveform::Pulse { duty_cycle }).is_err());
    }
}

#[test]
fn getters_report_configuration() {
    let oscillator = osc(Waveform::Triangle);
    assert_eq!(oscillator.frequency(), 2.0);
    assert_eq!(oscillator.sample_rate(), rate(8));
    assert_eq!(oscillator.waveform(), Waveform::Triangle);
}

#[test]
fn changing_frequency_preserves_phase() {
    let mut oscillator = osc(Waveform::Sine);
    assert_close(oscillator.next_sample(), 0.0);
    oscillator.set_frequency(1.0).unwrap();
    assert_eq!(oscillator.frequency(), 1.0);
    assert_close(oscillator.next_sample(), 1.0);
    assert_close(oscillator.next_sample(), std::f32::consts::FRAC_1_SQRT_2);
    assert_close(oscillator.next_sample(), 0.0);
}

#[test]
fn invalid_frequency_update_preserves_state() {
    let mut oscillator = osc(Waveform::Sine);
    oscillator.next_sample();
    for invalid in [-1.0, 4.0, f64::NAN, f64::INFINITY] {
        assert!(oscillator.set_frequency(invalid).is_err());
        assert_eq!(oscillator.frequency(), 2.0);
    }
    assert_close(oscillator.next_sample(), 1.0);
    assert_close(oscillator.next_sample(), 0.0);
}

#[test]
fn changing_waveform_preserves_phase() {
    let mut oscillator = osc(Waveform::Sine);
    oscillator.next_sample();
    oscillator.set_waveform(Waveform::Sawtooth).unwrap();
    assert_eq!(oscillator.waveform(), Waveform::Sawtooth);
    assert_close(oscillator.next_sample(), -0.5);
    assert_close(oscillator.next_sample(), 0.0);
}

#[test]
fn invalid_waveform_update_preserves_state() {
    let mut oscillator = osc(Waveform::Triangle);
    oscillator.next_sample();
    for duty_cycle in [0.0, 1.0, f64::NAN, f64::INFINITY] {
        assert!(
            oscillator
                .set_waveform(Waveform::Pulse { duty_cycle })
                .is_err()
        );
        assert_eq!(oscillator.waveform(), Waveform::Triangle);
    }
    assert_close(oscillator.next_sample(), 0.0);
    assert_close(oscillator.next_sample(), 1.0);
}

#[test]
fn reset_restores_initial_phase_but_keeps_configuration() {
    let mut oscillator = osc(Waveform::Square);
    oscillator.set_frequency(1.0).unwrap();
    oscillator.set_waveform(Waveform::Sawtooth).unwrap();
    oscillator.next_sample();
    oscillator.next_sample();
    oscillator.reset();
    assert_eq!(oscillator.frequency(), 1.0);
    assert_eq!(oscillator.waveform(), Waveform::Sawtooth);
    assert_eq!(oscillator.sample_rate(), rate(8));
    assert_close(oscillator.next_sample(), -1.0);
    assert_close(oscillator.next_sample(), -0.75);
}

#[test]
fn chunked_generation_matches_single_block() {
    let mut a = Oscillator::new(440.0, rate(48_000), Waveform::Sine).unwrap();
    let mut b = Oscillator::new(440.0, rate(48_000), Waveform::Sine).unwrap();
    let mut single = [0.0; 1000];
    let mut chunked = [0.0; 1000];
    a.fill_buffer(&mut single);
    for chunk in chunked.chunks_mut(127) {
        b.fill_buffer(chunk);
    }
    assert_samples(&chunked, &single);
    assert_close(a.next_sample(), b.next_sample());
}

#[test]
fn empty_slice_does_not_advance_phase() {
    let mut oscillator = osc(Waveform::Sawtooth);
    oscillator.next_sample();
    oscillator.fill_buffer(&mut []);
    assert_close(oscillator.next_sample(), -0.5);
}

#[test]
fn sine_remains_accurate_over_many_cycles() {
    let mut oscillator = Oscillator::new(440.0, rate(48_000), Waveform::Sine).unwrap();
    for n in 0..96_000 {
        let expected = (std::f64::consts::TAU * 440.0 * f64::from(n) / 48_000.0).sin() as Sample;
        assert_close(oscillator.next_sample(), expected);
    }
}

#[test]
fn render_mono_overwrites_buffer_and_advances_phase() {
    let mut oscillator = osc(Waveform::Sine);
    let mut buffer = AudioBuffer::new(3, ChannelCount::Mono, rate(8));
    buffer.fill(99.0);
    oscillator.render(&mut buffer).unwrap();
    assert_samples(buffer.samples(), &[0.0, 1.0, 0.0]);
    assert_eq!(buffer.frame_count(), 3);
    assert_eq!(buffer.channels(), ChannelCount::Mono);
    assert_eq!(buffer.sample_rate(), rate(8));
    assert_close(oscillator.next_sample(), -1.0);
}

#[test]
fn render_stereo_advances_once_per_frame() {
    let mut oscillator = osc(Waveform::Sine);
    let mut buffer = AudioBuffer::new(3, ChannelCount::Stereo, rate(8));
    buffer.fill(99.0);
    oscillator.render(&mut buffer).unwrap();
    assert_samples(buffer.samples(), &[0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
    assert_eq!(buffer.frame_count(), 3);
    assert_eq!(buffer.channels(), ChannelCount::Stereo);
    assert_eq!(buffer.sample_rate(), rate(8));
    assert_close(oscillator.next_sample(), -1.0);
}

#[test]
fn render_rejects_mismatched_rate_without_mutating_state() {
    let mut oscillator = osc(Waveform::Sine);
    oscillator.next_sample();
    let mut buffer = AudioBuffer::new(3, ChannelCount::Stereo, rate(16));
    buffer.fill(0.75);
    assert!(oscillator.render(&mut buffer).is_err());
    assert_samples(buffer.samples(), &[0.75; 6]);
    assert_close(oscillator.next_sample(), 1.0);
}

#[test]
fn rendering_empty_buffer_does_not_advance_phase() {
    let mut oscillator = osc(Waveform::Sawtooth);
    let mut buffer = AudioBuffer::new(0, ChannelCount::Stereo, rate(8));
    oscillator.render(&mut buffer).unwrap();
    assert!(buffer.is_empty());
    assert_close(oscillator.next_sample(), -1.0);
    let mut wrong_rate = AudioBuffer::new(0, ChannelCount::Mono, rate(16));
    assert!(oscillator.render(&mut wrong_rate).is_err());
}

#[test]
fn public_error_and_waveform_traits() {
    fn require_error<T: std::error::Error>() {}
    fn require_waveform<T: std::fmt::Debug + Clone + Copy + PartialEq>() {}
    require_error::<OscillatorError>();
    require_waveform::<Waveform>();
    let result: Result<Oscillator, OscillatorError> =
        Oscillator::new(-1.0, rate(8), Waveform::Sine);
    match result {
        Err(error) => assert!(!error.to_string().trim().is_empty()),
        Ok(_) => panic!("negative frequency was accepted"),
    }
}
