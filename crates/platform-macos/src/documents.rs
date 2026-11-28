//! Requests to open documents, held until the application can take them.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Deliver = Rc<dyn Fn(Vec<PathBuf>)>;

/// The paths the system asked Slicewise to open, one list per request (a drop
/// of several items is one request). Until [`Documents::deliver_to`] is
/// called the requests are held; from then on each goes to the application at
/// once. Apple Events arrive on the main thread, and so does everything here:
/// clones share the same requests, and the type is neither `Send` nor `Sync`.
#[derive(Clone, Default)]
pub struct Documents(Rc<RefCell<State>>);

enum State {
    Holding(Vec<Vec<PathBuf>>),
    Delivering(Deliver),
}

impl Default for State {
    fn default() -> Self {
        Self::Holding(Vec::new())
    }
}

impl Documents {
    /// The system asks to open `paths`. An empty request is ignored.
    pub fn arrived(&self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let deliver = match &mut *self.0.borrow_mut() {
            State::Delivering(deliver) => deliver.clone(),
            State::Holding(held) => {
                held.push(paths);
                return;
            }
        };
        // Not borrowed while the application takes it: it may ask for more.
        deliver(paths);
    }

    /// From now on requests go to `deliver` as they arrive; the requests held
    /// so far go first, in the order they came.
    pub fn deliver_to(&self, deliver: impl Fn(Vec<PathBuf>) + 'static) {
        let deliver: Deliver = Rc::new(deliver);
        let held = match std::mem::replace(&mut *self.0.borrow_mut(), State::Delivering(deliver.clone())) {
            State::Holding(held) => held,
            State::Delivering(_) => Vec::new(),
        };
        for paths in held {
            deliver(paths);
        }
    }

    /// How many requests are waiting for the application.
    pub fn held(&self) -> usize {
        match &*self.0.borrow() {
            State::Holding(held) => held.len(),
            State::Delivering(_) => 0,
        }
    }
}

impl std::fmt::Debug for Documents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Documents").field("held", &self.held()).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    type Got = Rc<RefCell<Vec<Vec<PathBuf>>>>;

    fn recorder() -> (Got, impl Fn(Vec<PathBuf>) + 'static) {
        let got = Rc::new(RefCell::new(Vec::new()));
        let record = got.clone();
        (got, move |p| record.borrow_mut().push(p))
    }

    /// A cold launch: the event comes before the window, which then gets it.
    #[test]
    fn requests_before_the_window_are_held_and_then_delivered_in_order() {
        let documents = Documents::default();
        documents.arrived(paths(&["/Volumes/CD"]));
        documents.arrived(paths(&["/Users/a/Disc/DICOMDIR", "/Users/a/Disc/README.TXT"]));
        assert_eq!(documents.held(), 2);
        let (got, record) = recorder();
        documents.deliver_to(record);
        assert_eq!(
            *got.borrow(),
            [paths(&["/Volumes/CD"]), paths(&["/Users/a/Disc/DICOMDIR", "/Users/a/Disc/README.TXT"])]
        );
        assert_eq!(documents.held(), 0);
    }

    /// Slicewise already running: each request goes straight through.
    #[test]
    fn requests_after_the_window_go_straight_to_it() {
        let documents = Documents::default();
        let (got, record) = recorder();
        documents.deliver_to(record);
        assert!(got.borrow().is_empty(), "nothing was held");
        let clone = documents.clone();
        clone.arrived(paths(&["/a"]));
        documents.arrived(Vec::new());
        documents.arrived(paths(&["/b"]));
        assert_eq!(*got.borrow(), [paths(&["/a"]), paths(&["/b"])]);
        assert_eq!(documents.held(), 0);
    }

    #[test]
    fn empty_requests_are_ignored() {
        let documents = Documents::default();
        documents.arrived(Vec::new());
        assert_eq!(documents.held(), 0);
    }

    /// The application may cause another request while it takes one.
    #[test]
    fn a_request_made_while_one_is_delivered_is_delivered_too() {
        let documents = Documents::default();
        let got = Rc::new(RefCell::new(Vec::new()));
        let (inner, record) = (documents.clone(), got.clone());
        documents.deliver_to(move |p: Vec<PathBuf>| {
            if p == paths(&["/first"]) {
                inner.arrived(paths(&["/second"]));
            }
            record.borrow_mut().push(p);
        });
        documents.arrived(paths(&["/first"]));
        assert_eq!(*got.borrow(), [paths(&["/second"]), paths(&["/first"])]);
    }
}
