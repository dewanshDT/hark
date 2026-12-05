use std::ffi::c_void;

use core_foundation::base::{CFType, TCFType};
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;

use crate::{Error, Result};

type CFStringRef = *const c_void;
type CFTypeRef = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFPreferencesCurrentUser: CFStringRef;
    static kCFPreferencesAnyHost: CFStringRef;
    fn CFPreferencesCopyValue(
        key: CFStringRef,
        app: CFStringRef,
        user: CFStringRef,
        host: CFStringRef,
    ) -> CFTypeRef;
    fn CFPreferencesSetValue(
        key: CFStringRef,
        value: CFTypeRef,
        app: CFStringRef,
        user: CFStringRef,
        host: CFStringRef,
    );
    fn CFPreferencesSynchronize(app: CFStringRef, user: CFStringRef, host: CFStringRef) -> u8;
}

const APP: &str = "com.apple.HIToolbox";
const KEY: &str = "AppleFnUsageType";

pub(crate) fn fn_key_raw() -> Result<Option<i32>> {
    let app = CFString::new(APP);
    let key = CFString::new(KEY);
    unsafe {
        // Drop any cached copy so a change made in System Settings is seen.
        CFPreferencesSynchronize(
            app.as_concrete_TypeRef().cast(),
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        );
        let raw = CFPreferencesCopyValue(
            key.as_concrete_TypeRef().cast(),
            app.as_concrete_TypeRef().cast(),
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        );
        if raw.is_null() {
            return Ok(None);
        }
        let value = CFType::wrap_under_create_rule(raw.cast());
        Ok(value.downcast_into::<CFNumber>().and_then(|n| n.to_i32()))
    }
}

pub(crate) fn set_fn_key_raw(value: i32) -> Result<()> {
    let app = CFString::new(APP);
    let key = CFString::new(KEY);
    let number = CFNumber::from(value);
    unsafe {
        CFPreferencesSetValue(
            key.as_concrete_TypeRef().cast(),
            number.as_concrete_TypeRef().cast(),
            app.as_concrete_TypeRef().cast(),
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        );
        if CFPreferencesSynchronize(
            app.as_concrete_TypeRef().cast(),
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        ) == 0
        {
            return Err(Error::System("could not save the fn key setting".into()));
        }
    }
    Ok(())
}
