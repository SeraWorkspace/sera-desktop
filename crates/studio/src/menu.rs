use std::{collections::HashMap, sync::Mutex};

use sera_desktop_core::command::{self, shortcut::Keymap, Command, Group};
use tauri::{
    menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    AppHandle, Wry,
};

pub const EVENT: &str = "menu";

const TEXT_KEYS: &[&str] = &[
    "Mod+Z",
    "Mod+Shift+Z",
    "Mod+Y",
    "Mod+A",
    "Mod+C",
    "Mod+V",
    "Mod+X",
    "Mod+F",
];

pub fn accelerator(shortcut: &str) -> Option<String> {
    (!TEXT_KEYS.contains(&shortcut)).then(|| shortcut.replace("Mod", "CmdOrCtrl"))
}

#[derive(Default)]
pub struct Menus {
    items: Mutex<HashMap<&'static str, MenuItem<Wry>>>,
    groups: Mutex<Vec<(Group, Submenu<Wry>)>>,
}

impl Menus {
    fn items(&self) -> std::sync::MutexGuard<'_, HashMap<&'static str, MenuItem<Wry>>> {
        self.items
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn groups(&self) -> std::sync::MutexGuard<'_, Vec<(Group, Submenu<Wry>)>> {
        self.groups
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn item(
        &self,
        app: &AppHandle,
        command: &'static Command,
        keymap: &Keymap,
    ) -> tauri::Result<MenuItem<Wry>> {
        let accelerator = keymap.get(command.id()).and_then(accelerator);
        let item = MenuItem::with_id(app, command.id(), command.title(), true, accelerator)?;
        self.items().insert(command.id(), item.clone());
        Ok(item)
    }

    fn submenu(
        &self,
        app: &AppHandle,
        group: Group,
        commands: &[&'static Command],
        keymap: &Keymap,
    ) -> tauri::Result<Submenu<Wry>> {
        let menu = Submenu::new(app, group.title(), true)?;
        for command in commands {
            menu.append(&self.item(app, command, keymap)?)?;
        }
        if group == Group::Edit {
            let native: [&dyn IsMenuItem<Wry>; 5] = [
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::cut(app, None)?,
                &PredefinedMenuItem::copy(app, None)?,
                &PredefinedMenuItem::paste(app, None)?,
                &PredefinedMenuItem::select_all(app, None)?,
            ];
            menu.append_items(&native)?;
        }
        self.groups().push((group, menu.clone()));
        Ok(menu)
    }

    pub fn build(&self, app: &AppHandle, keymap: &Keymap) -> tauri::Result<Menu<Wry>> {
        self.items().clear();
        let menu = Menu::new(app)?;
        #[cfg(target_os = "macos")]
        menu.append(&Submenu::with_items(
            app,
            "Sera Desktop",
            true,
            &[
                &PredefinedMenuItem::about(app, None, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::hide(app, None)?,
                &PredefinedMenuItem::quit(app, None)?,
            ],
        )?)?;
        for (group, commands) in command::grouped() {
            if !commands.is_empty() {
                menu.append(&self.submenu(app, group, &commands, keymap)?)?;
            }
        }
        Ok(menu)
    }

    pub fn rebind(&self, keymap: &Keymap) -> tauri::Result<()> {
        for (id, item) in self.items().iter() {
            item.set_accelerator(keymap.get(id).and_then(accelerator))?;
        }
        Ok(())
    }

    pub fn label(&self, words: &HashMap<String, String>) -> tauri::Result<usize> {
        let said = |text: &'static str| words.get(text).map_or(text, String::as_str).to_owned();
        let mut changed = 0;
        for (group, menu) in self.groups().iter() {
            menu.set_text(said(group.title()))?;
            changed += 1;
        }
        let items = self.items();
        for command in command::all() {
            if let Some(item) = items.get(command.id()) {
                item.set_text(said(command.title()))?;
                changed += 1;
            }
        }
        Ok(changed)
    }

    pub fn enable(&self, states: &HashMap<String, bool>) -> tauri::Result<usize> {
        let items = self.items();
        let mut changed = 0;
        for (id, enabled) in states {
            if let Some(item) = items.get(id.as_str()) {
                item.set_enabled(*enabled)?;
                changed += 1;
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_text_editing_keys_to_the_webview() {
        assert_eq!(accelerator("Mod+O").as_deref(), Some("CmdOrCtrl+O"));
        assert_eq!(
            accelerator("Mod+Shift+P").as_deref(),
            Some("CmdOrCtrl+Shift+P")
        );
        assert_eq!(accelerator("F1").as_deref(), Some("F1"));
        assert_eq!(accelerator("Mod+Z"), None);
        assert_eq!(accelerator("Mod+F"), None);
    }
}
