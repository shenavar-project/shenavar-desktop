//! The notification sounds: an old punch clock taking a card (the default), the secret room's
//! others (1405/08/23), or the user's own file. Played in the background with the OS's own
//! means (Windows: `PlaySound` from memory; macOS: `afplay`; Linux: `pw-play`, `paplay` or
//! `aplay`, whichever exists). Never fails the caller: if nothing can play it, it is logged and
//! skipped.
//!
//! Every sound played is a 16-bit PCM WAV: the built-in ones are made so, and a user's file is
//! turned into one when it is picked (`import`), so the volume scaling and every player work the
//! same on each OS.

use std::path::{Path, PathBuf};

/// The punch clock, 16-bit mono WAV.
pub static PUNCH: &[u8] = include_bytes!("../punch.wav");

/// The built-in sounds. All are generated (scripts/make-punch-sound.py,
/// scripts/make-retro-sounds.py), so none is a copy of a game's or anyone's sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// The punch clock.
    Punch,
    /// A bright three-step pickup.
    Coin,
    /// A sharp "!" stab.
    Alert,
    /// A climbing arpeggio.
    Secret,
    /// A rising, wobbling sweep.
    PowerUp,
    /// A soft rolled chime.
    Lotus,
}

impl Preset {
    pub const ALL: [Preset; 6] = [
        Preset::Punch,
        Preset::Coin,
        Preset::Alert,
        Preset::Secret,
        Preset::PowerUp,
        Preset::Lotus,
    ];

    /// The name config.toml stores (`Config::sound`).
    pub fn id(self) -> &'static str {
        match self {
            Preset::Punch => "punch",
            Preset::Coin => "coin",
            Preset::Alert => "alert",
            Preset::Secret => "secret",
            Preset::PowerUp => "powerup",
            Preset::Lotus => "lotus",
        }
    }

    pub fn from_id(id: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn wav(self) -> &'static [u8] {
        match self {
            Preset::Punch => PUNCH,
            Preset::Coin => include_bytes!("../coin.wav"),
            Preset::Alert => include_bytes!("../alert.wav"),
            Preset::Secret => include_bytes!("../secret.wav"),
            Preset::PowerUp => include_bytes!("../powerup.wav"),
            Preset::Lotus => include_bytes!("../lotus.wav"),
        }
    }
}

/// What a notification plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    Preset(Preset),
    /// A WAV `import` wrote. Its file name stands for its content (`custom_name`), so a new
    /// pick never plays an old copy.
    Custom(PathBuf),
}

impl Default for Sound {
    fn default() -> Self {
        Sound::Preset(Preset::Punch)
    }
}

impl Sound {
    /// The sound's bytes: built in, or read from its file.
    fn bytes(&self) -> std::io::Result<std::borrow::Cow<'static, [u8]>> {
        match self {
            Sound::Preset(p) => Ok(p.wav().into()),
            Sound::Custom(path) => Ok(std::fs::read(path)?.into()),
        }
    }

    /// Names the copies at each volume: the preset's id, or the custom file's stem.
    fn key(&self) -> String {
        match self {
            Sound::Preset(p) => p.id().to_string(),
            Sound::Custom(path) => path
                .file_stem()
                .map_or_else(|| "custom".into(), |s| s.to_string_lossy().into_owned()),
        }
    }
}

/// The punch clock at `volume` percent (1..=100) of its recorded level.
pub fn scaled(volume: u8) -> Vec<u8> {
    scale(PUNCH, volume)
}

/// `wav` (16-bit PCM) at `volume` percent (1..=100) of its level: its samples scaled.
pub fn scale(wav: &[u8], volume: u8) -> Vec<u8> {
    let volume = volume.clamp(1, 100);
    let mut wav = wav.to_vec();
    if volume == 100 {
        return wav;
    }
    // Walk the RIFF chunks to "data"; everything before it is the header.
    let mut at = 12;
    while at + 8 <= wav.len() {
        let len = u32::from_le_bytes(wav[at + 4..at + 8].try_into().expect("4 bytes")) as usize;
        if &wav[at..at + 4] == b"data" {
            let end = (at + 8 + len).min(wav.len());
            for s in wav[at + 8..end].as_chunks_mut::<2>().0 {
                let v = i32::from(i16::from_le_bytes(*s)) * i32::from(volume) / 100;
                *s = (v as i16).to_le_bytes();
            }
            break;
        }
        at += 8 + len + (len & 1);
    }
    wav
}

/// Writes `sound` at `volume` to `dir` (once; the external players need a file) and returns its
/// path: one file per sound and volume.
pub fn file_in(dir: &Path, sound: &Sound, volume: u8) -> std::io::Result<PathBuf> {
    let volume = volume.clamp(1, 100);
    let key = sound.key();
    let path = dir.join(format!("{key}-{volume}.wav"));
    let bytes = sound.bytes()?;
    let current = std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64);
    if !current {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{key}-{volume}.wav.tmp"));
        std::fs::write(&tmp, scale(&bytes, volume))?;
        std::fs::rename(tmp, &path)?;
    }
    Ok(path)
}

/// Plays `sound` at `volume` percent without waiting for it. `dir` holds the files the players
/// read.
pub fn play(dir: &Path, sound: &Sound, volume: u8) {
    if let Err(e) = play_inner(dir, sound, volume) {
        tracing::warn!(error = %e, "notification sound not played");
    }
}

/// One leaked buffer per sound and volume used (a handful at most), so each outlives its
/// playback.
#[cfg(windows)]
fn buffer(sound: &Sound, volume: u8) -> std::io::Result<&'static [u8]> {
    use std::sync::Mutex;
    static CACHE: Mutex<Vec<(String, u8, &'static [u8])>> = Mutex::new(Vec::new());
    let key = sound.key();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, b)) = cache.iter().find(|(k, v, _)| *k == key && *v == volume) {
        return Ok(b);
    }
    let b: &'static [u8] = scale(&sound.bytes()?, volume).leak();
    cache.push((key, volume, b));
    Ok(b)
}

#[cfg(windows)]
fn play_inner(_dir: &Path, sound: &Sound, volume: u8) -> std::io::Result<()> {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    use windows::core::PCWSTR;
    let wav = buffer(sound, volume.clamp(1, 100))?;
    // SAFETY: with SND_MEMORY the "name" is the WAV in memory; `wav` is 'static, so it
    // outlives the asynchronous playback.
    let ok = unsafe {
        PlaySoundW(
            PCWSTR(wav.as_ptr().cast()),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        )
    };
    if ok.as_bool() {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(not(windows))]
fn play_inner(dir: &Path, sound: &Sound, volume: u8) -> std::io::Result<()> {
    let path = file_in(dir, sound, volume)?;
    let players: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("afplay", &[])]
    } else {
        &[("pw-play", &[]), ("paplay", &[]), ("aplay", &["-q"])]
    };
    let mut last = None;
    for (cmd, args) in players {
        match std::process::Command::new(cmd)
            .args(*args)
            .arg(&path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                // Reaped in the background, so no zombie is left behind.
                std::thread::spawn(move || child.wait());
                return Ok(());
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no player")))
}

/// The longest a user's sound plays: the rest is cut, with a short fade.
pub const MAX_SECONDS: u32 = 10;

/// The biggest file `import` takes.
pub const MAX_IMPORT_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("the file is over {} MB", MAX_IMPORT_BYTES / 1024 / 1024)]
    TooBig,
    #[error("not a sound this can read: {0}")]
    Unreadable(String),
    #[error("the file has no sound in it")]
    Silent,
}

/// A user's sound file (WAV, MP3, OGG Vorbis, FLAC, AIFF, M4A/AAC; `extension` helps tell which)
/// as a 16-bit mono WAV at its own sample rate, at most `MAX_SECONDS` long. Decoded once, here,
/// so playing it needs nothing more than the built-in sounds do.
pub fn import(bytes: &[u8], extension: Option<&str>) -> Result<Vec<u8>, ImportError> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    if bytes.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::TooBig);
    }
    let bad = |e: Error| ImportError::Unreadable(e.to_string());
    let source = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(bytes.to_vec())),
        Default::default(),
    );
    let mut hint = Hint::new();
    if let Some(e) = extension {
        hint.with_extension(e);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(bad)?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or(ImportError::Silent)?;
    let track_id = track.id;
    let rate = track
        .codec_params
        .sample_rate
        .filter(|r| (4_000..=192_000).contains(r))
        .ok_or_else(|| ImportError::Unreadable("no usable sample rate".into()))?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(bad)?;
    let max = (rate * MAX_SECONDS) as usize;
    let mut mono: Vec<f32> = Vec::new();
    while mono.len() < max {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(bad(e)),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged packet is skipped, as players do.
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(bad(e)),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let mut samples = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        samples.copy_interleaved_ref(decoded);
        mono.extend(
            samples
                .samples()
                .chunks(channels)
                .map(|f| f.iter().sum::<f32>() / channels as f32),
        );
    }
    let cut = mono.len() > max;
    mono.truncate(max);
    if mono.iter().all(|s| s.abs() < 1e-4) {
        return Err(ImportError::Silent);
    }
    if cut {
        // A cut sound fades out over its last 50 ms instead of clicking off.
        let fade = (rate as usize / 20).min(mono.len());
        let n = mono.len();
        for (i, s) in mono[n - fade..].iter_mut().enumerate() {
            *s *= 1.0 - i as f32 / fade as f32;
        }
    }
    Ok(wav16(&mono, rate))
}

/// Mono samples in −1..1 as a 16-bit PCM WAV.
fn wav16(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// The file name a picked sound is kept under: its content's hash, so a new pick is a new file
/// (and new copies at each volume), never an old copy played by mistake.
pub fn custom_name(wav: &[u8]) -> String {
    // FNV-1a: no cryptography needed, only a different name for different content.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in wav {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("custom-{h:016x}.wav")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_wav16(wav: &[u8]) -> bool {
        &wav[..4] == b"RIFF"
            && &wav[8..12] == b"WAVE"
            && u16::from_le_bytes([wav[20], wav[21]]) == 1
            && u16::from_le_bytes([wav[34], wav[35]]) == 16
    }

    #[test]
    fn every_built_in_sound_is_a_short_16_bit_wav() {
        for p in Preset::ALL {
            let wav = p.wav();
            assert!(is_wav16(wav), "{p:?}");
            assert!(wav.len() < 100_000, "{p:?}: keep it small");
            assert_eq!(Preset::from_id(p.id()), Some(p));
        }
        assert_eq!(Preset::from_id("mario"), None);
    }

    fn peak(wav: &[u8]) -> i32 {
        // The generator writes a plain 44-byte header.
        wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|s| i32::from(i16::from_le_bytes(*s)).abs())
            .max()
            .unwrap()
    }

    #[test]
    fn volume_scales_the_samples() {
        assert_eq!(scaled(100), PUNCH);
        let half = scaled(50);
        assert_eq!(half.len(), PUNCH.len());
        assert_eq!(&half[..44], &PUNCH[..44], "the header is kept");
        let (full, half) = (peak(PUNCH), peak(&half));
        assert!((full / 2 - half).abs() <= 1, "{full} → {half}");
    }

    #[test]
    fn each_sound_and_volume_has_its_own_file_written_once() {
        let dir = tempfile::tempdir().unwrap();
        let punch = Sound::default();
        let path = file_in(dir.path(), &punch, 100).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), PUNCH);
        assert_eq!(
            std::fs::read(file_in(dir.path(), &punch, 40).unwrap()).unwrap(),
            scaled(40)
        );
        let coin = file_in(dir.path(), &Sound::Preset(Preset::Coin), 100).unwrap();
        assert_ne!(coin, path, "another sound, another file");
        assert_eq!(std::fs::read(&coin).unwrap(), Preset::Coin.wav());
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(file_in(dir.path(), &punch, 100).unwrap(), path);
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            modified
        );
    }

    #[test]
    fn a_picked_sound_plays_from_its_own_file() {
        let dir = tempfile::tempdir().unwrap();
        let wav = import(Preset::Lotus.wav(), Some("wav")).unwrap();
        let name = custom_name(&wav);
        assert_ne!(name, custom_name(Preset::Coin.wav()));
        let kept = dir.path().join(&name);
        std::fs::write(&kept, &wav).unwrap();
        let played = file_in(dir.path(), &Sound::Custom(kept), 60).unwrap();
        assert!(
            played
                .to_string_lossy()
                .contains(name.trim_end_matches(".wav"))
        );
        assert_eq!(std::fs::read(played).unwrap(), scale(&wav, 60));
    }
}
