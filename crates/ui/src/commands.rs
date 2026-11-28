//! The commands of the menu bar and their keyboard shortcuts, in one table.
//!
//! The window's own key handling ([`pressed`]) and the native menu bar of macOS,
//! which the `slicewise` binary builds from [`Menu`], both read
//! [`Command::shortcut`], so the two cannot drift apart. On macOS the menu bar
//! takes a shortcut before the window does, and the window never sees it; on
//! Windows and Linux, which have no menu bar, the window handles it.
//!
//! Requests from outside the window (the menu bar, documents the system asks
//! Slicewise to open) reach the application through an [`Inbox`].

use std::path::PathBuf;
use std::sync::mpsc;

use egui::{Key, KeyboardShortcut, Modifiers};
use slicewise_i18n::{tr, tr_ctx};

use crate::app::Action;

/// Something the menu bar or a keyboard shortcut asks the application to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    /// Choose a folder or disc to open.
    OpenFolder,
    /// Choose a ZIP archive or a disc image to open.
    OpenArchive,
    /// Close the study and go back to the start screen.
    CloseStudy,
    /// Show or hide the series browser.
    ToggleBrowser,
    /// Show or hide the image information.
    ToggleInspector,
    /// Show or hide the patient and study text, orientation and scale on the images.
    ToggleAnnotations,
    /// Open the settings.
    Settings,
    /// Show the About dialog.
    About,
}

impl Command {
    /// Every command. A shortcut that adds a modifier to another one (⇧⌘O to ⌘O)
    /// comes before it: egui matches ⌘O when Shift is held as well.
    pub const ALL: [Self; 8] = [
        Self::OpenArchive,
        Self::OpenFolder,
        Self::CloseStudy,
        Self::ToggleBrowser,
        Self::ToggleInspector,
        Self::ToggleAnnotations,
        Self::Settings,
        Self::About,
    ];

    /// A name that stays the same in every language and version, for the items
    /// of a menu bar.
    pub fn id(self) -> &'static str {
        match self {
            Self::OpenFolder => "open-folder",
            Self::OpenArchive => "open-archive",
            Self::CloseStudy => "close-study",
            Self::ToggleBrowser => "toggle-browser",
            Self::ToggleInspector => "toggle-inspector",
            Self::ToggleAnnotations => "toggle-annotations",
            Self::Settings => "settings",
            Self::About => "about",
        }
    }

    /// The command an [`id`](Self::id) names.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// The keyboard shortcut, if the command has one. Command is ⌘ on macOS and
    /// Ctrl on Windows and Linux.
    pub fn shortcut(self) -> Option<KeyboardShortcut> {
        let (modifiers, key) = match self {
            Self::OpenFolder => (Modifiers::COMMAND, Key::O),
            Self::OpenArchive => (Modifiers::COMMAND | Modifiers::SHIFT, Key::O),
            Self::ToggleBrowser => (Modifiers::COMMAND, Key::B),
            Self::ToggleInspector => (Modifiers::COMMAND, Key::I),
            Self::Settings => (Modifiers::COMMAND, Key::Comma),
            Self::About => (Modifiers::NONE, Key::F1),
            // O alone, a key of the image (viewer.rs): as a shortcut of the menu bar
            // it would also be taken from text fields.
            Self::ToggleAnnotations => return None,
            Self::CloseStudy => return None,
        };
        Some(KeyboardShortcut::new(modifiers, key))
    }

    /// The name of the command in a menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenFolder => tr!("Open folder or disc…"),
            Self::OpenArchive => tr!("Open archive or disc image…"),
            Self::CloseStudy => tr!("Close study"),
            Self::ToggleBrowser => tr!("Series browser"),
            Self::ToggleInspector => tr!("Image information"),
            Self::ToggleAnnotations => tr!("Annotations"),
            Self::Settings => tr!("Settings…"),
            Self::About => tr!("About Slicewise"),
        }
    }

    /// What the application does for the command: the same as the control in
    /// the window.
    pub(crate) fn action(self) -> Action {
        match self {
            Self::OpenFolder => Action::OpenDialog,
            Self::OpenArchive => Action::OpenArchiveDialog,
            Self::CloseStudy => Action::CloseStudy,
            Self::ToggleBrowser => Action::ToggleBrowser,
            Self::ToggleInspector => Action::ToggleInspector,
            Self::ToggleAnnotations => Action::ToggleAnnotations,
            Self::Settings => Action::ShowSettings,
            Self::About => Action::ShowAbout,
        }
    }
}

/// The commands whose shortcuts were pressed, taken out of the input so that
/// nothing else in the window acts on them as well.
pub(crate) fn pressed(ctx: &egui::Context) -> Vec<Command> {
    Command::ALL
        .into_iter()
        .filter(|c| c.shortcut().is_some_and(|shortcut| ctx.input_mut(|i| i.consume_shortcut(&shortcut))))
        .collect()
}

/// What the window shows, for the check marks of a menu bar and the items it
/// enables ([`crate::SlicewiseApp::set_menu_bar`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuState {
    /// A study is open (not the start screen, not while a disc is read).
    pub study_open: bool,
    /// The series browser is shown.
    pub browser: bool,
    /// The image information is shown.
    pub inspector: bool,
    /// The annotations are shown on the images.
    pub annotations: bool,
    /// The language of the interface (a BCP 47 tag): when it changes, the menu
    /// bar takes the labels in the new language.
    pub language: &'static str,
}

impl MenuState {
    /// Whether the item of `command` shows a check mark; `None` for a command
    /// that is not something shown or hidden.
    pub fn checked(&self, command: Command) -> Option<bool> {
        match command {
            Command::ToggleBrowser => Some(self.browser),
            Command::ToggleInspector => Some(self.inspector),
            Command::ToggleAnnotations => Some(self.annotations),
            _ => None,
        }
    }

    /// Whether `command` can be chosen now.
    pub fn enabled(&self, command: Command) -> bool {
        match command {
            Command::CloseStudy => self.study_open,
            _ => true,
        }
    }
}

/// A menu of the menu bar, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The menu named after the application.
    App,
    File,
    View,
    /// The menu the system adds the open windows to.
    Window,
    /// The menu the system adds its search field to.
    Help,
}

/// An item of a [`Menu`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEntry {
    /// A command; `shortcut` says whether the item shows its shortcut (and so
    /// takes it from the window). Each shortcut is shown by one item only.
    Command {
        command: Command,
        shortcut: bool,
    },
    /// An item the operating system carries out.
    Standard(Standard),
    Separator,
}

/// The items of the macOS menu bar that the system carries out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Minimize,
    Zoom,
    BringAllToFront,
}

impl Standard {
    /// The label in the menu (the system gives the shortcuts).
    pub fn label(self) -> &'static str {
        // Translators: the items of the macOS menu bar; use the words of macOS in your language.
        match self {
            Self::Services => tr_ctx!("menu bar", "Services"),
            Self::Hide => tr_ctx!("menu bar", "Hide Slicewise"),
            Self::HideOthers => tr_ctx!("menu bar", "Hide Others"),
            Self::ShowAll => tr_ctx!("menu bar", "Show All"),
            Self::Quit => tr_ctx!("menu bar", "Quit Slicewise"),
            Self::Minimize => tr_ctx!("menu bar", "Minimize"),
            Self::Zoom => tr_ctx!("menu bar", "Zoom"),
            Self::BringAllToFront => tr_ctx!("menu bar", "Bring All to Front"),
        }
    }
}

const fn command(command: Command) -> MenuEntry {
    MenuEntry::Command { command, shortcut: true }
}

const fn standard(item: Standard) -> MenuEntry {
    MenuEntry::Standard(item)
}

const SEPARATOR: MenuEntry = MenuEntry::Separator;

/// About carries no shortcut here, as is usual on macOS; Help ▸ About shows F1.
const APP_MENU: &[MenuEntry] = &[
    MenuEntry::Command { command: Command::About, shortcut: false },
    SEPARATOR,
    command(Command::Settings),
    SEPARATOR,
    standard(Standard::Services),
    SEPARATOR,
    standard(Standard::Hide),
    standard(Standard::HideOthers),
    standard(Standard::ShowAll),
    SEPARATOR,
    standard(Standard::Quit),
];
const FILE_MENU: &[MenuEntry] =
    &[command(Command::OpenFolder), command(Command::OpenArchive), SEPARATOR, command(Command::CloseStudy)];
const VIEW_MENU: &[MenuEntry] =
    &[command(Command::ToggleBrowser), command(Command::ToggleInspector), command(Command::ToggleAnnotations)];
const WINDOW_MENU: &[MenuEntry] =
    &[standard(Standard::Minimize), standard(Standard::Zoom), SEPARATOR, standard(Standard::BringAllToFront)];
const HELP_MENU: &[MenuEntry] = &[command(Command::About)];

impl Menu {
    pub const ALL: [Self; 5] = [Self::App, Self::File, Self::View, Self::Window, Self::Help];

    /// The title of the menu. macOS shows the application's name over the
    /// application menu, whatever its title.
    pub fn title(self) -> &'static str {
        // Translators: the menus of the macOS menu bar; use the words of macOS in your language.
        match self {
            Self::App => crate::APP_NAME,
            Self::File => tr_ctx!("menu bar", "File"),
            Self::View => tr_ctx!("menu bar", "View"),
            Self::Window => tr_ctx!("menu bar", "Window"),
            Self::Help => tr_ctx!("menu bar", "Help"),
        }
    }

    /// The items of the menu, in order.
    pub fn entries(self) -> &'static [MenuEntry] {
        match self {
            Self::App => APP_MENU,
            Self::File => FILE_MENU,
            Self::View => VIEW_MENU,
            Self::Window => WINDOW_MENU,
            Self::Help => HELP_MENU,
        }
    }
}

/// A request from outside the window: a command of the menu bar, or a folder,
/// DICOMDIR, DICOM file or archive the system asks Slicewise to open (on macOS:
/// a drop on the Dock icon, Finder's "Open With").
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Command(Command),
    Open(PathBuf),
}

/// Where requests from outside the window go ([`crate::SlicewiseApp::inbox`]).
/// Requests can be sent from any thread; each one wakes the window, which
/// carries it out in its next frame, as if its own control had been used.
#[derive(Clone)]
pub struct Inbox {
    sender: mpsc::Sender<Request>,
    ctx: egui::Context,
}

impl Inbox {
    pub(crate) fn new(ctx: egui::Context) -> (Self, mpsc::Receiver<Request>) {
        let (sender, receiver) = mpsc::channel();
        (Self { sender, ctx }, receiver)
    }

    /// Hands `request` to the application.
    pub fn send(&self, request: Request) {
        // A send fails only once the application is gone; there is nobody to tell then.
        if self.sender.send(request).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

impl std::fmt::Debug for Inbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inbox").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use egui_kittest::Harness;

    use super::*;

    fn entries_of(command: Command) -> Vec<(Menu, bool)> {
        Menu::ALL
            .into_iter()
            .flat_map(|menu| menu.entries().iter().map(move |entry| (menu, entry)))
            .filter_map(|(menu, entry)| match entry {
                MenuEntry::Command { command: c, shortcut } if *c == command => Some((menu, *shortcut)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn ids_name_one_command_each() {
        let ids: HashSet<_> = Command::ALL.iter().map(|c| c.id()).collect();
        assert_eq!(ids.len(), Command::ALL.len());
        for c in Command::ALL {
            assert_eq!(Command::from_id(c.id()), Some(c));
        }
        assert_eq!(Command::from_id("quit"), None);
    }

    /// The shortcuts the interface has had: the menu bar shows these and no others.
    #[test]
    fn shortcuts_are_the_known_ones_and_each_belongs_to_one_command() {
        let shortcut = |c: Command| c.shortcut().map(|s| (s.modifiers, s.logical_key));
        assert_eq!(shortcut(Command::OpenFolder), Some((Modifiers::COMMAND, Key::O)));
        assert_eq!(shortcut(Command::OpenArchive), Some((Modifiers::COMMAND | Modifiers::SHIFT, Key::O)));
        assert_eq!(shortcut(Command::ToggleBrowser), Some((Modifiers::COMMAND, Key::B)));
        assert_eq!(shortcut(Command::ToggleInspector), Some((Modifiers::COMMAND, Key::I)));
        assert_eq!(shortcut(Command::Settings), Some((Modifiers::COMMAND, Key::Comma)));
        assert_eq!(shortcut(Command::About), Some((Modifiers::NONE, Key::F1)));
        assert_eq!(shortcut(Command::CloseStudy), None);
        assert_eq!(shortcut(Command::ToggleAnnotations), None);
        let all: Vec<_> = Command::ALL.into_iter().filter_map(shortcut).collect();
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
    }

    /// A shortcut that another one extends by a modifier comes after it in the
    /// table, or the shorter one would take the longer one's key presses.
    #[test]
    fn extended_shortcuts_come_first() {
        for (i, a) in Command::ALL.iter().enumerate() {
            for b in &Command::ALL[i + 1..] {
                let (Some(a), Some(b)) = (a.shortcut(), b.shortcut()) else { continue };
                assert!(
                    !(a.logical_key == b.logical_key && b.modifiers.matches_logically(a.modifiers)),
                    "{a:?} comes before {b:?}, which takes its key presses"
                );
            }
        }
    }

    /// Every command is in the menu bar, and the shortcut of each is shown by
    /// exactly one item: the menu bar takes no shortcut twice and none the
    /// window has not got.
    #[test]
    fn every_command_is_in_the_menu_bar_with_its_shortcut_once() {
        for c in Command::ALL {
            let entries = entries_of(c);
            assert!(!entries.is_empty(), "{c:?} is in no menu");
            let shown = entries.iter().filter(|(_, shortcut)| *shortcut).count();
            assert_eq!(shown, 1, "{c:?} shows its shortcut {shown} times");
        }
        assert_eq!(entries_of(Command::OpenFolder), [(Menu::File, true)]);
        assert_eq!(entries_of(Command::About), [(Menu::App, false), (Menu::Help, true)]);
        assert_eq!(Menu::ALL.first(), Some(&Menu::App));
        for menu in Menu::ALL {
            let entries = menu.entries();
            assert!(!entries.is_empty() && entries.first() != Some(&MenuEntry::Separator));
            assert!(entries.last() != Some(&MenuEntry::Separator), "{menu:?} ends with a separator");
            assert!(!entries.windows(2).any(|w| w == [MenuEntry::Separator, MenuEntry::Separator]));
        }
    }

    #[test]
    fn check_marks_and_enabled_items_follow_the_window() {
        let state = MenuState { study_open: false, browser: true, inspector: false, annotations: true, language: "en" };
        assert_eq!(state.checked(Command::ToggleBrowser), Some(true));
        assert_eq!(state.checked(Command::ToggleInspector), Some(false));
        assert_eq!(state.checked(Command::ToggleAnnotations), Some(true));
        assert_eq!(state.checked(Command::OpenFolder), None);
        assert!(!state.enabled(Command::CloseStudy));
        assert!(MenuState { study_open: true, ..state }.enabled(Command::CloseStudy));
        assert!(Command::ALL.into_iter().filter(|c| *c != Command::CloseStudy).all(|c| state.enabled(c)));
    }

    /// The window turns a pressed shortcut into its command once, with the
    /// longer of two shortcuts on the same key winning.
    #[test]
    fn pressed_shortcuts_give_their_commands() {
        let mut harness =
            Harness::new_ui_state(|ui, asked: &mut Vec<Command>| asked.extend(pressed(ui.ctx())), Vec::new());
        let mut asked_after = |modifiers: Modifiers, key: Key| {
            harness.state_mut().clear();
            harness.key_press_modifiers(modifiers, key);
            harness.step();
            harness.state().clone()
        };
        assert_eq!(asked_after(Modifiers::COMMAND | Modifiers::SHIFT, Key::O), [Command::OpenArchive]);
        assert_eq!(asked_after(Modifiers::COMMAND, Key::O), [Command::OpenFolder]);
        assert_eq!(asked_after(Modifiers::NONE, Key::O), []);
        assert_eq!(asked_after(Modifiers::SHIFT, Key::O), []);
        assert_eq!(asked_after(Modifiers::COMMAND, Key::B), [Command::ToggleBrowser]);
        assert_eq!(asked_after(Modifiers::COMMAND, Key::I), [Command::ToggleInspector]);
        assert_eq!(asked_after(Modifiers::COMMAND, Key::Comma), [Command::Settings]);
        assert_eq!(asked_after(Modifiers::NONE, Key::F1), [Command::About]);
        assert_eq!(asked_after(Modifiers::NONE, Key::I), []);
    }
}
