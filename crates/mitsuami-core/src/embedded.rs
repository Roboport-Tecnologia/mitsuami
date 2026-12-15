//! An app whose loop is the host's: the platform's loop turned by an app
//! that runs it already (a GTK, Qt or AppKit app hosting mitsuami's
//! windows), or by the host's own code through [`Embedded::pump`] (a game
//! engine's frames).

use std::time::Duration;

use crate::Ui;

/// Turns the platform's loop once: what's ready, after waiting up to
/// `wait` for something to be (`None`: as long as it takes). Whether
/// anything was handled.
pub type Pump = Box<dyn Fn(Option<Duration>) -> bool>;

/// An app started on the host's loop by a backend's `start`. Its windows
/// close when it's dropped.
pub struct Embedded {
    ui: Ui,
    pump: Option<Pump>,
    on_drop: Vec<Box<dyn FnOnce()>>,
}

impl Embedded {
    /// For backends: the started `Ui`, how to turn the platform's loop
    /// from outside (`None` where it can't be), and what undoes the start
    /// once the windows are gone.
    pub fn new(ui: Ui, pump: Option<Pump>, on_drop: impl FnOnce() + 'static) -> Embedded {
        Embedded { ui, pump, on_drop: vec![Box::new(on_drop)] }
    }

    /// Runs `f` too once the windows are gone, before what the backend
    /// undoes: for what the app made around its `Ui` (its scope).
    pub fn also_on_drop(&mut self, f: impl FnOnce() + 'static) {
        self.on_drop.insert(0, Box::new(f));
    }

    pub fn ui(&self) -> &Ui {
        &self.ui
    }

    /// Turns the platform's loop until nothing is left to do, after
    /// waiting up to `wait` for something (`Some(ZERO)`: not at all,
    /// `None`: as long as it takes), running the app's ticks with it.
    /// `Some(false)`: nothing came. `None`: this platform's loop can't be
    /// turned from outside; its own runs it.
    ///
    /// A platform's nested loop (a menu tracked, a live resize) keeps it
    /// from returning until that ends.
    pub fn pump(&self, wait: Option<Duration>) -> Option<bool> {
        self.pump.as_ref().map(|pump| pump(wait))
    }
}

impl Drop for Embedded {
    fn drop(&mut self) {
        // An embedded Ui is a host's, always the core.
        let core = self.ui.host::<crate::Core>();
        if let Some(core) = &core {
            core.close_windows();
            // A run ends with its loop and its tasks with it; here the
            // tasks left would keep the core alive (a `sleep` holds the
            // `Ui`), its backend too.
            core.cancel_tasks();
        }
        for on_drop in std::mem::take(&mut self.on_drop) {
            on_drop();
        }
        // And those the app's cleanups started.
        if let Some(core) = &core {
            core.cancel_tasks();
        }
    }
}
