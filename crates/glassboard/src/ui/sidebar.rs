use crate::library::folder::Folder;
use crate::library::sound::SoundItem;
use crate::ui::theme::ThemeColors;
use crate::ui::{ActiveView, UiAction};
use eframe::egui::{self, Color32, Rounding, Stroke};

#[derive(Default)]
pub struct SidebarState {
    pub creating_folder: bool,
    pub new_folder_name: String,
    pub renaming_folder_id: Option<String>,
    pub rename_buffer: String,
}

#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ui: &mut egui::Ui,
    active_view: &ActiveView,
    folders: &[Folder],
    sounds: &[SoundItem],
    dragging_sound_id: Option<&str>,
    state: &mut SidebarState,
    colors: &ThemeColors,
    actions: &mut Vec<UiAction>,
) {
    ui.vertical(|ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (logo_rect, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
            ui.painter().rect_filled(logo_rect, Rounding::same(10.0), colors.accent);
            for (idx, h) in [0.42_f32, 0.78, 0.56].iter().enumerate() {
                let x = logo_rect.left() + 8.0 + idx as f32 * 7.5;
                let bar = egui::Rect::from_center_size(egui::pos2(x + 2.0, logo_rect.center().y), egui::vec2(3.5, 18.0 * h));
                ui.painter().rect_filled(bar, Rounding::same(2.0), Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(egui::RichText::new("GlassBoard").size(17.0).strong().color(colors.text_primary));
                ui.label(egui::RichText::new("Windows Soundboard").size(11.0).color(colors.text_muted));
            });
        });

        ui.add_space(16.0);
        let all_resp = nav_item(ui, "All Sounds", Some(sounds.len()), *active_view == ActiveView::AllSounds, dragging_sound_id.is_some(), colors);
        if all_resp.clicked() { actions.push(UiAction::SelectView(ActiveView::AllSounds)); }
        if let Some(drag_id) = dragging_sound_id {
            if all_resp.hovered() && ui.input(|i| i.pointer.any_released()) {
                actions.push(UiAction::MoveSoundToFolder { sound_id: drag_id.into(), folder_id: None });
            }
        }

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("FOLDERS").size(11.0).strong().color(colors.text_muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(egui::RichText::new("+ New").color(colors.accent)).clicked() {
                    state.creating_folder = !state.creating_folder;
                    state.new_folder_name.clear();
                }
            });
        });

        if state.creating_folder {
            ui.horizontal(|ui| {
                let ed = ui.add(egui::TextEdit::singleline(&mut state.new_folder_name).hint_text("Folder name...").desired_width(135.0));
                let enter = ed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.small_button("Add").clicked() || enter {
                    let name = state.new_folder_name.trim().to_string();
                    if !name.is_empty() {
                        actions.push(UiAction::CreateFolder(name));
                        state.creating_folder = false;
                        state.new_folder_name.clear();
                    }
                }
            });
        }

        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("sidebar_folders_scroll")
            .max_height((ui.available_height() - 120.0).max(60.0))
            .show(ui, |ui| {
                if folders.is_empty() {
                    ui.label(egui::RichText::new("No folders yet.").size(12.0).color(colors.text_muted));
                }
                for folder in folders {
                    if state.renaming_folder_id.as_deref() == Some(folder.id.as_str()) {
                        ui.horizontal(|ui| {
                            let ed = ui.add(egui::TextEdit::singleline(&mut state.rename_buffer).desired_width(130.0));
                            let enter = ed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if ui.small_button("OK").clicked() || enter {
                                let name = state.rename_buffer.trim().to_string();
                                if !name.is_empty() { actions.push(UiAction::RenameFolder { id: folder.id.clone(), name }); }
                                state.renaming_folder_id = None;
                            }
                        });
                        continue;
                    }
                    let count = sounds.iter().filter(|s| s.folder_id.as_deref() == Some(folder.id.as_str())).count();
                    let resp = nav_item(ui, &format!("▸  {}", folder.name), Some(count), *active_view == ActiveView::Folder(folder.id.clone()), dragging_sound_id.is_some(), colors);
                    if resp.clicked() { actions.push(UiAction::SelectView(ActiveView::Folder(folder.id.clone()))); }
                    if let Some(drag_id) = dragging_sound_id {
                        if resp.hovered() && ui.input(|i| i.pointer.any_released()) {
                            actions.push(UiAction::MoveSoundToFolder { sound_id: drag_id.into(), folder_id: Some(folder.id.clone()) });
                        }
                    }
                    resp.context_menu(|ui| {
                        if ui.button("Rename Folder").clicked() {
                            state.renaming_folder_id = Some(folder.id.clone());
                            state.rename_buffer = folder.name.clone();
                            ui.close_menu();
                        }
                        if ui.button(egui::RichText::new("Delete Folder").color(colors.danger)).clicked() {
                            actions.push(UiAction::DeleteFolder(folder.id.clone()));
                            ui.close_menu();
                        }
                    });
                }
            });

        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(4.0);
            if nav_item(ui, "Settings", None, *active_view == ActiveView::Settings, false, colors).clicked() {
                actions.push(UiAction::SelectView(ActiveView::Settings));
            }
            if nav_item(ui, "Audio Configuration", None, *active_view == ActiveView::AudioConfig, false, colors).clicked() {
                actions.push(UiAction::SelectView(ActiveView::AudioConfig));
            }
            ui.separator();
        });
    });
}

fn nav_item(ui: &mut egui::Ui, label: &str, count: Option<usize>, selected: bool, drop_cand: bool, c: &ThemeColors) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::click());
    let hov = resp.hovered();
    let fill = if drop_cand && hov { Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), 80) }
        else if selected { c.accent_soft }
        else if hov { Color32::from_rgba_unmultiplied(255, 255, 255, 14) }
        else { Color32::TRANSPARENT };
    let stroke = if drop_cand && hov { Stroke::new(1.5, c.accent) }
        else if selected { Stroke::new(1.0, c.accent) }
        else if drop_cand { Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 45)) }
        else { Stroke::NONE };

    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    if stroke != Stroke::NONE { ui.painter().rect_stroke(rect, Rounding::same(10.0), stroke); }
    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y), egui::Align2::LEFT_CENTER, label,
        egui::FontId::proportional(13.5), if selected || hov { Color32::WHITE } else { c.text_primary },
    );
    if let Some(n) = count {
        ui.painter().text(
            egui::pos2(rect.right() - 12.0, rect.center().y), egui::Align2::RIGHT_CENTER,
            format!("{n}"), egui::FontId::proportional(11.5), c.text_muted,
        );
    }
    resp
}
