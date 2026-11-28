//! The open-documents Apple Event, through the Objective-C runtime.
//!
//! Reviewed unsafe code (the crate denies it everywhere else): registering a
//! notification observer and an Apple Event handler hands AppKit and the Apple
//! Event manager a selector and an unretained object. Each `unsafe` block says
//! why it is sound. Everything else here uses the safe bindings of `objc2`.
#![allow(unsafe_code)]

use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplicationWillFinishLaunchingNotification, NSWindow};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter, NSObjectProtocol,
};

/// A four-character code of the Apple Event Manager.
const fn four_char_code(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

/// `kCoreEventClass`.
const CORE_EVENT_CLASS: u32 = four_char_code(b"aevt");
/// `kAEOpenDocuments`.
const OPEN_DOCUMENTS: u32 = four_char_code(b"odoc");
/// `keyDirectObject`: in an open-documents event, the documents.
const DIRECT_OBJECT: u32 = four_char_code(b"----");
/// `typeAEList`.
const LIST: u32 = four_char_code(b"list");

struct Ivars {
    on_open: Box<dyn Fn(Vec<PathBuf>)>,
}

define_class!(
    // SAFETY: NSObject has no requirements for subclasses, and Handler does
    // not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SlicewiseOpenDocumentsHandler"]
    #[ivars = Ivars]
    struct Handler;

    impl Handler {
        /// AppKit has installed its handlers for the required Apple Events by
        /// now, and the open-documents event of a cold launch is still to come.
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn will_finish_launching(&self, _notification: &NSNotification) {
            self.install();
        }

        #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
        fn handle_open_documents(&self, event: Option<&NSAppleEventDescriptor>, _reply: Option<&NSAppleEventDescriptor>) {
            let paths = event.map(paths_of).unwrap_or_default();
            // The number only: a folder can be named after the patient.
            log::info!("asked to open {} item(s) from Finder or the Dock", paths.len());
            (self.ivars().on_open)(paths);
        }
    }

    unsafe impl NSObjectProtocol for Handler {}
);

impl Handler {
    fn new(mtm: MainThreadMarker, on_open: Box<dyn Fn(Vec<PathBuf>)>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { on_open });
        // SAFETY: `init` of NSObject, on an object just allocated.
        unsafe { msg_send![super(this), init] }
    }

    /// Takes the open-documents event from AppKit's own handler, which would
    /// look for a document controller Slicewise does not have.
    fn install(&self) {
        let handler: &AnyObject = self;
        // SAFETY: `handleOpenDocuments:withReplyEvent:` is a method of this
        // class with the signature the manager calls (two descriptors, no
        // result). The manager keeps the handler unretained; it lives until the
        // process ends (`listen_for_documents` never releases it).
        unsafe {
            NSAppleEventManager::sharedAppleEventManager().setEventHandler_andSelector_forEventClass_andEventID(
                handler,
                sel!(handleOpenDocuments:withReplyEvent:),
                CORE_EVENT_CLASS,
                OPEN_DOCUMENTS,
            );
        }
    }
}

/// Starts listening for the open-documents Apple Event, which Finder and the
/// Dock send for a drop on the Dock icon and for "Open With", when they launch
/// Slicewise and while it runs. `on_open` gets the paths of each event, on the
/// main thread; items that are not files (none are expected) are left out.
///
/// Call it on the main thread before the event loop starts (before
/// `eframe::run_native`): the handler goes in when the application is about to
/// finish launching, after AppKit's own handlers and before the event of a
/// cold launch arrives. Off the main thread it does nothing.
pub fn listen_for_documents(on_open: impl Fn(Vec<PathBuf>) + 'static) {
    let Some(mtm) = MainThreadMarker::new() else {
        log::warn!("documents from Finder and the Dock: not on the main thread, not listening");
        return;
    };
    let handler = Handler::new(mtm, Box::new(on_open));
    let observer: &AnyObject = &handler;
    // SAFETY: `applicationWillFinishLaunching:` is a method of this class that
    // takes the notification. Reading the AppKit constant is sound once AppKit
    // is linked, which this crate's use of it ensures. The notification centre
    // keeps the observer unretained; it is never released (below).
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            observer,
            sel!(applicationWillFinishLaunching:),
            Some(NSApplicationWillFinishLaunchingNotification),
            None,
        );
    }
    // The notification centre and the Apple Event manager hold the handler
    // without retaining it: it lives as long as the process.
    std::mem::forget(handler);
}

/// Turns off the window tabs AppKit gives every application, and with them
/// the items it adds to the menu bar (View ▸ Show Tab Bar, Show All Tabs):
/// Slicewise has one window. Call on the main thread before the window opens;
/// off the main thread it does nothing.
pub fn turn_off_window_tabs() {
    if let Some(mtm) = MainThreadMarker::new() {
        NSWindow::setAllowsAutomaticWindowTabbing(false, mtm);
    }
}

/// The paths an open-documents event names: its direct object is a list of
/// file URLs, or a single one.
fn paths_of(event: &NSAppleEventDescriptor) -> Vec<PathBuf> {
    let Some(documents) = event.paramDescriptorForKeyword(DIRECT_OBJECT) else {
        return Vec::new();
    };
    let items = if documents.descriptorType() == LIST {
        // Apple Event lists count from 1.
        (1..=documents.numberOfItems()).filter_map(|i| documents.descriptorAtIndex(i)).collect()
    } else {
        vec![documents]
    };
    items.iter().filter_map(|item| item.fileURLValue()?.to_file_path()).collect()
}

#[cfg(test)]
mod tests {
    use objc2_foundation::NSURL;

    use super::*;

    fn open_documents(direct_object: &NSAppleEventDescriptor) -> Retained<NSAppleEventDescriptor> {
        // kAutoGenerateReturnID, kAnyTransactionID.
        let event = NSAppleEventDescriptor::appleEventWithEventClass_eventID_targetDescriptor_returnID_transactionID(
            CORE_EVENT_CLASS,
            OPEN_DOCUMENTS,
            None,
            -1,
            0,
        );
        event.setParamDescriptor_forKeyword(direct_object, DIRECT_OBJECT);
        event
    }

    fn file(path: &str) -> Retained<NSAppleEventDescriptor> {
        let url = NSURL::from_file_path(path).expect("a file URL");
        NSAppleEventDescriptor::descriptorWithFileURL(&url)
    }

    #[test]
    fn four_char_codes_are_those_of_the_apple_event_manager() {
        assert_eq!(CORE_EVENT_CLASS, 0x6165_7674);
        assert_eq!(OPEN_DOCUMENTS, 0x6f64_6f63);
        assert_eq!(DIRECT_OBJECT, 0x2d2d_2d2d);
    }

    /// A drop of a disc folder, a DICOMDIR and a file with a name that is not
    /// ASCII, plus an item that is not a file at all, in one event.
    #[test]
    fn the_paths_of_an_event_with_a_list() {
        let list = NSAppleEventDescriptor::listDescriptor();
        for item in [file("/Volumes/PATIENT CD"), file("/Users/a/Disc copy/DICOMDIR"), file("/tmp/Bilder ä/IM000001")]
        {
            // Index 0 appends.
            list.insertDescriptor_atIndex(&item, 0);
        }
        list.insertDescriptor_atIndex(&NSAppleEventDescriptor::descriptorWithInt32(7), 0);
        assert_eq!(
            paths_of(&open_documents(&list)),
            [
                PathBuf::from("/Volumes/PATIENT CD"),
                PathBuf::from("/Users/a/Disc copy/DICOMDIR"),
                // The file system spelling, decomposed (NFD); APFS finds the file by either.
                PathBuf::from("/tmp/Bilder a\u{308}/IM000001"),
            ]
        );
    }

    #[test]
    fn the_path_of_an_event_with_one_file() {
        assert_eq!(paths_of(&open_documents(&file("/Volumes/CD/DICOMDIR"))), [PathBuf::from("/Volumes/CD/DICOMDIR")]);
    }

    #[test]
    fn an_event_without_documents_names_no_paths() {
        let event = NSAppleEventDescriptor::appleEventWithEventClass_eventID_targetDescriptor_returnID_transactionID(
            CORE_EVENT_CLASS,
            OPEN_DOCUMENTS,
            None,
            -1,
            0,
        );
        assert!(paths_of(&event).is_empty());
        assert!(paths_of(&open_documents(&NSAppleEventDescriptor::listDescriptor())).is_empty());
    }
}
