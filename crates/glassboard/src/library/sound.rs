use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundItem {
    pub id: String,
    pub name: String,
    pub audio_path: String,
    pub image_path: Option<String>,
    pub folder_id: Option<String>,
    pub volume: f32,
    pub hotkey: Option<String>,
    pub duration_secs: f32,
    pub order: usize,
}

impl SoundItem {
    pub fn audio_exists(&self) -> bool { Path::new(&self.audio_path).is_file() }
}
