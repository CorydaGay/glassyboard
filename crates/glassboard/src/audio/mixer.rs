use crate::audio::decoder::DecodedAudio;
use crate::library::storage::RoutingMode;
use crossbeam_channel::Receiver;
use parking_lot::{Mutex, RwLock};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct PlayCommand {
    pub sound_id: String,
    pub audio: Arc<DecodedAudio>,
    pub volume: f32,
}

#[derive(Clone)]
pub enum MixerCommand {
    Play(PlayCommand),
    Stop(String),
    StopAll,
}

#[derive(Debug, Clone)]
pub struct RuntimeAudioParams {
    pub routing_enabled: bool,
    pub routing_mode: RoutingMode,
    pub master_volume: f32,
    pub local_soundboard_volume: f32,
    pub vmic_soundboard_volume: f32,
    pub real_mic_volume: f32,
    pub muted: bool,
}

pub type SharedRuntimeParams = Arc<RwLock<RuntimeAudioParams>>;
pub type ActiveProgressMap = Arc<Mutex<HashMap<String, f32>>>;

struct ActiveVoice {
    sound_id: String,
    audio: Arc<DecodedAudio>,
    volume: f32,
    frame_pos: f64,
    step_per_out_frame: f64,
}

pub struct VoiceMixer {
    voices: Vec<ActiveVoice>,
    out_sample_rate: u32,
    cmd_rx: Receiver<MixerCommand>,
    progress_reporter: Option<ActiveProgressMap>,
    report_counter: u32,
}

impl VoiceMixer {
    pub fn new(out_sample_rate: u32, cmd_rx: Receiver<MixerCommand>, progress_reporter: Option<ActiveProgressMap>) -> Self {
        Self { voices: Vec::with_capacity(16), out_sample_rate: out_sample_rate.max(1), cmd_rx, progress_reporter, report_counter: 0 }
    }

    pub fn drain_commands(&mut self) {
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            match cmd {
                MixerCommand::Play(play) => {
                    self.voices.retain(|v| v.sound_id != play.sound_id);
                    let step = play.audio.sample_rate as f64 / self.out_sample_rate as f64;
                    self.voices.push(ActiveVoice {
                        sound_id: play.sound_id, audio: play.audio,
                        volume: play.volume.clamp(0.0, 2.0), frame_pos: 0.0, step_per_out_frame: step,
                    });
                }
                MixerCommand::Stop(id) => self.voices.retain(|v| v.sound_id != id),
                MixerCommand::StopAll => self.voices.clear(),
            }
        }
    }

    #[inline]
    pub fn next_stereo_frame(&mut self) -> (f32, f32) {
        let (mut l_sum, mut r_sum) = (0.0_f32, 0.0_f32);
        let mut i = 0;
        while i < self.voices.len() {
            let v = &mut self.voices[i];
            let s = &v.audio.samples_stereo;
            let total_frames = s.len() / 2;
            let idx = v.frame_pos as usize;
            if idx >= total_frames { self.voices.swap_remove(i); continue; }
            let frac = (v.frame_pos - idx as f64) as f32;
            let nxt = (idx + 1).min(total_frames - 1);
            let l = s[idx * 2] + (s[nxt * 2] - s[idx * 2]) * frac;
            let r = s[idx * 2 + 1] + (s[nxt * 2 + 1] - s[idx * 2 + 1]) * frac;
            l_sum += l * v.volume;
            r_sum += r * v.volume;
            v.frame_pos += v.step_per_out_frame;
            i += 1;
        }
        (l_sum, r_sum)
    }

    pub fn maybe_publish_progress(&mut self) {
        let Some(ref map) = self.progress_reporter else { return; };
        self.report_counter = self.report_counter.wrapping_add(1);
        if self.report_counter % 4 != 0 { return; }
        if let Some(mut guard) = map.try_lock() {
            guard.clear();
            for v in &self.voices {
                let total = (v.audio.samples_stereo.len() / 2).max(1) as f64;
                guard.insert(v.sound_id.clone(), (v.frame_pos / total).clamp(0.0, 1.0) as f32);
            }
        }
    }
}

#[inline]
pub fn soft_limit(sample: f32) -> f32 {
    if sample.abs() <= 0.85 { sample } else { (sample * 1.15).tanh() * 0.98 }
}
