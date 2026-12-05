/// Whether the dictation service has a speech model in memory. Always false off Android.
#[flutter_rust_bridge::frb(sync)]
pub fn service_model_loaded() -> bool {
    #[cfg(target_os = "android")]
    {
        crate::android::host::model_loaded()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Asks the dictation service to drop its models when no dictation is running. Returns whether
/// the service was running to be asked.
pub fn service_unload_models() -> bool {
    #[cfg(target_os = "android")]
    {
        crate::android::host::unload()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}
