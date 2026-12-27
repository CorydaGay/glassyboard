pub mod settings;
pub mod sidebar;
pub mod sound_card;
pub mod sound_editor;
pub mod soundboard;
pub mod theme;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveView { AllSounds, Folder(String), AudioConfig, Settings }

#[derive(Debug, Clone)]
pub enum UiAction {
    SelectView(ActiveView),
    OpenNewSoundEditor,
    OpenEditSound(String),
    PlaySound(String),
    StopSound(String),
    StopAll,
    DeleteSound(String),
    RenameSound { id: String, name: String },
    ChangeSoundImage(String),
    ReplaceSoundAudio(String),
    SetSoundVolume { id: String, volume: f32 },
    SetSoundHotkey { id: String, hotkey: Option<String> },
    MoveSoundToFolder { sound_id: String, folder_id: Option<String> },
    ReorderSounds { dragged_id: String, target_id: String },
    CreateFolder(String),
    RenameFolder { id: String, name: String },
    DeleteFolder(String),
    AudioParamsChanged,
    AudioDevicesChanged,
    RefreshAudioDevices,
    InstallLocalApo,
    UninstallLocalApo,
    PlayTestChime,
    ApplyTheme,
    ToggleStartup(bool),
    ResetSettings,
    SaveLibrary,
}
