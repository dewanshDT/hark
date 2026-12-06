package dev.dewansh.hark.service

interface NativeListener {
    fun onEvent(json: String)
}

/** JNI surface of `libhark_ffi.so`; the Rust side is `hark-ffi/src/android/jni_api.rs`. */
object Native {
    private var loaded = false

    @Synchronized
    fun load() {
        if (!loaded) {
            System.loadLibrary("hark_ffi")
            loaded = true
        }
    }

    @JvmStatic external fun init(config: String, data: String, models: String, listener: NativeListener): Boolean

    @JvmStatic external fun key()

    @JvmStatic external fun esc()

    @JvmStatic external fun audio(samples: FloatArray, len: Int)

    @JvmStatic external fun inserted(ok: Boolean)

    @JvmStatic external fun micFailed(denied: Boolean)

    @JvmStatic external fun target(app: String)

    @JvmStatic external fun preload()

    @JvmStatic external fun unload()

    @JvmStatic external fun shutdown()

    @JvmStatic external fun downloadModel(id: String): String
}
