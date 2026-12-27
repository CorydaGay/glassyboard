use crate::audio::device_manager::DeviceList;
use crate::audio::engine::AudioStatus;
use crate::library::storage::{AppSettings, RoutingMode, ThemePreset};
use crate::ui::theme::{accent_button, glass_panel_frame, ThemeColors, ACCENT_PRESETS};
use crate::ui::UiAction;
use eframe::egui::{self, Color32, Rounding, Stroke};

pub fn show_audio_config_view(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    devices: &DeviceList,
    status: &AudioStatus,
    apo_feedback: Option<&str>,
    colors: &ThemeColors,
    actions: &mut Vec<UiAction>,
) {
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Audio & Local Microphone Injection").size(21.0).strong().color(colors.text_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh Devices").clicked() { actions.push(UiAction::RefreshAudioDevices); }
                if ui.add(accent_button("Audio Test Chime", colors)).clicked() { actions.push(UiAction::PlayTestChime); }
            });
        });
        ui.add_space(10.0);

        egui::Frame::none()
            .fill(colors.accent_soft)
            .stroke(Stroke::new(1.0, colors.accent))
            .rounding(Rounding::same(14.0))
            .inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("100% Local Windows APO Injection (No External Apps)").strong().color(Color32::WHITE));
                ui.label(egui::RichText::new("Select your microphone below and click 'Install Local Mic APO' once (Admin prompt). Discord and games will hear your soundboard directly through your normal microphone.").size(12.5).color(colors.text_primary));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(accent_button("Install Local Mic APO", colors)).clicked() { actions.push(UiAction::InstallLocalApo); }
                    if ui.button("Uninstall / Restore Mic").clicked() { actions.push(UiAction::UninstallLocalApo); }
                    let (txt, col) = if status.apo_live {
                        ("● APO LIVE — Injecting into active microphone", colors.success)
                    } else {
                        ("○ APO Idle — Activates when Discord/game opens your mic", colors.text_muted)
                    };
                    ui.label(egui::RichText::new(txt).size(12.0).color(col));
                });
            });

        if let Some(msg) = apo_feedback {
            ui.add_space(8.0);
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(52, 211, 153, 28))
                .stroke(Stroke::new(1.0, colors.success))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| { ui.label(egui::RichText::new(msg).color(colors.text_primary)); });
        }
        if let Some(ref err) = status.last_error {
            ui.add_space(8.0);
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 35))
                .stroke(Stroke::new(1.0, colors.danger))
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| { ui.label(egui::RichText::new(err).color(colors.danger)); });
        }

        ui.add_space(12.0);
        glass_panel_frame(colors).show(ui, |ui| {
            ui.label(egui::RichText::new("Audio Devices").size(15.0).strong().color(colors.text_primary));
            ui.add_space(8.0);
            let mut dev_changed = false;

            ui.horizontal(|ui| {
                ui.label("Local Playback (Headphones/Speakers):");
                let cur = settings.audio.local_output_device.clone().unwrap_or_else(|| "System Default".into());
                egui::ComboBox::from_id_salt("local_out_combo").selected_text(cur).width(340.0).show_ui(ui, |ui| {
                    if ui.selectable_label(settings.audio.local_output_device.is_none(), "System Default").clicked() {
                        settings.audio.local_output_device = None; dev_changed = true;
                    }
                    for d in &devices.outputs {
                        let lbl = if d.is_default { format!("{} (Default)", d.name) } else { d.name.clone() };
                        if ui.selectable_label(settings.audio.local_output_device.as_deref() == Some(d.name.as_str()), lbl).clicked() {
                            settings.audio.local_output_device = Some(d.name.clone()); dev_changed = true;
                        }
                    }
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Target Microphone (for Local APO Install):");
                let cur = settings.audio.real_mic_input_device.clone().unwrap_or_else(|| "All Active Microphones (Default)".into());
                egui::ComboBox::from_id_salt("real_mic_combo").selected_text(cur).width(340.0).show_ui(ui, |ui| {
                    if ui.selectable_label(settings.audio.real_mic_input_device.is_none(), "All Active Microphones (Default)").clicked() {
                        settings.audio.real_mic_input_device = None; dev_changed = true;
                    }
                    for d in &devices.inputs {
                        let lbl = if d.is_default { format!("{} (Default)", d.name) } else { d.name.clone() };
                        if ui.selectable_label(settings.audio.real_mic_input_device.as_deref() == Some(d.name.as_str()), lbl).clicked() {
                            settings.audio.real_mic_input_device = Some(d.name.clone()); dev_changed = true;
                        }
                    }
                });
            });

            if dev_changed {
                actions.push(UiAction::AudioDevicesChanged);
                actions.push(UiAction::SaveLibrary);
            }
        });

        ui.add_space(12.0);
        glass_panel_frame(colors).show(ui, |ui| {
            ui.label(egui::RichText::new("Microphone Mixing & Volume Control").size(15.0).strong().color(colors.text_primary));
            ui.add_space(8.0);
            let mut ch = false;
            ui.horizontal(|ui| {
                ch |= ui.checkbox(&mut settings.audio.routing_enabled, "Enable Microphone Injection").changed();
                ui.add_space(16.0);
                ch |= ui.checkbox(&mut settings.audio.muted, "Mute All Audio").changed();
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for m in [RoutingMode::SoundboardOnly, RoutingMode::MicAndSoundboard, RoutingMode::MicOnly] {
                    if ui.selectable_label(settings.audio.routing_mode == m, m.label()).clicked() && settings.audio.routing_mode != m {
                        settings.audio.routing_mode = m; ch = true;
                    }
                }
            });
            ui.label(egui::RichText::new(settings.audio.routing_mode.description()).size(12.0).color(colors.text_muted));
            ui.add_space(10.0);
            ch |= volume_slider(ui, "Master Volume", &mut settings.audio.master_volume);
            ch |= volume_slider(ui, "Local Headphones Volume", &mut settings.audio.local_soundboard_volume);
            ch |= volume_slider(ui, "Voice Chat Soundboard Volume", &mut settings.audio.vmic_soundboard_volume);
            ch |= volume_slider(ui, "Real Microphone Voice Volume", &mut settings.audio.real_mic_volume);
            if ch {
                actions.push(UiAction::AudioParamsChanged);
                actions.push(UiAction::SaveLibrary);
            }
        });
    });
}

pub fn show_settings_view(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    stop_all_buf: &mut String,
    colors: &ThemeColors,
    actions: &mut Vec<UiAction>,
) {
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        ui.label(egui::RichText::new("Settings").size(22.0).strong().color(colors.text_primary));
        ui.add_space(12.0);

        glass_panel_frame(colors).show(ui, |ui| {
            ui.label(egui::RichText::new("Appearance & Glassmorphism").size(15.0).strong().color(colors.text_primary));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Theme Preset:");
                for p in [ThemePreset::ObsidianGlass, ThemePreset::MidnightFrost, ThemePreset::DeepNebula] {
                    if ui.selectable_label(settings.theme == p, p.label()).clicked() && settings.theme != p {
                        settings.theme = p;
                        actions.push(UiAction::ApplyTheme);
                        actions.push(UiAction::SaveLibrary);
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Accent Color:");
                for (name, rgb) in ACCENT_PRESETS {
                    let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    let btn = egui::Button::new(egui::RichText::new(*name).size(11.5).color(Color32::WHITE))
                        .fill(c)
                        .stroke(if settings.accent_rgb == *rgb { Stroke::new(2.0, Color32::WHITE) } else { Stroke::NONE })
                        .rounding(Rounding::same(10.0));
                    if ui.add(btn).clicked() {
                        settings.accent_rgb = *rgb;
                        actions.push(UiAction::ApplyTheme);
                        actions.push(UiAction::SaveLibrary);
                    }
                }
            });
        });

        ui.add_space(12.0);
        glass_panel_frame(colors).show(ui, |ui| {
            ui.label(egui::RichText::new("Startup, Hotkeys & Library").size(15.0).strong().color(colors.text_primary));
            ui.add_space(8.0);
            if ui.checkbox(&mut settings.launch_on_startup, "Launch GlassBoard when Windows starts").changed() {
                actions.push(UiAction::ToggleStartup(settings.launch_on_startup));
                actions.push(UiAction::SaveLibrary);
            }
            ui.add_space(6.0);
            if ui.checkbox(&mut settings.copy_media_to_library, "Copy imported audio & images into app library folder (portable)").changed() {
                actions.push(UiAction::SaveLibrary);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Stop-All Global Hotkey:");
                ui.add(egui::TextEdit::singleline(stop_all_buf).hint_text("e.g. Ctrl+Shift+S").desired_width(170.0));
                if ui.button("Apply Hotkey").clicked() {
                    let cl = stop_all_buf.trim().to_string();
                    settings.stop_all_hotkey = if cl.is_empty() { None } else { Some(cl) };
                    actions.push(UiAction::SaveLibrary);
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Custom Library Location:");
                ui.label(egui::RichText::new(settings.custom_library_dir.as_deref().unwrap_or("Default AppData Folder")).color(colors.text_muted));
                if ui.button("Choose Folder...").clicked() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        settings.custom_library_dir = Some(folder.to_string_lossy().into());
                        actions.push(UiAction::SaveLibrary);
                    }
                }
            });
            ui.add_space(14.0);
            if ui.button(egui::RichText::new("Reset All Settings to Defaults").color(colors.danger)).clicked() {
                actions.push(UiAction::ResetSettings);
            }
        });
    });
}

fn volume_slider(ui: &mut egui::Ui, label: &str, val: &mut f32) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(230.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.label(label); });
        if ui.add(egui::Slider::new(val, 0.0..=1.5).show_value(false)).changed() { ch = true; }
        ui.label(format!("{}%", (*val * 100.0).round() as i32));
    });
    ch
}
