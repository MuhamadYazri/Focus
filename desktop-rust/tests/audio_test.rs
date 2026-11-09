use focus_desktop::service::audio::DesktopAudioEngine;

#[test]
fn test_harmonic_chime_generation() {
    let wav_bytes = DesktopAudioEngine::generate_harmonic_chime_wav(0.6);
    assert!(!wav_bytes.is_empty());
    // WAV header check: "RIFF" and "WAVE"
    assert_eq!(&wav_bytes[0..4], b"RIFF");
    assert_eq!(&wav_bytes[8..12], b"WAVE");
}
