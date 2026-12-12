//! Result codes.

use super::*;

/// What a call did. `MIMI_SUCCESS` and the positive codes succeeded; the
/// negative ones failed and changed nothing. `MIMI_SUCCEEDED(r)` and
/// `MIMI_FAILED(r)` test them; the debug messenger says why one failed.
pub type MimiResult = i32;
pub const MIMI_SUCCESS: MimiResult = 0;
/// `mimiPumpEvents` waited its whole timeout and nothing happened.
pub const MIMI_TIMEOUT_EXPIRED: MimiResult = 1;
/// An argument is wrong: a NULL that can't be, a struct of the wrong type,
/// a value out of its range, a string that isn't UTF-8.
pub const MIMI_ERROR_VALIDATION_FAILURE: MimiResult = -1;
/// Something went wrong inside the library or the platform.
pub const MIMI_ERROR_RUNTIME_FAILURE: MimiResult = -2;
/// A handle is `MIMI_NULL_HANDLE`, or names something destroyed.
pub const MIMI_ERROR_HANDLE_INVALID: MimiResult = -3;
/// Called on another thread than the instance's.
pub const MIMI_ERROR_WRONG_THREAD: MimiResult = -4;
/// Called when it can't be: before the instance runs, from a callback
/// that rules it out.
pub const MIMI_ERROR_CALL_ORDER_INVALID: MimiResult = -5;
/// The buffer given to a two-call function is too small.
pub const MIMI_ERROR_SIZE_INSUFFICIENT: MimiResult = -6;
/// Not on this platform, or not in this mode.
pub const MIMI_ERROR_FEATURE_UNSUPPORTED: MimiResult = -7;
/// An extension asked for isn't in this library.
pub const MIMI_ERROR_EXTENSION_NOT_PRESENT: MimiResult = -8;
/// The function's extension wasn't enabled.
pub const MIMI_ERROR_FUNCTION_UNSUPPORTED: MimiResult = -9;
/// The app was written for an API version this library doesn't have.
pub const MIMI_ERROR_API_VERSION_UNSUPPORTED: MimiResult = -10;
/// There already is one, of something there's one of.
pub const MIMI_ERROR_LIMIT_REACHED: MimiResult = -11;
/// A file couldn't be read or written.
pub const MIMI_ERROR_FILE_ACCESS_ERROR: MimiResult = -12;
/// The platform couldn't start.
pub const MIMI_ERROR_INITIALIZATION_FAILED: MimiResult = -13;

/// The size of the buffer `mimiResultToString` writes.
pub const MIMI_MAX_RESULT_STRING_SIZE: usize = 64;

fn result_name(value: MimiResult) -> Option<&'static str> {
    Some(match value {
        MIMI_SUCCESS => "MIMI_SUCCESS",
        MIMI_TIMEOUT_EXPIRED => "MIMI_TIMEOUT_EXPIRED",
        MIMI_ERROR_VALIDATION_FAILURE => "MIMI_ERROR_VALIDATION_FAILURE",
        MIMI_ERROR_RUNTIME_FAILURE => "MIMI_ERROR_RUNTIME_FAILURE",
        MIMI_ERROR_HANDLE_INVALID => "MIMI_ERROR_HANDLE_INVALID",
        MIMI_ERROR_WRONG_THREAD => "MIMI_ERROR_WRONG_THREAD",
        MIMI_ERROR_CALL_ORDER_INVALID => "MIMI_ERROR_CALL_ORDER_INVALID",
        MIMI_ERROR_SIZE_INSUFFICIENT => "MIMI_ERROR_SIZE_INSUFFICIENT",
        MIMI_ERROR_FEATURE_UNSUPPORTED => "MIMI_ERROR_FEATURE_UNSUPPORTED",
        MIMI_ERROR_EXTENSION_NOT_PRESENT => "MIMI_ERROR_EXTENSION_NOT_PRESENT",
        MIMI_ERROR_FUNCTION_UNSUPPORTED => "MIMI_ERROR_FUNCTION_UNSUPPORTED",
        MIMI_ERROR_API_VERSION_UNSUPPORTED => "MIMI_ERROR_API_VERSION_UNSUPPORTED",
        MIMI_ERROR_LIMIT_REACHED => "MIMI_ERROR_LIMIT_REACHED",
        MIMI_ERROR_FILE_ACCESS_ERROR => "MIMI_ERROR_FILE_ACCESS_ERROR",
        MIMI_ERROR_INITIALIZATION_FAILED => "MIMI_ERROR_INITIALIZATION_FAILED",
        _ => return None,
    })
}

/// A result's name, or `MIMI_UNKNOWN_SUCCESS_<n>` / `MIMI_UNKNOWN_FAILURE_<n>`.
pub(crate) fn name_of(value: MimiResult) -> String {
    match result_name(value) {
        Some(name) => name.to_string(),
        None if value >= 0 => format!("MIMI_UNKNOWN_SUCCESS_{value}"),
        None => format!("MIMI_UNKNOWN_FAILURE_{}", value.unsigned_abs()),
    }
}

/// Writes a result's name (`"MIMI_ERROR_HANDLE_INVALID"`) into `buffer`,
/// which holds `MIMI_MAX_RESULT_STRING_SIZE` bytes. A code this library
/// doesn't know is named `MIMI_UNKNOWN_SUCCESS_<n>` or
/// `MIMI_UNKNOWN_FAILURE_<n>`. Any thread may call it.
///
/// # Safety
/// `buffer` is null or holds `MIMI_MAX_RESULT_STRING_SIZE` bytes.
///
/// @thread any
/// @errors VALIDATION_FAILURE
/// @param buffer array=MIMI_MAX_RESULT_STRING_SIZE
/// @global
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiResultToString(value: MimiResult, buffer: *mut c_char) -> MimiResult {
    if buffer.is_null() {
        return MIMI_ERROR_VALIDATION_FAILURE;
    }
    let name = name_of(value);
    let bytes = name.as_bytes();
    let len = bytes.len().min(MIMI_MAX_RESULT_STRING_SIZE - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast(), len);
        *buffer.add(len) = 0;
    }
    MIMI_SUCCESS
}
