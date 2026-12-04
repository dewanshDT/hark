use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;

use super::objc::app_name;
use crate::SecureInput;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

fn owner() -> Option<String> {
    let raw = unsafe { CGSessionCopyCurrentDictionary() };
    if raw.is_null() {
        return None;
    }
    let dict: CFDictionary<CFString, CFType> = unsafe { CFDictionary::wrap_under_create_rule(raw) };
    let key = CFString::new("kCGSessionSecureInputPID");
    let pid = dict.find(&key)?.downcast::<CFNumber>()?.to_i32()?;
    app_name(pid).filter(|n| !n.is_empty())
}

pub(crate) fn secure_input() -> Option<SecureInput> {
    (unsafe { IsSecureEventInputEnabled() } != 0).then(|| SecureInput { owner: owner() })
}
