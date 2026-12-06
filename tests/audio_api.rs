//! Compile-time and runtime checks of the public error/type contracts.
use resonance::audio::{
    AudioBuffer, AudioBufferError, ChannelCount, ChannelCountError, SampleRate, SampleRateError,
};

#[test]
fn error_types_are_public_and_match_api() {
    let rate_result: Result<SampleRate, SampleRateError> = SampleRate::new(0);
    assert!(rate_result.is_err());
    let channel_result: Result<ChannelCount, ChannelCountError> = ChannelCount::try_from(0);
    assert!(channel_result.is_err());
    let buffer_result: Result<AudioBuffer, AudioBufferError> =
        AudioBuffer::from_samples(vec![0.0], ChannelCount::Stereo, SampleRate::default());
    assert!(buffer_result.is_err());
}

#[test]
fn sample_rate_error_implements_standard_error() {
    fn require_error<T: std::error::Error>() {}
    require_error::<SampleRateError>();
    let error = SampleRate::new(0).expect_err("zero rate is invalid");
    assert!(!error.to_string().trim().is_empty());
}

#[test]
fn sample_rate_has_expected_value_traits() {
    fn require_traits<T: std::fmt::Debug + Clone + Copy + PartialEq + Eq + Default>() {}
    require_traits::<SampleRate>();
}
