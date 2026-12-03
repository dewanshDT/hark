use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};

use crate::{Error, Result};

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

const STATUS_ENABLED: isize = 1;

fn service() -> Result<Retained<AnyObject>> {
    let class = AnyClass::get(c"SMAppService").ok_or(Error::Unsupported)?;
    Ok(unsafe { msg_send![class, mainAppService] })
}

pub(crate) fn login_item_enabled() -> bool {
    let Ok(service) = service() else {
        return false;
    };
    let status: isize = unsafe { msg_send![&*service, status] };
    status == STATUS_ENABLED
}

pub(crate) fn set_login_item(enabled: bool) -> Result<()> {
    let service = service()?;
    let mut error: *mut AnyObject = std::ptr::null_mut();
    let ok: Bool = unsafe {
        if enabled {
            msg_send![&*service, registerAndReturnError: &mut error as *mut *mut AnyObject]
        } else {
            msg_send![&*service, unregisterAndReturnError: &mut error as *mut *mut AnyObject]
        }
    };
    if ok.as_bool() {
        return Ok(());
    }
    let reason = if error.is_null() {
        "unknown error".to_string()
    } else {
        let desc: Retained<AnyObject> = unsafe { msg_send![&*error, localizedDescription] };
        super::objc::to_rust(&desc)
    };
    Err(Error::System(format!("login item: {reason}")))
}
