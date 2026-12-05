//! JNI exports for `dev.dewansh.hark.service.Native`.

use std::path::PathBuf;
use std::sync::OnceLock;

use hark_core::session::ErrorKind;
use hark_models::{CancelToken, ModelStore};
use hark_session::Input;
use jni::objects::{GlobalRef, JClass, JFloatArray, JObject, JString, JValue};
use jni::sys::{jboolean, jint, jstring};
use jni::{JNIEnv, JavaVM};

use super::host;
use crate::paths::{self, Overrides};

static VM: OnceLock<JavaVM> = OnceLock::new();

fn string(env: &mut JNIEnv, s: &JString) -> Option<String> {
    env.get_string(s).ok().map(String::from)
}

fn path(env: &mut JNIEnv, s: &JString) -> Option<PathBuf> {
    string(env, s).filter(|s| !s.is_empty()).map(PathBuf::from)
}

fn notify(vm: &JavaVM, listener: &GlobalRef, json: String) {
    let Ok(mut env) = vm.attach_current_thread_permanently() else {
        return;
    };
    let Ok(arg) = env.new_string(json) else {
        return;
    };
    let result = env.call_method(
        listener,
        "onEvent",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&arg)],
    );
    if result.is_err() {
        let _ = env.exception_clear();
    }
}

/// Sets the file locations and starts the host; `listener.onEvent(json)` gets every event.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_init<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    config: JString<'l>,
    data: JString<'l>,
    models: JString<'l>,
    listener: JObject<'l>,
) -> jboolean {
    let Ok(vm) = env.get_java_vm() else { return 0 };
    let Ok(listener) = env.new_global_ref(&listener) else {
        return 0;
    };
    paths::set_overrides(Overrides {
        config_path: path(&mut env, &config),
        data_dir: path(&mut env, &data),
        models_dir: path(&mut env, &models),
        hark_rs: None,
    });
    let _ = VM.set(vm);
    let Some(vm) = VM.get() else { return 0 };
    let started = host::start(Box::new(move |json| notify(vm, &listener, json)));
    jboolean::from(started.is_ok())
}

/// Sends the talk control press.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_key(_: JNIEnv, _: JClass) {
    host::send(Input::Key);
}

/// Cancel, discard or undo.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_esc(_: JNIEnv, _: JClass) {
    host::send(Input::Esc);
}

/// Pushes `len` mic samples (16 kHz mono floats).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_audio<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
    samples: JFloatArray<'l>,
    len: jint,
) {
    let mut buf = vec![0f32; len.max(0) as usize];
    if env.get_float_array_region(&samples, 0, &mut buf).is_ok() {
        host::send(Input::Audio(buf));
    }
}

/// Reports whether the last insert worked.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_inserted(
    _: JNIEnv,
    _: JClass,
    ok: jboolean,
) {
    host::send(Input::Inserted(ok != 0));
}

/// The microphone could not be opened (`denied` when the permission is missing).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_micFailed(
    _: JNIEnv,
    _: JClass,
    denied: jboolean,
) {
    let kind = if denied != 0 {
        ErrorKind::MicDenied
    } else {
        ErrorKind::MicUnavailable
    };
    host::send(Input::Failed(kind));
}

/// Names the app the next dictation is for (empty for unknown).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_target<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    app: JString<'l>,
) {
    host::send(Input::Target(
        string(&mut env, &app).filter(|s| !s.is_empty()),
    ));
}

/// Loads the speech model ahead of the first dictation.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_preload(_: JNIEnv, _: JClass) {
    host::send(Input::Preload);
}

/// Drops the models when idle.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_unload(_: JNIEnv, _: JClass) {
    host::unload();
}

/// Stops the host.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_shutdown(_: JNIEnv, _: JClass) {
    host::shutdown();
}

/// Downloads a speech model (blocking); returns an empty string, or the error.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dewansh_hark_service_Native_downloadModel<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    id: JString<'l>,
) -> jstring {
    let id = string(&mut env, &id).unwrap_or_default();
    let store = ModelStore::new(paths::models_root());
    let result = store.download(&id, |_| {}, &CancelToken::new());
    let message = result.err().map(|e| e.to_string()).unwrap_or_default();
    env.new_string(message)
        .map_or(std::ptr::null_mut(), JString::into_raw)
}
