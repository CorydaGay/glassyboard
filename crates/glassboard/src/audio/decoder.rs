use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub samples_stereo: Vec<f32>,
    pub sample_rate: u32,
    pub duration_secs: f32,
}

pub fn is_supported_audio_ext(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("wav" | "mp3" | "flac")
    )
}

pub fn decode_audio_file(path: &Path) -> Result<DecodedAudio, String> {
    if !path.is_file() { return Err(format!("Audio file not found: {}", path.display())); }
    if !is_supported_audio_ext(path) {
        return Err("Unsupported format. Please select a WAV, MP3, or FLAC file.".into());
    }
    let file = File::open(path).map_err(|e| format!("Cannot open audio file: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) { hint.with_extension(ext); }

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Unreadable or corrupted audio file: {e}"))?;
    let mut format = probed.format;
    let track = format.tracks().iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found in file.".to_string())?;
    let track_id = track.id;
    let mut detected_rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unsupported audio codec: {e}"))?;

    let mut stereo: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(SymphoniaError::ResetRequired) => { decoder.reset(); continue; }
            Err(_) => break,
        };
        if packet.track_id() != track_id { continue; }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                detected_rate = spec.rate;
                let channels = spec.channels.count().max(1);
                let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                sample_buf.copy_interleaved_refs(decoded);
                let data = sample_buf.samples();
                if channels == 1 {
                    stereo.reserve(data.len() * 2);
                    for &s in data { stereo.push(s); stereo.push(s); }
                } else if channels == 2 {
                    stereo.extend_from_slice(data);
                } else {
                    for frame in data.chunks_exact(channels) {
                        stereo.push(frame[0]);
                        stereo.push(frame[1]);
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }
    if stereo.is_empty() {
        return Err("Audio file decoded to 0 samples (file may be empty or corrupted).".into());
    }
    let duration_secs = (stereo.len() / 2) as f32 / detected_rate.max(1) as f32;
    Ok(DecodedAudio { samples_stereo: stereo, sample_rate: detected_rate, duration_secs })
}

pub fn generate_test_chime(sample_rate: u32) -> DecodedAudio {
    let duration = 0.65_f32;
    let total_frames = (sample_rate as f32 * duration) as usize;
    let mut stereo = Vec::with_capacity(total_frames * 2);
    for i in 0..total_frames {
        let t = i as f32 / sample_rate as f32;
        let freq = if t < 0.22 { 523.25 } else { 659.25 };
        let env = (1.0 - (t / duration)).powf(1.6) * (t * 45.0).min(1.0);
        let tone = ((2.0 * std::f32::consts::PI * freq * t).sin() * 0.7
            + (2.0 * std::f32::consts::PI * (freq * 2.0) * t).sin() * 0.2) * env * 0.45;
        stereo.push(tone);
        stereo.push(tone);
    }
    DecodedAudio { samples_stereo: stereo, sample_rate, duration_secs: duration }
}
