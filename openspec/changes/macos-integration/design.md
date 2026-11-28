## Context

Moved from `macos-distribution` (3.1 menu bar, 3.2 Dock/"Open With", 3.3 Quick Look).
The UI is egui/eframe on winit; winit creates a default app menu but exposes no API for
custom menus or for open-document Apple Events.

## Decisions

- **Menus with `muda`** (MIT/Apache, used by Tauri): create the menu after `NSApp`
  exists (in the eframe creation callback) and forward menu events to the existing
  `Action`s through a channel, so shortcuts stay defined in one place.
- **Apple Events in an isolated crate.** Registering a handler for `kAEOpenDocuments`
  needs Objective-C runtime calls (`objc2`). The workspace forbids `unsafe`, so this lives
  in a tiny `platform-macos` crate with a reviewed `#![allow(unsafe_code)]`, exposing a
  safe `on_open(paths)` callback.
- **Quick Look** would be a separate Swift app extension; only pursue it if cheap.

## Risks / Trade-offs

- [Double-handled shortcuts (menu accelerator and egui)] → menu items carry the
  accelerator for display; egui ignores the shortcut when the menu consumed it.
- [Events arriving before the UI exists on cold launch] → queue paths until the app is created.

## Implementation notes

- **One table for shortcuts.** `slicewise_ui::Command` (`crates/ui/src/commands.rs`) lists
  the commands with their shortcut, label and `Action`; `Menu` lists the menus and their
  items. The window's key handling reads `Command::shortcut`, and so does the menu bar
  (`apps/desktop/src/macos.rs`, converting to muda's logical-key accelerators). Unit tests
  check that every command is in a menu, that each shortcut is shown by exactly one item,
  and that a shortcut extending another (⇧⌘O, ⌘O) is matched first.
- **No double handling, by AppKit's order.** `-[NSApplication sendEvent:]` offers a key
  equivalent to the main menu before the key window gets the `keyDown`, so a shortcut the
  menu takes never reaches winit or egui. egui's handling stays for Windows and Linux, which
  have no menu bar, and for keys the menu does not take.
- **Requests go through an inbox.** `SlicewiseApp::inbox()` is a channel plus a repaint
  request; the muda event handler sends `Request::Command`, the Dock and "Open With" send
  `Request::Open(path)`, which the next frame turns into the same `Action`s as the window's
  own controls. `Request::Open` takes the path `AppOptions::open` takes.
- **The menu shows the window.** The View items are check items; `set_menu_bar` hands the
  desktop app a `MenuState` (check marks, whether a study is open, the language) after every
  frame that changes it, and the labels follow a change of language at once.
- **About** is in the application menu, as on macOS, and under Help with F1, the in-window
  shortcut. **Annotations** has no shortcut in the menu: its key, O alone, would be taken
  from text fields if the menu bar held it. **Full Screen** is left to AppKit, which adds
  "Enter Full Screen" to the View menu and titles it itself. AppKit also added "Show Tab
  Bar" and "Show All Tabs" there, for window tabs a single-window application has no use
  for; `turn_off_window_tabs` (`NSWindow.allowsAutomaticWindowTabbing = NO`, before the
  window opens) removes them.
- **When the Apple Event handler goes in.** winit owns the application delegate and has no
  open-documents API. The handler is registered from an observer of
  `NSApplicationWillFinishLaunchingNotification`, added before `eframe::run_native`: AppKit
  installs its own handlers for the required events before posting it, and the event of a
  cold launch is dispatched after it, before `applicationDidFinishLaunching:` (where winit
  creates the window). Paths that arrive before the window are held by
  `slicewise_platform_macos::Documents` and delivered from the eframe creation callback.
- **Unsafe code** is confined to `crates/platform-macos/src/macos.rs` (two registrations,
  each with a `SAFETY` comment). The crate repeats the workspace lints with
  `unsafe_code = "deny"` instead of `forbid`, which a module cannot relax.
- **Document types** (`packaging/macos/Info.plist`): folders and volumes and
  `org.nema.dicom` (`.dcm`, `.dicom`, `application/dicom`, declared by macOS; imported for
  systems that do not) at rank Alternate, so Slicewise is offered without taking over a
  double click. DICOMDIR and the image files of a disc have no extension and are only
  `public.data` to macOS; claiming that at Alternate would offer Slicewise for every file,
  so it is claimed at rank None: such files can be dropped on the Dock icon and chosen in
  "Open With ▸ Other…".

## Quick Look (task 3.1): evaluated, not pursued

A Quick Look extension would show a DICOM image when the user presses the space bar on a
file in Finder (a preview extension, `QLPreviewingController`) and as the file's icon (a
thumbnail extension, `QLThumbnailProvider`). It is not worth building now:

- **It would rarely apply.** Quick Look picks an extension by file type. The files of a
  patient disc follow the DICOM media rules (PS3.10, PS3.12): eight-character names without
  an extension (`IM000001`), which macOS types as `public.data` only. An extension would
  work for `.dcm` files, which patients seldom have, and claiming `public.data` would
  route every unknown file through it.
- **Thumbnails would put patient images on disk.** macOS caches Quick Look thumbnails
  outside the application's control. That breaks the privacy rule that nothing derived
  from patient data is written unless the user exports it. Only a preview extension would
  be possible.
- **It is a second product to ship.** An app extension is a separate sandboxed bundle in
  `Contents/PlugIns` with its own `Info.plist` (`NSExtension`), entitlements and signature.
  It would need an Objective-C or Swift entry point (or an undocumented Rust one), the DICOM
  decoders linked in a second time, and a Developer ID for testing, because ad-hoc-signed
  extensions are often not loaded. The bundling, notarization and notices would grow to
  match.

If users ask for it, the cheapest useful step is a preview-only extension for
`org.nema.dicom` in a signed release, with the decoding kept to the first frame.
