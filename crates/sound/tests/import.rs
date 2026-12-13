//! A user's own sound file becomes a 16-bit mono WAV the players all take.

use sound::{ImportError, MAX_SECONDS, Preset, import};

fn header(wav: &[u8]) -> (u16, u16, u32, u16, usize) {
    let u16_at = |i: usize| u16::from_le_bytes([wav[i], wav[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes(wav[i..i + 4].try_into().unwrap());
    (
        u16_at(20),
        u16_at(22),
        u32_at(24),
        u16_at(34),
        u32_at(40) as usize / 2,
    )
}

#[test]
fn mp3_and_ogg_become_16_bit_mono_wav() {
    for (file, ext, rate, seconds) in [
        ("tests/beep.mp3", "mp3", 44_100, 0.4),
        ("tests/beep.ogg", "ogg", 48_000, 0.3),
    ] {
        let wav = import(&std::fs::read(file).unwrap(), Some(ext)).unwrap();
        let (format, channels, r, bits, samples) = header(&wav);
        assert_eq!((format, channels, r, bits), (1, 1, rate, 16), "{file}");
        let got = samples as f64 / f64::from(rate);
        assert!((got - seconds).abs() < 0.08, "{file}: {got} s");
    }
}

/// Wrongly named, the content still tells.
#[test]
fn the_extension_is_only_a_hint() {
    let wav = import(&std::fs::read("tests/beep.mp3").unwrap(), Some("wav")).unwrap();
    assert_eq!(header(&wav).1, 1);
}

/// A stereo 8-bit WAV of 12 seconds: mixed to mono, made 16-bit, cut to `MAX_SECONDS`.
#[test]
fn a_long_stereo_wav_is_mixed_and_cut() {
    let rate = 8_000u32;
    let frames = rate * 12;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&8u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(frames * 2).to_le_bytes());
    for i in 0..frames {
        let v = (128.0 + 100.0 * (i as f64 * 0.3).sin()) as u8;
        wav.extend_from_slice(&[v, v]);
    }
    let out = import(&wav, Some("wav")).unwrap();
    let (format, channels, r, bits, samples) = header(&out);
    assert_eq!((format, channels, r, bits), (1, 1, rate, 16));
    assert_eq!(samples, (rate * MAX_SECONDS) as usize);
    let last = i16::from_le_bytes([out[out.len() - 2], out[out.len() - 1]]);
    assert!(last.abs() < 200, "faded out, not clicked off: {last}");
}

#[test]
fn not_a_sound_is_refused() {
    assert!(matches!(
        import(b"this is not audio at all, just text", Some("mp3")),
        Err(ImportError::Unreadable(_))
    ));
    assert!(matches!(
        import(&vec![0u8; sound::MAX_IMPORT_BYTES + 1], None),
        Err(ImportError::TooBig)
    ));
}

#[test]
fn a_built_in_wav_imports_as_itself() {
    let wav = import(Preset::Coin.wav(), Some("wav")).unwrap();
    assert_eq!(wav.len(), Preset::Coin.wav().len());
}
