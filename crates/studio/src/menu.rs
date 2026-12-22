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
pub struct Menus(Mutex<HashMap<&'static str, MenuItem<Wry>>>);

impl Menus {
    fn items(&self) -> std::sync::MutexGuard<'_, HashMap<&'static str, MenuItem<Wry>>> {
        self.0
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
