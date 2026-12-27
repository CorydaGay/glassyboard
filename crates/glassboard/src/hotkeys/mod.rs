use crate::library::storage::LibraryData;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum HotkeyAction { PlaySound(String), StopAll }

pub struct HotkeyService {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    id_to_action: HashMap<u32, HotkeyAction>,
}

impl HotkeyService {
    pub fn new() -> Self {
        Self { manager: GlobalHotKeyManager::new().ok(), registered: Vec::new(), id_to_action: HashMap::new() }
    }

    pub fn sync_bindings(&mut self, data: &LibraryData) {
        let Some(ref manager) = self.manager else { return; };
        for hk in self.registered.drain(..) { let _ = manager.unregister(hk); }
        self.id_to_action.clear();

        if let Some(hk) = data.settings.stop_all_hotkey.as_deref().and_then(parse_hotkey) {
            if manager.register(hk).is_ok() {
                self.id_to_action.insert(hk.id(), HotkeyAction::StopAll);
                self.registered.push(hk);
            }
        }
        for s in &data.sounds {
            if let Some(hk) = s.hotkey.as_deref().and_then(parse_hotkey) {
                if manager.register(hk).is_ok() {
                    self.id_to_action.insert(hk.id(), HotkeyAction::PlaySound(s.id.clone()));
                    self.registered.push(hk);
                }
            }
        }
    }

    pub fn poll_actions(&self) -> Vec<HotkeyAction> {
        let mut actions = Vec::new();
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state == HotKeyState::Pressed {
                if let Some(a) = self.id_to_action.get(&ev.id) { actions.push(a.clone()); }
            }
        }
        actions
    }
}

pub fn parse_hotkey(input: &str) -> Option<HotKey> {
    let mut mods = Modifiers::empty();
    let mut code = None;
    for part in input.trim().split('+').map(|p| p.trim().to_ascii_uppercase()) {
        match part.as_str() {
            "CTRL" | "CONTROL" => mods |= Modifiers::CONTROL,
            "SHIFT" => mods |= Modifiers::SHIFT,
            "ALT" => mods |= Modifiers::ALT,
            "WIN" | "SUPER" | "META" => mods |= Modifiers::SUPER,
            other => code = parse_key_code(other),
        }
    }
    Some(HotKey::new(if mods.is_empty() { None } else { Some(mods) }, code?))
}

fn parse_key_code(k: &str) -> Option<Code> {
    Some(match k {
        "A" => Code::KeyA, "B" => Code::KeyB, "C" => Code::KeyC, "D" => Code::KeyD,
        "E" => Code::KeyE, "F" => Code::KeyF, "G" => Code::KeyG, "H" => Code::KeyH,
        "I" => Code::KeyI, "J" => Code::KeyJ, "K" => Code::KeyK, "L" => Code::KeyL,
        "M" => Code::KeyM, "N" => Code::KeyN, "O" => Code::KeyO, "P" => Code::KeyP,
        "Q" => Code::KeyQ, "R" => Code::KeyR, "S" => Code::KeyS, "T" => Code::KeyT,
        "U" => Code::KeyU, "V" => Code::KeyV, "W" => Code::KeyW, "X" => Code::KeyX,
        "Y" => Code::KeyY, "Z" => Code::KeyZ,
        "0" => Code::Digit0, "1" => Code::Digit1, "2" => Code::Digit2, "3" => Code::Digit3,
        "4" => Code::Digit4, "5" => Code::Digit5, "6" => Code::Digit6, "7" => Code::Digit7,
        "8" => Code::Digit8, "9" => Code::Digit9,
        "NUM0" => Code::Numpad0, "NUM1" => Code::Numpad1, "NUM2" => Code::Numpad2,
        "NUM3" => Code::Numpad3, "NUM4" => Code::Numpad4, "NUM5" => Code::Numpad5,
        "NUM6" => Code::Numpad6, "NUM7" => Code::Numpad7, "NUM8" => Code::Numpad8, "NUM9" => Code::Numpad9,
        "F1" => Code::F1, "F2" => Code::F2, "F3" => Code::F3, "F4" => Code::F4,
        "F5" => Code::F5, "F6" => Code::F6, "F7" => Code::F7, "F8" => Code::F8,
        "F9" => Code::F9, "F10" => Code::F10, "F11" => Code::F11, "F12" => Code::F12,
        "SPACE" => Code::Space, "ESC" | "ESCAPE" => Code::Escape,
        _ => return None,
    })
}
