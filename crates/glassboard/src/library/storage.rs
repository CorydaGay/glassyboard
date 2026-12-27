use crate::library::folder::Folder;
use crate::library::sound::SoundItem;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RoutingMode {
    SoundboardOnly,
    #[default]
    MicAndSoundboard,
    MicOnly,
}

impl RoutingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::SoundboardOnly => "Soundboard Only",
            Self::MicAndSoundboard => "Microphone + Soundboard",
            Self::MicOnly => "Microphone Only",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::SoundboardOnly => "Only soundboard clips are sent to the microphone stream.",
            Self::MicAndSoundboard => "Mixes your real microphone with soundboard clips.",
            Self::MicOnly => "Passes through your real microphone without soundboard clips.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemePreset {
    #[default]
    ObsidianGlass,
    MidnightFrost,
    DeepNebula,
}

impl ThemePreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::ObsidianGlass => "Obsidian Glass",
            Self::MidnightFrost => "Midnight Frost",
            Self::DeepNebula => "Deep Nebula",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub local_output_device: Option<String>,
    pub real_mic_input_device: Option<String>,
    pub routing_enabled: bool,
    pub routing_mode: RoutingMode,
    pub master_volume: f32,
    pub local_soundboard_volume: f32,
    pub vmic_soundboard_volume: f32,
    pub real_mic_volume: f32,
    pub muted: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            local_output_device: None,
            real_mic_input_device: None,
            routing_enabled: true,
            routing_mode: RoutingMode::MicAndSoundboard,
            master_volume: 0.9,
            local_soundboard_volume: 0.85,
            vmic_soundboard_volume: 0.85,
            real_mic_volume: 1.0,
            muted: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemePreset,
    pub accent_rgb: [u8; 3],
    pub launch_on_startup: bool,
    pub stop_all_hotkey: Option<String>,
    pub copy_media_to_library: bool,
    pub custom_library_dir: Option<String>,
    pub audio: AudioConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreset::ObsidianGlass,
            accent_rgb: [99, 140, 255],
            launch_on_startup: false,
            stop_all_hotkey: Some("Ctrl+Shift+S".into()),
            copy_media_to_library: false,
            custom_library_dir: None,
            audio: AudioConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryData {
    pub sounds: Vec<SoundItem>,
    pub folders: Vec<Folder>,
    pub settings: AppSettings,
}

pub struct LibraryStorage {
    config_dir: PathBuf,
}

impl LibraryStorage {
    pub fn new() -> Self {
        let config_dir = ProjectDirs::from("com", "glassboard", "GlassBoard")
            .map(|d| d.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("./glassboard_data"));
        let _ = fs::create_dir_all(&config_dir);
        Self { config_dir }
    }

    pub fn data_file_path(&self) -> PathBuf { self.config_dir.join("library.json") }

    pub fn media_dir(&self, settings: &AppSettings) -> PathBuf {
        let base = settings.custom_library_dir.as_ref()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.config_dir.join("media"));
        let _ = fs::create_dir_all(&base);
        base
    }

    pub fn load(&self) -> LibraryData {
        fs::read_to_string(self.data_file_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data: &LibraryData) -> Result<(), String> {
        let _ = fs::create_dir_all(&self.config_dir);
        let target = self.data_file_path();
        let tmp = self.config_dir.join("library.json.tmp");
        let json = serde_json::to_string_pretty(data).map_err(|e| format!("Serialize error: {e}"))?;
        fs::write(&tmp, json).map_err(|e| format!("Write temp error: {e}"))?;
        if target.exists() { let _ = fs::remove_file(&target); }
        fs::rename(&tmp, &target).map_err(|e| format!("Save library.json error: {e}"))
    }

    pub fn maybe_copy_media(&self, src: &Path, subdir: &str, settings: &AppSettings) -> Result<String, String> {
        if !settings.copy_media_to_library {
            return Ok(src.to_string_lossy().to_string());
        }
        let dest_dir = self.media_dir(settings).join(subdir);
        fs::create_dir_all(&dest_dir).map_err(|e| format!("Cannot create media folder: {e}"))?;
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("bin");
        let dest = dest_dir.join(format!("{}.{}", uuid::Uuid::new_v4(), ext));
        fs::copy(src, &dest).map_err(|e| format!("Failed to copy media file: {e}"))?;
        Ok(dest.to_string_lossy().to_string())
    }
}

pub fn sanitize_sound_name(raw: &str, fallback_audio_path: &str) -> String {
    let cleaned: String = raw.trim().chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        .collect();
    let cleaned = cleaned.trim();
    if !cleaned.is_empty() { return cleaned.to_string(); }
    let stem = Path::new(fallback_audio_path)
        .file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled Sound").trim();
    if stem.is_empty() { "Untitled Sound".into() } else { stem.replace(['_', '-'], " ") }
}
