//! Stand-in where there is no selection watcher yet. Settings hides the switch
//! here, so these errors only surface for a settings file copied from Windows.

use std::sync::mpsc::Sender;

use super::{Gesture, Input};

const UNSUPPORTED: &str = "it's only available on Windows";

pub struct Hook;

impl Hook {
    pub fn install(_: Sender<Input>) -> Result<Self, String> {
        Err(UNSUPPORTED.into())
    }
}

pub struct Reader;

impl Reader {
    pub fn new() -> Result<Self, String> {
        Err(UNSUPPORTED.into())
    }

    pub fn read(&self, _: &Gesture) -> Option<String> {
        None
    }
}
