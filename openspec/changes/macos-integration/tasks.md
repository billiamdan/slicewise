## 1. Menu bar

- [x] 1.1 Add `muda` (macOS only) and build the menus after `NSApp` exists (from `macos-distribution` 3.1)
  — `apps/desktop/src/macos.rs` builds Slicewise, File, View, Window and Help from
  `slicewise_ui::Menu` in the eframe creation callback (muda is a macOS-only dependency).
  Seen in the app bundled by `cargo xtask bundle-macos` on macOS 27.2.1 (Apple Silicon),
  2026-11-28: every item as listed in `Menu::entries`, plus the items AppKit adds itself
  (Enter Full Screen, window tiling, the window list). The window tabs AppKit also added
  (View ▸ Show Tab Bar, Show All Tabs) are turned off.
- [x] 1.2 Route menu events to the existing `Action`s; keep shortcuts single-sourced
  — `slicewise_ui::Command` holds each command's shortcut, label and `Action`; the window's
  key handling and the menu bar both read it, and the muda handler sends commands to
  `SlicewiseApp::inbox()`. Tests: `crates/ui/src/commands.rs` (every command is in a menu,
  each shortcut is shown once, ⇧⌘O before ⌘O), `crates/ui/src/app.rs` (a menu command does
  what its shortcut does; the menu is told of each change), `crates/ui/tests/language.rs`
  (labels follow the language), `apps/desktop/src/macos.rs` (accelerators). In the bundled
  app: View ▸ Series browser hid and showed the browser (seen in the saved settings), File
  ▸ Open folder or disc… opened the folder dialog, File ▸ Close study closed the study and
  is disabled on the start screen, Slicewise ▸ Quit quit.

## 2. Opening from Finder and the Dock

- [x] 2.1 `platform-macos` crate handling open-document Apple Events with a safe callback (from `macos-distribution` 3.2)
  — `crates/platform-macos`: `listen_for_documents` installs the handler when the
  application is about to finish launching; `Documents` holds what arrives before the
  window. Tests: the paths of an event (a list, one file, none, items that are not files)
  and the holding and delivery of requests.
- [x] 2.2 Declare document types (folders, DICOMDIR, application/dicom) in `Info.plist`
  — folders and volumes and `org.nema.dicom` at rank Alternate, `public.data` (DICOMDIR,
  files without an extension) at rank None (design.md). LaunchServices registers the four
  claims for the bundle.
- [ ] 2.3 Verify cold and warm launch via Dock drop and "Open With"
  — Tried on 2026-11-28 with the ad-hoc-signed bundle on macOS 27.2.1 (Apple Silicon) and
  synthetic discs (`cargo xtask fixtures`). Through LaunchServices (`open -a
  Slicewise.app <path>`, which sends the open-documents Apple Event that a Dock drop and
  "Open With" send): a cold launch with a disc folder started Slicewise and read the disc;
  while it was open, the DICOMDIR of a second disc was read by the same process and
  replaced the study; a DICOM file without an extension and a `.dcm` file opened too.
  In Finder: File ▸ Open With lists Slicewise for a `.dcm` file (ColorSync Utility stays
  the default), and choosing it opened the file in the running app. LaunchServices offers
  Slicewise for folders (Finder stays the default) but not for DICOMDIR or files without an
  extension, which go through "Open With ▸ Other…" by design. **Not done:** dragging onto
  the Dock icon by hand, and Finder's "Open With" for a folder or a DICOMDIR and from a
  cold start, because a background Finder does not update that menu and the drag needs
  someone at the screen. Left for someone to do at the Mac.

## 3. Optional

- [x] 3.1 Evaluate a Quick Look preview extension (from `macos-distribution` 3.3)
  — evaluated in design.md, "Quick Look": not pursued. It would rarely apply (disc files
  have no extension), thumbnails would write patient images to the system cache, and it
  would be a second sandboxed, signed bundle.
