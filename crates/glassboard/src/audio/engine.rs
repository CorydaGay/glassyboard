use crate::audio::decoder::{decode_audio_file, generate_test_chime, DecodedAudio};
use crate::audio::device_manager::find_output_device;
use crate::audio::mixer::{
    soft_limit, ActiveProgressMap, MixerCommand, PlayCommand, RuntimeAudioParams,
    SharedRuntimeParams, VoiceMixer,
};
use crate::library::storage::{AudioConfig, RoutingMode};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::{Mutex, RwLock};
use shared_bus::{
    MappedAudioBus, BUS_SAMPLE_RATE, MODE_MIC_AND_SOUNDBOARD, MODE_MIC_ONLY, MODE_SOUNDBOARD_ONLY,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct AudioStatus {
    pub local_device_active: Option<String>,
    pub apo_live: bool,
    pub last_error: Option<String>,
    pub active_progress: HashMap<String, f32>,
}

enum ManagerControl {
    Reconfigure(AudioConfig),
    DispatchMixer { cmd: MixerCommand, send_to_apo: bool },
}

pub struct AudioEngine {
    ctrl_tx: Sender<ManagerControl>,
    runtime_params: SharedRuntimeParams,
    status: Arc<RwLock<AudioStatus>>,
    progress_map: ActiveProgressMap,
    cache: Arc<Mutex<HashMap<String, Arc<DecodedAudio>>>>,
}

impl AudioEngine {
    pub fn new(initial_config: AudioConfig) -> Self {
        let (ctrl_tx, ctrl_rx) = unbounded::<ManagerControl>();
        let runtime_params = Arc::new(RwLock::new(RuntimeAudioParams {
            routing_enabled: initial_config.routing_enabled,
            routing_mode: initial_config.routing_mode,
            master_volume: initial_config.master_volume,
            local_soundboard_volume: initial_config.local_soundboard_volume,
            vmic_soundboard_volume: initial_config.vmic_soundboard_volume,
            real_mic_volume: initial_config.real_mic_volume,
            muted: initial_config.muted,
        }));
        let status = Arc::new(RwLock::new(AudioStatus::default()));
        let progress_map: ActiveProgressMap = Arc::new(Mutex::new(HashMap::new()));
        let cache = Arc::new(Mutex::new(HashMap::new()));

        let (p_cl, s_cl, pr_cl) = (Arc::clone(&runtime_params), Arc::clone(&status), Arc::clone(&progress_map));
        thread::Builder::new()
            .name("glassboard-audio-manager".into())
            .spawn(move || audio_manager_loop(initial_config, ctrl_rx, p_cl, s_cl, pr_cl))
            .expect("Failed to spawn audio manager thread");

        Self { ctrl_tx, runtime_params, status, progress_map, cache }
    }

    pub fn update_params(&self, c: &AudioConfig) {
        let mut p = self.runtime_params.write();
        p.routing_enabled = c.routing_enabled;
        p.routing_mode = c.routing_mode;
        p.master_volume = c.master_volume;
        p.local_soundboard_volume = c.local_soundboard_volume;
        p.vmic_soundboard_volume = c.vmic_soundboard_volume;
        p.real_mic_volume = c.real_mic_volume;
        p.muted = c.muted;
    }

    pub fn reconfigure_devices(&self, config: AudioConfig) {
        self.update_params(&config);
        let _ = self.ctrl_tx.send(ManagerControl::Reconfigure(config));
    }

    pub fn play_sound(&self, sound_id: String, path: String, volume: f32) {
        if let Some(decoded) = self.cache.lock().get(&path).cloned() {
            let _ = self.ctrl_tx.send(ManagerControl::DispatchMixer {
                cmd: MixerCommand::Play(PlayCommand { sound_id, audio: decoded, volume }),
                send_to_apo: true,
            });
            return;
        }
        let (tx, cache, status) = (self.ctrl_tx.clone(), Arc::clone(&self.cache), Arc::clone(&self.status));
        thread::spawn(move || match decode_audio_file(&PathBuf::from(&path)) {
            Ok(decoded) => {
                let arc = Arc::new(decoded);
                cache.lock().insert(path, Arc::clone(&arc));
                let _ = tx.send(ManagerControl::DispatchMixer {
                    cmd: MixerCommand::Play(PlayCommand { sound_id, audio: arc, volume }),
                    send_to_apo: true,
                });
            }
            Err(err) => { status.write().last_error = Some(err); }
        });
    }

    pub fn play_preview_local(&self, path: String) {
        let (tx, status) = (self.ctrl_tx.clone(), Arc::clone(&self.status));
        thread::spawn(move || match decode_audio_file(&PathBuf::from(&path)) {
            Ok(decoded) => {
                let _ = tx.send(ManagerControl::DispatchMixer {
                    cmd: MixerCommand::Play(PlayCommand {
                        sound_id: "__preview__".into(), audio: Arc::new(decoded), volume: 1.0,
                    }),
                    send_to_apo: false,
                });
            }
            Err(err) => { status.write().last_error = Some(err); }
        });
    }

    pub fn stop_preview(&self) {
        let _ = self.ctrl_tx.send(ManagerControl::DispatchMixer {
            cmd: MixerCommand::Stop("__preview__".into()), send_to_apo: false,
        });
    }

    pub fn play_test_chime(&self) {
        let _ = self.ctrl_tx.send(ManagerControl::DispatchMixer {
            cmd: MixerCommand::Play(PlayCommand {
                sound_id: "__test_chime__".into(), audio: Arc::new(generate_test_chime(BUS_SAMPLE_RATE)), volume: 1.0,
            }),
            send_to_apo: true,
        });
    }

    pub fn stop_sound(&self, id: &str) {
        let _ = self.ctrl_tx.send(ManagerControl::DispatchMixer { cmd: MixerCommand::Stop(id.into()), send_to_apo: true });
    }

    pub fn stop_all(&self) {
        let _ = self.ctrl_tx.send(ManagerControl::DispatchMixer { cmd: MixerCommand::StopAll, send_to_apo: true });
    }

    pub fn invalidate_cache(&self, path: &str) { self.cache.lock().remove(path); }

    pub fn status(&self) -> AudioStatus {
        let mut s = self.status.read().clone();
        s.active_progress = self.progress_map.lock().clone();
        s
    }
}

fn audio_manager_loop(
    initial_config: AudioConfig,
    ctrl_rx: Receiver<ManagerControl>,
    params: SharedRuntimeParams,
    status: Arc<RwLock<AudioStatus>>,
    progress_map: ActiveProgressMap,
) {
    let (apo_tx, apo_rx) = unbounded::<MixerCommand>();
    let (ap, as_) = (Arc::clone(&params), Arc::clone(&status));
    thread::Builder::new()
        .name("glassboard-apo-bus-feeder".into())
        .spawn(move || apo_bus_feeder_loop(apo_rx, ap, as_))
        .expect("Failed to spawn APO feeder thread");

    let (mut local_tx, mut local_stream) = setup_local_stream(&initial_config, &params, &status, &progress_map);
    while let Ok(msg) = ctrl_rx.recv() {
        match msg {
            ManagerControl::Reconfigure(cfg) => {
                drop(local_stream);
                let (ntx, nst) = setup_local_stream(&cfg, &params, &status, &progress_map);
                local_tx = ntx;
                local_stream = nst;
            }
            ManagerControl::DispatchMixer { cmd, send_to_apo } => {
                if let Some(ref tx) = local_tx { let _ = tx.send(cmd.clone()); }
                if send_to_apo { let _ = apo_tx.send(cmd); }
            }
        }
    }
}

fn apo_bus_feeder_loop(cmd_rx: Receiver<MixerCommand>, params: SharedRuntimeParams, status: Arc<RwLock<AudioStatus>>) {
    let mut mixer = VoiceMixer::new(BUS_SAMPLE_RATE, cmd_rx, None);
    let mut mapped = MappedAudioBus::open_or_create().ok();
    let mut last_hb: u32 = 0;
    let mut last_hb_change = Instant::now() - Duration::from_secs(10);
    let tick = Duration::from_millis(10);
    let mut next_wake = Instant::now();

    loop {
        mixer.drain_commands();
        if mapped.is_none() { mapped = MappedAudioBus::open_or_create().ok(); }
        if let Some(ref mut bus_handle) = mapped {
            let p = params.read().clone();
            let mode_num = match p.routing_mode {
                RoutingMode::SoundboardOnly => MODE_SOUNDBOARD_ONLY,
                RoutingMode::MicAndSoundboard => MODE_MIC_AND_SOUNDBOARD,
                RoutingMode::MicOnly => MODE_MIC_ONLY,
            };
            let bus = bus_handle.bus_mut();
            bus.set_params(p.routing_enabled, mode_num, p.muted, p.master_volume * p.vmic_soundboard_volume, p.master_volume * p.real_mic_volume);
            for _ in 0..480 { // 10ms @ 48kHz
                let (l, r) = mixer.next_stereo_frame();
                bus.push_stereo(l, r);
            }
            let hb = bus.heartbeat();
            if hb != last_hb { last_hb = hb; last_hb_change = Instant::now(); }
            status.write().apo_live = last_hb_change.elapsed() < Duration::from_secs(2);
        }
        next_wake += tick;
        let now = Instant::now();
        if next_wake > now { thread::sleep(next_wake - now); } else { next_wake = now; }
    }
}

fn setup_local_stream(
    cfg: &AudioConfig,
    params: &SharedRuntimeParams,
    status: &Arc<RwLock<AudioStatus>>,
    progress_map: &ActiveProgressMap,
) -> (Option<Sender<MixerCommand>>, Option<cpal::Stream>) {
    if let Some(dev) = find_output_device(cfg.local_output_device.as_deref()) {
        let dev_name = dev.name().unwrap_or_else(|_| "Default Output".into());
        let (tx, rx) = unbounded::<MixerCommand>();
        match spawn_local_output_stream(&dev, rx, Arc::clone(params), Arc::clone(progress_map)) {
            Ok(stream) => {
                let mut st = status.write();
                st.local_device_active = Some(dev_name);
                st.last_error = None;
                return (Some(tx), Some(stream));
            }
            Err(e) => {
                let mut st = status.write();
                st.local_device_active = None;
                st.last_error = Some(format!("Local output error: {e}"));
                return (None, None);
            }
        }
    }
    let mut st = status.write();
    st.local_device_active = None;
    st.last_error = Some("No local playback device found.".into());
    (None, None)
}

fn spawn_local_output_stream(
    device: &cpal::Device,
    cmd_rx: Receiver<MixerCommand>,
    params: SharedRuntimeParams,
    progress_map: ActiveProgressMap,
) -> Result<cpal::Stream, String> {
    let supported = device.default_output_config().map_err(|e| format!("Output config error: {e}"))?;
    let fmt = supported.sample_format();
    let cfg = supported.config();
    let ch = cfg.channels.max(1) as usize;
    let rate = cfg.sample_rate.0.max(1);
    let err_fn = |err| eprintln!("Local audio output error: {err}");
    let stream = match fmt {
        SampleFormat::F32 => build_local_out::<f32>(device, &cfg, ch, rate, cmd_rx, params, progress_map, err_fn),
        SampleFormat::I16 => build_local_out::<i16>(device, &cfg, ch, rate, cmd_rx, params, progress_map, err_fn),
        SampleFormat::U16 => build_local_out::<u16>(device, &cfg, ch, rate, cmd_rx, params, progress_map, err_fn),
        other => return Err(format!("Unsupported output sample format: {other:?}")),
    }?;
    stream.play().map_err(|e| format!("Failed to start local output stream: {e}"))?;
    Ok(stream)
}

#[allow(clippy::too_many_arguments)]
fn build_local_out<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    out_rate: u32,
    cmd_rx: Receiver<MixerCommand>,
    params: SharedRuntimeParams,
    progress_map: ActiveProgressMap,
    err_fn: impl FnMut(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let mut mixer = VoiceMixer::new(out_rate, cmd_rx, Some(progress_map));
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            mixer.drain_commands();
            let p = params.read().clone();
            let gain = if p.muted { 0.0 } else { p.master_volume * p.local_soundboard_volume };
            for frame in data.chunks_exact_mut(channels) {
                let (l, r) = mixer.next_stereo_frame();
                let (ol, or) = (soft_limit(l * gain), soft_limit(r * gain));
                if channels == 1 {
                    frame[0] = T::from_sample((ol + or) * 0.5);
                } else {
                    frame[0] = T::from_sample(ol);
                    frame[1] = T::from_sample(or);
                    for c in frame.iter_mut().skip(2) { *c = T::from_sample(0.0); }
                }
            }
            mixer.maybe_publish_progress();
        },
        err_fn,
        None,
    ).map_err(|e| format!("Failed to build local output stream: {e}"))
}
