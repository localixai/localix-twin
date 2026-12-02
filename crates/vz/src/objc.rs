//! Foundation values from Rust ones and back.

use objc2::rc::Retained;
use objc2_foundation::{NSData, NSError, NSString, NSURL};
use std::path::Path;

pub(crate) fn string(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

pub(crate) fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&string(&path.to_string_lossy()))
}

pub(crate) fn data(bytes: &[u8]) -> Retained<NSData> {
    NSData::with_bytes(bytes)
}

pub(crate) fn describe(e: &NSError) -> String {
    e.localizedDescription().to_string()
}
