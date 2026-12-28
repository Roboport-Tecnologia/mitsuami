//! The trash through GIO, for the backend whose toolkit can't hold every
//! file's name.

use std::path::Path;

use gio::prelude::*;
use mitsuami_core::services::ServiceError;

/// Moves an item to the freedesktop.org trash, its name's bytes as they
/// are. It moves before this returns.
pub fn trash(path: &Path) -> Result<(), ServiceError> {
    gio::File::for_path(path).trash(None::<&gio::Cancellable>).map_err(|error| {
        // A disk without a trash (some network and removable ones).
        if error.matches(gio::IOErrorEnum::NotSupported) {
            ServiceError::Unavailable
        } else {
            ServiceError::Failed(error.message().to_owned())
        }
    })
}
