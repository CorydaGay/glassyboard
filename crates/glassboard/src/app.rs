use crate::audio::apo_installer::{install_apo_on_microphone, uninstall_apo_from_all_microphones};
use crate::audio::decoder::decode_audio_file;
use crate::audio::device_manager::{enumerate_devices, DeviceList};
use crate::audio::engine::AudioEngine;
use crate::hotkeys::{HotkeyAction, HotkeyService};
use crate::library::folder::Folder;
use crate::library::sound::SoundItem;
use crate::library::storage::{AppSettings, LibraryData, LibraryStorage};
use crate::platform::windows::set_launch_on_startup;
use crate::ui::settings::{show_audio_config_view, show_settings_view};
use crate::ui::sidebar::{show_sidebar, SidebarState};
use crate::ui::sound_editor::{show_sound_editor_modal, EditorResult, SoundEditorState};
use crate::ui::soundboard::{show_soundboard_grid, show_top_bar};
use crate::ui::theme::{apply_theme, glass_panel_frame, paint_ambient_backdrop, ThemeColors};
use crate::ui::{ActiveView, UiAction};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

pub struct GlassBoardApp {
    storage: LibraryStorage,
    data: LibraryData,
    engine: AudioEngine,
    hotkeys: HotkeyService,
    devices: DeviceList,
    active_view: ActiveView,
    search_query: String,
    sidebar_state: SidebarState,
    editor_state: SoundEditorState,
    dragging_sound_id: Option<String>,
    rename_modal: Option<(String, String)>,
    hotkey_modal: Option<(String, String)>,
    stop_all_hotkey_buf: String,
    apo_feedback: Option<String>,
    textures: HashMap<String, TextureHandle>,
    failed_images: HashSet<String>,
    colors: ThemeColors,
}

impl GlassBoardApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let storage = LibraryStorage::new();
        let data = storage.load();
        let colors = apply_theme(&cc.egui_ctx, &data.settings);
        let devices = enumerate_devices();
        let engine = AudioEngine::new(data.settings.audio.clone());
        let mut hotkeys = HotkeyService::new();
        hotkeys.sync_bindings(&data);
        let stop_all_hotkey_buf = data.settings.stop_all_hotkey.clone().unwrap_or_default();

        Self {
            storage, data, engine, hotkeys, devices,
            active_view: ActiveView::AllSounds, search_query: String::new(),
            sidebar_state: SidebarState::default(), editor_state: SoundEditorState::default(),
            dragging_sound_id: None, rename_modal: None, hotkey_modal: None,
            stop_all_hotkey_buf, apo_feedback: None,
            textures: HashMap::new(), failed_images: HashSet::new(), colors,
        }
    }

    fn ensure_texture(&mut self, ctx: &egui::Context, path: &str) {
        if self.textures.contains_key(path) || self.failed_images.contains(path) { return; }
        match load_cropped_square_image(Path::new(path), 256) {
            Ok(img) => { self.textures.insert(path.into(), ctx.load_texture(path, img, TextureOptions::LINEAR)); }
            Err(_) => { self.failed_images.insert(path.into()); }
        }
    }

    fn handle_actions(&mut self, ctx: &egui::Context, actions: Vec<UiAction>) {
        let (mut need_save, mut need_hk) = (false, false);
        for action in actions {
            match action {
                UiAction::SelectView(v) => self.active_view = v,
                UiAction::OpenNewSoundEditor => {
                    let f = match &self.active_view { ActiveView::Folder(id) => Some(id.clone()), _ => None };
                    self.editor_state.open_new(f);
                }
                UiAction::OpenEditSound(id) => {
                    if let Some(s) = self.data.sounds.iter().find(|s| s.id == id).cloned() { self.editor_state.open_edit(&s); }
                }
                UiAction::PlaySound(id) => {
                    if let Some(s) = self.data.sounds.iter().find(|s| s.id == id) {
                        self.engine.play_sound(s.id.clone(), s.audio_path.clone(), s.volume);
                    }
                }
                UiAction::StopSound(id) => self.engine.stop_sound(&id),
                UiAction::StopAll => self.engine.stop_all(),
                UiAction::DeleteSound(id) => {
                    self.engine.stop_sound(&id);
                    self.data.sounds.retain(|s| s.id != id);
                    need_save = true; need_hk = true;
                }
                UiAction::RenameSound { id, name } => {
                    if let Some(s) = self.data.sounds.iter_mut().find(|s| s.id == id) {
                        if !name.trim().is_empty() { s.name = name.trim().into(); need_save = true; }
                    }
                }
                UiAction::ChangeSoundImage(id) => {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file() {
                        if let Ok(sp) = self.storage.maybe_copy_media(&p, "images", &self.data.settings) {
                            if let Some(s) = self.data.sounds.iter_mut().find(|s| s.id == id) { s.image_path = Some(sp); need_save = true; }
                        }
                    }
                }
                UiAction::ReplaceSoundAudio(id) => {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Audio", &["wav", "mp3", "flac"]).pick_file() {
                        if let Ok(dec) = decode_audio_file(&p) {
                            if let Ok(sp) = self.storage.maybe_copy_media(&p, "audio", &self.data.settings) {
                                if let Some(s) = self.data.sounds.iter_mut().find(|s| s.id == id) {
                                    self.engine.invalidate_cache(&s.audio_path);
                                    s.audio_path = sp; s.duration_secs = dec.duration_secs; need_save = true;
                                }
                            }
                        }
                    }
                }
                UiAction::SetSoundVolume { id, volume } => {
                    if let Some(s) = self.data.sounds.iter_mut().find(|s| s.id == id) { s.volume = volume.clamp(0.0, 1.5); need_save = true; }
                }
                UiAction::SetSoundHotkey { id, hotkey } => {
                    if let Some(s) = self.data.sounds.iter_mut().find(|s| s.id == id) { s.hotkey = hotkey; need_save = true; need_hk = true; }
                }
                UiAction::MoveSoundToFolder { sound_id, folder_id } => {
                    if let Some(s) = self.data.sounds.iter_mut().find(|s| s.id == sound_id) { s.folder_id = folder_id; need_save = true; }
                }
                UiAction::ReorderSounds { dragged_id, target_id } => {
                    if let (Some(from), Some(to)) = (
                        self.data.sounds.iter().position(|s| s.id == dragged_id),
                        self.data.sounds.iter().position(|s| s.id == target_id),
                    ) {
                        let item = self.data.sounds.remove(from);
                        self.data.sounds.insert(to, item);
                        for (i, s) in self.data.sounds.iter_mut().enumerate() { s.order = i; }
                        need_save = true;
                    }
                }
                UiAction::CreateFolder(name) => {
                    self.data.folders.push(Folder { id: uuid::Uuid::new_v4().to_string(), name }); need_save = true;
                }
                UiAction::RenameFolder { id, name } => {
                    if let Some(f) = self.data.folders.iter_mut().find(|f| f.id == id) { f.name = name; need_save = true; }
                }
                UiAction::DeleteFolder(id) => {
                    self.data.folders.retain(|f| f.id != id);
                    for s in &mut self.data.sounds { if s.folder_id.as_deref() == Some(id.as_str()) { s.folder_id = None; } }
                    if self.active_view == ActiveView::Folder(id) { self.active_view = ActiveView::AllSounds; }
                    need_save = true;
                }
                UiAction::AudioParamsChanged => self.engine.update_params(&self.data.settings.audio),
                UiAction::AudioDevicesChanged => self.engine.reconfigure_devices(self.data.settings.audio.clone()),
                UiAction::RefreshAudioDevices => self.devices = enumerate_devices(),
                UiAction::InstallLocalApo => {
                    self.apo_feedback = Some(match install_apo_on_microphone(self.data.settings.audio.real_mic_input_device.as_deref()) {
                        Ok(m) => m, Err(e) => format!("Install error: {e}"),
                    });
                }
                UiAction::UninstallLocalApo => {
                    self.apo_feedback = Some(match uninstall_apo_from_all_microphones() {
                        Ok(m) => m, Err(e) => format!("Uninstall error: {e}"),
                    });
                }
                UiAction::PlayTestChime => self.engine.play_test_chime(),
                UiAction::ApplyTheme => self.colors = apply_theme(ctx, &self.data.settings),
                UiAction::ToggleStartup(en) => { let _ = set_launch_on_startup(en); }
                UiAction::ResetSettings => {
                    self.data.settings = AppSettings::default();
                    self.stop_all_hotkey_buf = self.data.settings.stop_all_hotkey.clone().unwrap_or_default();
                    self.colors = apply_theme(ctx, &self.data.settings);
                    self.engine.reconfigure_devices(self.data.settings.audio.clone());
                    need_save = true; need_hk = true;
                }
                UiAction::SaveLibrary => { need_save = true; need_hk = true; }
            }
        }
        if need_hk { self.hotkeys.sync_bindings(&self.data); }
        if need_save { let _ = self.storage.save(&self.data); }
    }
}

impl eframe::App for GlassBoardApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        for hk in self.hotkeys.poll_actions() {
            match hk {
                HotkeyAction::StopAll => self.engine.stop_all(),
                HotkeyAction::PlaySound(id) => {
                    if let Some(s) = self.data.sounds.iter().find(|s| s.id == id) {
                        self.engine.play_sound(s.id.clone(), s.audio_path.clone(), s.volume);
                    }
                }
            }
        }

        let img_paths: Vec<String> = self.data.sounds.iter().filter_map(|s| s.image_path.clone())
            .chain(self.editor_state.image_path.clone()).collect();
        for p in img_paths { self.ensure_texture(ctx, &p); }

        let status = self.engine.status();
        let mut actions = Vec::new();
        let colors = self.colors;

        egui::SidePanel::left("sidebar_panel")
            .exact_width(245.0)
            .frame(egui::Frame::none().fill(colors.glass_panel).inner_margin(egui::Margin::same(14.0)))
            .show(ctx, |ui| {
                show_sidebar(ui, &self.active_view, &self.data.folders, &self.data.sounds, self.dragging_sound_id.as_deref(), &mut self.sidebar_state, &colors, &mut actions);
            });

        egui::TopBottomPanel::top("top_bar_panel")
            .frame(egui::Frame::none().fill(colors.glass_panel).inner_margin(egui::Margin::symmetric(18.0, 12.0)))
            .show(ctx, |ui| {
                show_top_bar(ui, &mut self.search_query, &self.data.settings.audio, &status, &colors, &mut actions);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::same(20.0)))
            .show(ctx, |ui| {
                paint_ambient_backdrop(ui, &colors);
                match self.active_view.clone() {
                    ActiveView::AllSounds => {
                        let q = self.search_query.trim().to_ascii_lowercase();
                        let filtered: Vec<&SoundItem> = self.data.sounds.iter()
                            .filter(|s| q.is_empty() || s.name.to_ascii_lowercase().contains(&q)).collect();
                        show_soundboard_grid(ui, "All Sounds", &filtered, &self.data.folders, &self.textures, &status, &mut self.dragging_sound_id, &mut self.rename_modal, &mut self.hotkey_modal, &colors, &mut actions);
                    }
                    ActiveView::Folder(fid) => {
                        let title = self.data.folders.iter().find(|f| f.id == fid).map(|f| f.name.clone()).unwrap_or_else(|| "Folder".into());
                        let q = self.search_query.trim().to_ascii_lowercase();
                        let filtered: Vec<&SoundItem> = self.data.sounds.iter()
                            .filter(|s| s.folder_id.as_deref() == Some(fid.as_str()))
                            .filter(|s| q.is_empty() || s.name.to_ascii_lowercase().contains(&q)).collect();
                        show_soundboard_grid(ui, &title, &filtered, &self.data.folders, &self.textures, &status, &mut self.dragging_sound_id, &mut self.rename_modal, &mut self.hotkey_modal, &colors, &mut actions);
                    }
                    ActiveView::AudioConfig => show_audio_config_view(ui, &mut self.data.settings, &self.devices, &status, self.apo_feedback.as_deref(), &colors, &mut actions),
                    ActiveView::Settings => show_settings_view(ui, &mut self.data.settings, &mut self.stop_all_hotkey_buf, &colors, &mut actions),
                }
            });

        if ctx.input(|i| i.pointer.any_released()) { self.dragging_sound_id = None; }

        let preview_tex = self.editor_state.image_path.as_ref().and_then(|p| self.textures.get(p));
        if let EditorResult::Saved { editing_id, name, image_path, audio_path, duration_secs, folder_id } =
            show_sound_editor_modal(ctx, &mut self.editor_state, preview_tex, &self.engine, &colors)
        {
            let stored_audio = self.storage.maybe_copy_media(Path::new(&audio_path), "audio", &self.data.settings).unwrap_or(audio_path);
            let stored_img = image_path.map(|ip| self.storage.maybe_copy_media(Path::new(&ip), "images", &self.data.settings).unwrap_or(ip));
            if let Some(eid) = editing_id {
                if let Some(ex) = self.data.sounds.iter_mut().find(|s| s.id == eid) {
                    self.engine.invalidate_cache(&ex.audio_path);
                    ex.name = name; ex.image_path = stored_img; ex.audio_path = stored_audio;
                    ex.duration_secs = duration_secs; ex.folder_id = folder_id;
                }
            } else {
                let order = self.data.sounds.len();
                self.data.sounds.push(SoundItem {
                    id: uuid::Uuid::new_v4().to_string(), name, audio_path: stored_audio, image_path: stored_img,
                    folder_id, volume: 1.0, hotkey: None, duration_secs, order,
                });
            }
            actions.push(UiAction::SaveLibrary);
        }

        if let Some((id, mut buf)) = self.rename_modal.take() {
            let mut keep = true;
            egui::Window::new("Rename Sound").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).frame(glass_panel_frame(&colors))
                .show(ctx, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut buf).desired_width(260.0));
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() { actions.push(UiAction::RenameSound { id: id.clone(), name: buf.clone() }); keep = false; }
                        if ui.button("Cancel").clicked() { keep = false; }
                    });
                });
            if keep { self.rename_modal = Some((id, buf)); }
        }

        if let Some((id, mut buf)) = self.hotkey_modal.take() {
            let mut keep = true;
            egui::Window::new("Assign Sound Hotkey").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).frame(glass_panel_frame(&colors))
                .show(ctx, |ui| {
                    ui.label("Format: Ctrl+Alt+1, Shift+F5, Num1 (blank to clear)");
                    ui.add(egui::TextEdit::singleline(&mut buf).desired_width(260.0));
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let hk = if buf.trim().is_empty() { None } else { Some(buf.trim().into()) };
                            actions.push(UiAction::SetSoundHotkey { id: id.clone(), hotkey: hk });
                            keep = false;
                        }
                        if ui.button("Cancel").clicked() { keep = false; }
                    });
                });
            if keep { self.hotkey_modal = Some((id, buf)); }
        }

        self.handle_actions(ctx, actions);
        ctx.request_repaint_after(Duration::from_millis(if status.active_progress.is_empty() { 120 } else { 24 }));
    }
}

fn load_cropped_square_image(path: &Path, target_px: u32) -> Result<ColorImage, String> {
    let img = image::open(path).map_err(|e| format!("Image load failed: {e}"))?;
    let side = img.width().min(img.height());
    let cropped = img
        .crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side)
        .resize_exact(target_px, target_px, image::imageops::FilterType::Triangle)
        .to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied([target_px as usize, target_px as usize], cropped.as_raw()))
}
