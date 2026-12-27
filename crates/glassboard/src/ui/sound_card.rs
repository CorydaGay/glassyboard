use crate::library::folder::Folder;
use crate::library::sound::SoundItem;
use crate::ui::theme::ThemeColors;
use crate::ui::UiAction;
use eframe::egui::{self, Color32, Rounding, Sense, Stroke, TextureHandle, Vec2};

#[allow(clippy::too_many_arguments)]
pub fn show_sound_card(
    ui: &mut egui::Ui,
    sound: &SoundItem,
    card_size: Vec2,
    texture: Option<&TextureHandle>,
    play_progress: Option<f32>,
    folders: &[Folder],
    dragging_sound_id: &mut Option<String>,
    rename_modal: &mut Option<(String, String)>,
    hotkey_modal: &mut Option<(String, String)>,
    colors: &ThemeColors,
    actions: &mut Vec<UiAction>,
) {
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click_and_drag());
    let hov = resp.hovered();
    let is_playing = play_progress.is_some();
    let missing_audio = !sound.audio_exists();
    let is_dragged = dragging_sound_id.as_deref() == Some(sound.id.as_str());
    let is_drop_target = dragging_sound_id.is_some() && !is_dragged && hov;
    let hover_t = ui.ctx().animate_bool_with_time(egui::Id::new(("card_hover", &sound.id)), hov || is_playing, 0.14);
    let painter = ui.painter();

    if is_playing {
        painter.rect_filled(rect.expand(3.0), Rounding::same(18.0), Color32::from_rgba_unmultiplied(colors.accent.r(), colors.accent.g(), colors.accent.b(), 48));
    }
    let bg = if is_dragged { Color32::from_rgba_unmultiplied(35, 42, 62, 120) }
        else if hover_t > 0.5 { colors.glass_card_hover } else { colors.glass_card };
    let border = if is_drop_target { Stroke::new(2.0, colors.success) }
        else if is_playing { Stroke::new(1.8, colors.accent) }
        else if hov { Stroke::new(1.2, Color32::from_rgba_unmultiplied(colors.accent.r(), colors.accent.g(), colors.accent.b(), 180)) }
        else { Stroke::new(1.0, colors.glass_border) };

    painter.rect_filled(rect, Rounding::same(16.0), bg);
    painter.rect_stroke(rect, Rounding::same(16.0), border);

    let img_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 10.0, rect.top() + 10.0),
        egui::vec2(card_size.x - 20.0, card_size.y - 58.0),
    );
    if let Some(tex) = texture {
        painter.image(tex.id(), img_rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        painter.rect_stroke(img_rect, Rounding::same(11.0), Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20)));
    } else {
        painter.rect_filled(img_rect, Rounding::same(11.0), Color32::from_rgba_unmultiplied(18, 22, 34, 210));
        painter.circle_filled(img_rect.center(), img_rect.height() * 0.34, colors.accent_soft);
        let waves = [0.28_f32, 0.55, 0.85, 0.62, 0.92, 0.48, 0.32];
        let start_x = img_rect.center().x - (waves.len() as f32 * 9.5 - 5.0) * 0.5;
        let t = ui.input(|i| i.time) as f32;
        for (i, h) in waves.iter().enumerate() {
            let anim = if is_playing { 0.65 + 0.35 * (t * 10.0 + i as f32 * 0.9).sin().abs() } else { 1.0 };
            let bh = (img_rect.height() * 0.44 * h * anim).max(6.0);
            let bar = egui::Rect::from_center_size(egui::pos2(start_x + i as f32 * 9.5 + 2.25, img_rect.center().y), egui::vec2(4.5, bh));
            painter.rect_filled(bar, Rounding::same(2.0), colors.accent);
        }
    }

    if is_playing {
        let b = egui::Rect::from_min_size(egui::pos2(img_rect.right() - 62.0, img_rect.top() + 7.0), egui::vec2(55.0, 20.0));
        painter.rect_filled(b, Rounding::same(10.0), colors.accent);
        painter.text(b.center(), egui::Align2::CENTER_CENTER, "PLAYING", egui::FontId::proportional(9.5), Color32::WHITE);
    } else if let Some(ref hk) = sound.hotkey {
        let b = egui::Rect::from_min_size(egui::pos2(img_rect.right() - 72.0, img_rect.top() + 7.0), egui::vec2(65.0, 20.0));
        painter.rect_filled(b, Rounding::same(8.0), Color32::from_rgba_unmultiplied(10, 12, 20, 200));
        painter.text(b.center(), egui::Align2::CENTER_CENTER, hk, egui::FontId::proportional(10.0), colors.text_primary);
    }
    if missing_audio {
        let b = egui::Rect::from_min_size(egui::pos2(img_rect.left() + 6.0, img_rect.top() + 7.0), egui::vec2(66.0, 20.0));
        painter.rect_filled(b, Rounding::same(8.0), colors.danger);
        painter.text(b.center(), egui::Align2::CENTER_CENTER, "MISSING", egui::FontId::proportional(9.5), Color32::WHITE);
    }

    let label_y = img_rect.bottom() + 14.0;
    let display_name = if sound.name.chars().count() > 20 {
        format!("{}…", sound.name.chars().take(19).collect::<String>())
    } else { sound.name.clone() };
    painter.text(egui::pos2(rect.left() + 12.0, label_y), egui::Align2::LEFT_CENTER, display_name, egui::FontId::proportional(13.5), colors.text_primary);
    painter.text(egui::pos2(rect.right() - 12.0, label_y), egui::Align2::RIGHT_CENTER, format!("{:.1}s", sound.duration_secs), egui::FontId::proportional(11.0), colors.text_muted);

    let prog_rect = egui::Rect::from_min_size(egui::pos2(rect.left() + 12.0, rect.bottom() - 12.0), egui::vec2(card_size.x - 24.0, 4.0));
    painter.rect_filled(prog_rect, Rounding::same(2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 18));
    if let Some(p) = play_progress {
        painter.rect_filled(egui::Rect::from_min_size(prog_rect.min, egui::vec2((prog_rect.width() * p.clamp(0.0, 1.0)).max(4.0), 4.0)), Rounding::same(2.0), colors.accent);
    }

    if resp.clicked() { actions.push(UiAction::PlaySound(sound.id.clone())); }
    if resp.drag_started() { *dragging_sound_id = Some(sound.id.clone()); }
    if is_drop_target && ui.input(|i| i.pointer.any_released()) {
        if let Some(drag_id) = dragging_sound_id.clone() {
            actions.push(UiAction::ReorderSounds { dragged_id: drag_id, target_id: sound.id.clone() });
        }
    }

    resp.context_menu(|ui| {
        if is_playing {
            if ui.button("Stop Playback").clicked() { actions.push(UiAction::StopSound(sound.id.clone())); ui.close_menu(); }
        } else if ui.button("Play Sound").clicked() { actions.push(UiAction::PlaySound(sound.id.clone())); ui.close_menu(); }
        ui.separator();
        if ui.button("Edit Sound...").clicked() { actions.push(UiAction::OpenEditSound(sound.id.clone())); ui.close_menu(); }
        if ui.button("Rename...").clicked() { *rename_modal = Some((sound.id.clone(), sound.name.clone())); ui.close_menu(); }
        if ui.button("Change Image...").clicked() { actions.push(UiAction::ChangeSoundImage(sound.id.clone())); ui.close_menu(); }
        if ui.button("Replace Audio...").clicked() { actions.push(UiAction::ReplaceSoundAudio(sound.id.clone())); ui.close_menu(); }
        if ui.button("Set Hotkey...").clicked() { *hotkey_modal = Some((sound.id.clone(), sound.hotkey.clone().unwrap_or_default())); ui.close_menu(); }
        ui.separator();
        let mut vol = sound.volume;
        ui.horizontal(|ui| {
            ui.label("Volume");
            if ui.add(egui::Slider::new(&mut vol, 0.0..=1.5).show_value(false)).changed() {
                actions.push(UiAction::SetSoundVolume { id: sound.id.clone(), volume: vol });
            }
            ui.label(format!("{}%", (vol * 100.0).round() as i32));
        });
        ui.menu_button("Move to Folder", |ui| {
            if ui.button("All Sounds (No Folder)").clicked() {
                actions.push(UiAction::MoveSoundToFolder { sound_id: sound.id.clone(), folder_id: None });
                ui.close_menu();
            }
            if !folders.is_empty() {
                ui.separator();
                for f in folders {
                    if ui.button(&f.name).clicked() {
                        actions.push(UiAction::MoveSoundToFolder { sound_id: sound.id.clone(), folder_id: Some(f.id.clone()) });
                        ui.close_menu();
                    }
                }
            }
        });
        ui.separator();
        if ui.button(egui::RichText::new("Delete Sound").color(colors.danger)).clicked() {
            actions.push(UiAction::DeleteSound(sound.id.clone()));
            ui.close_menu();
        }
    });
}
