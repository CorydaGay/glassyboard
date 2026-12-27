use crate::audio::decoder::{decode_audio_file, is_supported_audio_ext};
use crate::audio::engine::AudioEngine;
use crate::library::sound::SoundItem;
use crate::library::storage::sanitize_sound_name;
use crate::ui::theme::{accent_button, glass_panel_frame, ThemeColors};
use eframe::egui::{self, Color32, Rounding, Stroke, TextureHandle};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct SoundEditorState {
    pub open: bool,
    pub editing_sound_id: Option<String>,
    pub name: String,
    pub image_path: Option<String>,
    pub audio_path: Option<String>,
    pub audio_duration: f32,
    pub folder_id: Option<String>,
    pub error_message: Option<String>,
}

pub enum EditorResult {
    None,
    Saved {
        editing_id: Option<String>,
        name: String,
        image_path: Option<String>,
        audio_path: String,
        duration_secs: f32,
        folder_id: Option<String>,
    },
    Cancelled,
}

impl SoundEditorState {
    pub fn open_new(&mut self, default_folder: Option<String>) {
        *self = Self { open: true, folder_id: default_folder, ..Default::default() };
    }

    pub fn open_edit(&mut self, sound: &SoundItem) {
        *self = Self {
            open: true,
            editing_sound_id: Some(sound.id.clone()),
            name: sound.name.clone(),
            image_path: sound.image_path.clone(),
            audio_path: Some(sound.audio_path.clone()),
            audio_duration: sound.duration_secs,
            folder_id: sound.folder_id.clone(),
            error_message: None,
        };
    }

    pub fn handle_dropped_file(&mut self, path: &Path) {
        match path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("png" | "jpg" | "jpeg") => { self.image_path = Some(path.to_string_lossy().into()); self.error_message = None; }
            Some("wav" | "mp3" | "flac") => self.set_audio_file(path),
            _ => self.error_message = Some("Unsupported file. Use PNG/JPEG for images or WAV/MP3/FLAC for audio.".into()),
        }
    }

    pub fn set_audio_file(&mut self, path: &Path) {
        if !is_supported_audio_ext(path) {
            self.error_message = Some("Unsupported audio format. Allowed: WAV, MP3, FLAC.".into());
            return;
        }
        match decode_audio_file(path) {
            Ok(dec) => { self.audio_path = Some(path.to_string_lossy().into()); self.audio_duration = dec.duration_secs; self.error_message = None; }
            Err(err) => self.error_message = Some(err),
        }
    }
}

pub fn show_sound_editor_modal(
    ctx: &egui::Context,
    state: &mut SoundEditorState,
    preview_tex: Option<&TextureHandle>,
    engine: &AudioEngine,
    colors: &ThemeColors,
) -> EditorResult {
    if !state.open { return EditorResult::None; }
    let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    for p in dropped { state.handle_dropped_file(&p); }

    let mut result = EditorResult::None;
    let title = if state.editing_sound_id.is_some() { "Edit Sound" } else { "Create New Sound" };

    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([560.0, 560.0])
        .frame(glass_panel_frame(colors))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Drop an image (PNG/JPEG) or audio file (WAV/MP3/FLAC) anywhere in this dialog.").size(12.0).color(colors.text_muted));
            ui.add_space(10.0);

            section_box(ui, "Section 1 — Sound Image (Optional)", colors, |ui| {
                ui.horizontal(|ui| {
                    let (img_rect, _) = ui.allocate_exact_size(egui::vec2(88.0, 88.0), egui::Sense::hover());
                    if let Some(tex) = preview_tex {
                        ui.painter().image(tex.id(), img_rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    } else {
                        ui.painter().rect_filled(img_rect, Rounding::same(12.0), Color32::from_rgba_unmultiplied(18, 22, 34, 210));
                        ui.painter().text(img_rect.center(), egui::Align2::CENTER_CENTER, "No Image", egui::FontId::proportional(11.5), colors.text_muted);
                    }
                    ui.painter().rect_stroke(img_rect, Rounding::same(12.0), Stroke::new(1.0, colors.glass_border));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("PNG or JPEG • Auto-cropped to square card").size(12.0).color(colors.text_muted));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let lbl = if state.image_path.is_some() { "Replace Image" } else { "Upload Image" };
                            if ui.button(lbl).clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file() {
                                    state.image_path = Some(path.to_string_lossy().into());
                                    state.error_message = None;
                                }
                            }
                            if state.image_path.is_some() && ui.button("Remove").clicked() { state.image_path = None; }
                        });
                    });
                });
            });

            ui.add_space(10.0);
            section_box(ui, "Section 2 — Sound Name (Optional)", colors, |ui| {
                ui.add(egui::TextEdit::singleline(&mut state.name).hint_text("Leave blank to auto-name from audio filename").desired_width(ui.available_width()));
            });

            ui.add_space(10.0);
            section_box(ui, "Section 3 — Audio File (WAV, MP3, FLAC)", colors, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Select Audio File...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Audio Files", &["wav", "mp3", "flac"]).pick_file() {
                            state.set_audio_file(&path);
                        }
                    }
                    if let Some(ref ap) = state.audio_path {
                        let fname = Path::new(ap).file_name().and_then(|s| s.to_str()).unwrap_or(ap);
                        ui.label(egui::RichText::new(format!("{fname}  ({:.2}s)", state.audio_duration)).strong().color(colors.text_primary));
                    } else {
                        ui.label(egui::RichText::new("No audio file selected").color(colors.text_muted));
                    }
                });
                if let Some(ref ap) = state.audio_path {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("▶ Preview").clicked() { engine.play_preview_local(ap.clone()); }
                        if ui.button("■ Stop Preview").clicked() { engine.stop_preview(); }
                    });
                }
            });

            if let Some(ref err) = state.error_message {
                ui.add_space(8.0);
                egui::Frame::none()
                    .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 35))
                    .stroke(Stroke::new(1.0, colors.danger))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| { ui.label(egui::RichText::new(err).color(colors.danger).size(12.5)); });
            }

            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(state.audio_path.is_some(), accent_button("Save Sound", colors)).clicked() {
                    if let Some(audio_path) = state.audio_path.clone() {
                        engine.stop_preview();
                        let name = sanitize_sound_name(&state.name, &audio_path);
                        result = EditorResult::Saved {
                            editing_id: state.editing_sound_id.clone(), name,
                            image_path: state.image_path.clone(), audio_path,
                            duration_secs: state.audio_duration, folder_id: state.folder_id.clone(),
                        };
                        state.open = false;
                    }
                }
                if ui.button("Cancel").clicked() { engine.stop_preview(); state.open = false; result = EditorResult::Cancelled; }
            });
        });
    result
}

fn section_box(ui: &mut egui::Ui, title: &str, c: &ThemeColors, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 8))
        .stroke(Stroke::new(1.0, c.glass_border))
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(title).size(13.0).strong().color(c.accent));
            ui.add_space(6.0);
            body(ui);
        });
}
