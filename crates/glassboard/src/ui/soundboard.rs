use crate::audio::engine::AudioStatus;
use crate::library::folder::Folder;
use crate::library::sound::SoundItem;
use crate::library::storage::AudioConfig;
use crate::ui::sound_card::show_sound_card;
use crate::ui::theme::{accent_button, status_pill, ThemeColors};
use crate::ui::{ActiveView, UiAction};
use eframe::egui::{self, Color32, Rounding, Stroke, TextureHandle};
use std::collections::HashMap;

pub fn show_top_bar(
    ui: &mut egui::Ui,
    search_query: &mut String,
    audio_cfg: &AudioConfig,
    status: &AudioStatus,
    colors: &ThemeColors,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(search_query).hint_text("Search sounds...").desired_width(240.0));
        if ui.add(accent_button("+ Add Sound", colors)).clicked() { actions.push(UiAction::OpenNewSoundEditor); }
        if ui.add(egui::Button::new(egui::RichText::new("Stop All").color(colors.text_primary)).rounding(Rounding::same(10.0))).clicked() {
            actions.push(UiAction::StopAll);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (vc, vl) = if !audio_cfg.routing_enabled || audio_cfg.muted { (colors.warning, "Mic Injection: Off") }
                else if status.apo_live { (colors.success, "Local Mic APO: Live") }
                else { (colors.warning, "Local Mic APO: Idle") };
            if status_pill(ui, vc, vl, colors).clicked() { actions.push(UiAction::SelectView(ActiveView::AudioConfig)); }

            let (oc, ol) = if audio_cfg.muted { (colors.danger, "Audio: Muted") }
                else if status.local_device_active.is_some() { (colors.success, "Output: Ready") }
                else { (colors.danger, "Output: Offline") };
            if status_pill(ui, oc, ol, colors).clicked() { actions.push(UiAction::SelectView(ActiveView::AudioConfig)); }
        });
    });
}

#[allow(clippy::too_many_arguments)]
pub fn show_soundboard_grid(
    ui: &mut egui::Ui,
    title: &str,
    sounds: &[&SoundItem],
    all_folders: &[Folder],
    textures: &HashMap<String, TextureHandle>,
    status: &AudioStatus,
    dragging_sound_id: &mut Option<String>,
    rename_modal: &mut Option<(String, String)>,
    hotkey_modal: &mut Option<(String, String)>,
    colors: &ThemeColors,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(22.0).strong().color(colors.text_primary));
        ui.label(egui::RichText::new(format!("({} clips)", sounds.len())).size(13.0).color(colors.text_muted));
    });
    ui.add_space(10.0);

    if sounds.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(70.0);
            ui.label(egui::RichText::new("No sounds here yet").size(18.0).strong().color(colors.text_primary));
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Click '+ Add Sound' to import WAV, MP3, or FLAC clips with custom artwork.").color(colors.text_muted));
            ui.add_space(14.0);
            if ui.add(accent_button("+ Create Your First Sound", colors)).clicked() {
                actions.push(UiAction::OpenNewSoundEditor);
            }
        });
        return;
    }

    let spacing = 14.0;
    let avail_w = ui.available_width().max(220.0);
    let cols = ((avail_w + spacing) / (175.0 + spacing)).floor().max(1.0) as usize;
    let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).clamp(155.0, 230.0);
    let card_size = egui::vec2(card_w, card_w + 26.0);

    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        for row in sounds.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                for sound in row {
                    let tex = sound.image_path.as_ref().and_then(|p| textures.get(p));
                    let prog = status.active_progress.get(&sound.id).copied();
                    show_sound_card(ui, sound, card_size, tex, prog, all_folders, dragging_sound_id, rename_modal, hotkey_modal, colors, actions);
                }
            });
            ui.add_space(spacing);
        }
    });

    if let Some(ref drag_id) = dragging_sound_id {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let drag_name = sounds.iter().find(|s| s.id == *drag_id).map(|s| s.name.as_str()).unwrap_or("Sound");
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drag_ghost")));
            let pill = egui::Rect::from_min_size(pos + egui::vec2(14.0, 14.0), egui::vec2(170.0, 32.0));
            painter.rect_filled(pill, Rounding::same(10.0), Color32::from_rgba_unmultiplied(24, 28, 44, 235));
            painter.rect_stroke(pill, Rounding::same(10.0), Stroke::new(1.5, colors.accent));
            painter.text(pill.center(), egui::Align2::CENTER_CENTER, format!("Moving: {drag_name}"), egui::FontId::proportional(12.0), Color32::WHITE);
        }
    }
}
