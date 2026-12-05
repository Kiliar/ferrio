use std::fmt::Display;

use napi::Error;

pub(crate) fn to_js_error(error: impl Display) -> Error {
    Error::from_reason(error.to_string())
}
