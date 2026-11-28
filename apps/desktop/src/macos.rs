//! macOS: the native menu bar, built with muda from the menus of
//! [`slicewise_ui::Menu`], and the folders and files Finder and the Dock ask
//! Slicewise to open (macos-integration).
//!
//! Both reach the application through its inbox, as if the control in the
//! window had been used: the menu bar sends [`Request::Command`], the Dock and
//! "Open With" send [`Request::Open`] with the path that `AppOptions::open`
//! and the command line take.

use std::sync::Arc;

use eframe::egui;
use muda::accelerator::{Key, KeyAccelerator, Modifiers, NamedKey};
use muda::{CheckMenuItem, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use slicewise_platform_macos::Documents;
use slicewise_ui::{Command, Menu, MenuEntry, MenuState, Request, SlicewiseApp, Standard};

/// Starts listening for the documents Finder and the Dock ask Slicewise to
/// open, and turns off window tabs. Call before the event loop starts: on a
/// cold launch the request comes before the window, and the returned
/// [`Documents`] hold it until [`connect`].
pub(crate) fn before_event_loop() -> Documents {
    slicewise_platform_macos::turn_off_window_tabs();
    let documents = Documents::default();
    let held = documents.clone();
    slicewise_platform_macos::listen_for_documents(move |paths| held.arrived(paths));
    documents
}

/// Connects the application, just created, to the documents and builds the
/// menu bar. Called from the eframe creation callback, when `NSApp` exists.
pub(crate) fn connect(mut app: SlicewiseApp, documents: &Documents) -> SlicewiseApp {
    let inbox = app.inbox();
    documents.deliver_to(move |paths| {
        // As with a drop on the window: the first item. A disc is opened whole.
        if let Some(path) = paths.into_iter().next() {
            inbox.send(Request::Open(path));
        }
    });

    let inbox = app.inbox();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Some(command) = Command::from_id(event.id.as_ref()) {
            inbox.send(Request::Command(command));
        }
    })));
    match MenuBar::build(&app.menu_state()) {
        // The application keeps the menu bar (and so its items) alive, and
        // keeps it showing what the window shows.
        Ok(bar) => app.set_menu_bar(move |state| bar.show(state)),
        Err(e) => log::warn!("the menu bar could not be built: {e}"),
    }
    app
}

/// The menu bar, and the items whose labels, check marks and state follow the window.
struct MenuBar {
    _menu: muda::Menu,
    submenus: Vec<(Menu, Submenu)>,
    commands: Vec<(Command, Item)>,
    standard: Vec<(Standard, PredefinedMenuItem)>,
}

enum Item {
    Plain(MenuItem),
    Check(CheckMenuItem),
}

impl MenuBar {
    fn build(state: &MenuState) -> muda::Result<Self> {
        let menu = muda::Menu::new();
        let mut submenus = Vec::new();
        let mut commands = Vec::new();
        let mut standard = Vec::new();
        for kind in Menu::ALL {
            let submenu = Submenu::new(kind.title(), true);
            for entry in kind.entries() {
                match *entry {
                    MenuEntry::Separator => submenu.append(&PredefinedMenuItem::separator())?,
                    MenuEntry::Standard(which) => {
                        let item = predefined(which);
                        submenu.append(&item)?;
                        standard.push((which, item));
                    }
                    MenuEntry::Command { command, shortcut } => {
                        let accelerator = if shortcut { command.shortcut().and_then(accelerator) } else { None };
                        let (label, enabled) = (command.label(), state.enabled(command));
                        let item = match state.checked(command) {
                            Some(checked) => {
                                let item = CheckMenuItem::with_id(command.id(), label, enabled, checked, None);
                                item.set_key_accelerator(accelerator)?;
                                submenu.append(&item)?;
                                Item::Check(item)
                            }
                            None => {
                                let item = MenuItem::with_id(command.id(), label, enabled, None);
                                item.set_key_accelerator(accelerator)?;
                                submenu.append(&item)?;
                                Item::Plain(item)
                            }
                        };
                        commands.push((command, item));
                    }
                }
            }
            menu.append(&submenu)?;
            submenus.push((kind, submenu));
        }
        menu.init_for_nsapp();
        for (kind, submenu) in &submenus {
            match kind {
                Menu::Window => submenu.set_as_windows_menu_for_nsapp(),
                Menu::Help => submenu.set_as_help_menu_for_nsapp(),
                Menu::App | Menu::File | Menu::View => {}
            }
        }
        Ok(Self { _menu: menu, submenus, commands, standard })
    }

    /// Shows `state`: check marks, enabled items, and the labels in the
    /// language of the interface.
    fn show(&self, state: &MenuState) {
        for (kind, submenu) in &self.submenus {
            submenu.set_text(kind.title());
        }
        for (command, item) in &self.commands {
            let (label, enabled) = (command.label(), state.enabled(*command));
            match item {
                Item::Plain(item) => {
                    item.set_text(label);
                    item.set_enabled(enabled);
                }
                Item::Check(item) => {
                    item.set_text(label);
                    item.set_enabled(enabled);
                    item.set_checked(state.checked(*command).unwrap_or_default());
                }
            }
        }
        for (which, item) in &self.standard {
            item.set_text(which.label());
        }
    }
}

fn predefined(which: Standard) -> PredefinedMenuItem {
    let text = Some(which.label());
    match which {
        Standard::Services => PredefinedMenuItem::services(text),
        Standard::Hide => PredefinedMenuItem::hide(text),
        Standard::HideOthers => PredefinedMenuItem::hide_others(text),
        Standard::ShowAll => PredefinedMenuItem::show_all(text),
        Standard::Quit => PredefinedMenuItem::quit(text),
        Standard::Minimize => PredefinedMenuItem::minimize(text),
        Standard::Zoom => PredefinedMenuItem::maximize(text),
        Standard::BringAllToFront => PredefinedMenuItem::bring_all_to_front(text),
    }
}

/// A shortcut of [`Command::shortcut`] as the menu bar shows and takes it:
/// the same logical key (the character it types, whatever the keyboard
/// layout), Command as ⌘. `None` for a key the menu bar is not given yet.
fn accelerator(shortcut: egui::KeyboardShortcut) -> Option<KeyAccelerator> {
    let key = match shortcut.logical_key {
        egui::Key::B => Key::Character("b".into()),
        egui::Key::I => Key::Character("i".into()),
        egui::Key::O => Key::Character("o".into()),
        egui::Key::Comma => Key::Character(",".into()),
        egui::Key::F1 => Key::Named(NamedKey::F1),
        _ => return None,
    };
    let held = shortcut.modifiers;
    let mut modifiers = Modifiers::empty();
    modifiers.set(Modifiers::META, held.command || held.mac_cmd);
    modifiers.set(Modifiers::CONTROL, held.ctrl);
    modifiers.set(Modifiers::ALT, held.alt);
    modifiers.set(Modifiers::SHIFT, held.shift);
    Some(KeyAccelerator::new(modifiers, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shortcut of the window is in the menu bar: none is left to the
    /// window alone, where the menu bar could not show it.
    #[test]
    fn every_shortcut_has_an_accelerator() {
        for command in Command::ALL {
            if let Some(shortcut) = command.shortcut() {
                assert!(accelerator(shortcut).is_some(), "{command:?}: {shortcut:?}");
            }
        }
    }

    #[test]
    fn accelerators_keep_key_and_modifiers() {
        let of = |command: Command| command.shortcut().and_then(accelerator);
        let character = |c: &str| Key::Character(c.into());
        assert_eq!(of(Command::OpenFolder), Some(KeyAccelerator::new(Modifiers::META, character("o"))));
        assert_eq!(
            of(Command::OpenArchive),
            Some(KeyAccelerator::new(Modifiers::META | Modifiers::SHIFT, character("o")))
        );
        assert_eq!(of(Command::ToggleBrowser), Some(KeyAccelerator::new(Modifiers::META, character("b"))));
        assert_eq!(of(Command::ToggleInspector), Some(KeyAccelerator::new(Modifiers::META, character("i"))));
        assert_eq!(of(Command::Settings), Some(KeyAccelerator::new(Modifiers::META, character(","))));
        assert_eq!(of(Command::About), Some(KeyAccelerator::new(Modifiers::empty(), Key::Named(NamedKey::F1))));
        let control = egui::KeyboardShortcut::new(egui::Modifiers::CTRL | egui::Modifiers::ALT, egui::Key::B);
        assert_eq!(
            accelerator(control),
            Some(KeyAccelerator::new(Modifiers::CONTROL | Modifiers::ALT, character("b")))
        );
        assert_eq!(accelerator(egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Q)), None);
    }
}
