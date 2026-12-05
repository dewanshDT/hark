package dev.dewansh.hark.service

import org.json.JSONObject

/** What the Rust session host asks the platform to show; mirrors `hark_session::UiState`. */
data class UiState(
    val state: String,
    val warming: Boolean,
    val caption: String,
    val stableWords: Int,
    val text: String,
    val original: String,
    val fixes: Int,
    val error: String?,
    val modelLoaded: Boolean,
    val target: String?,
) {
    val dictating: Boolean get() = state == "listening" || state == "finishing" || state == "cleaning"

    companion object {
        val IDLE = UiState("idle", false, "", 0, "", "", 0, null, false, null)

        fun fromJson(o: JSONObject) = UiState(
            state = o.getString("state"),
            warming = o.optBoolean("warming"),
            caption = o.optString("caption"),
            stableWords = o.optInt("stable_words"),
            text = o.optString("text"),
            original = o.optString("original"),
            fixes = o.optInt("fixes"),
            error = if (o.isNull("error")) null else o.getString("error"),
            modelLoaded = o.optBoolean("model_loaded"),
            target = if (o.isNull("target")) null else o.getString("target"),
        )
    }
}

/** One event from the session host. */
sealed class HostEvent {
    data class State(val ui: UiState) : HostEvent()

    data object StartMic : HostEvent()

    data object StopMic : HostEvent()

    data class Insert(val text: String, val historyId: Long?) : HostEvent()

    data object Undo : HostEvent()

    companion object {
        fun parse(json: String): HostEvent? {
            val o = JSONObject(json)
            return when (o.getString("type")) {
                "state" -> State(UiState.fromJson(o))
                "start_mic" -> StartMic
                "stop_mic" -> StopMic
                "insert" -> Insert(o.getString("text"), if (o.isNull("history_id")) null else o.getLong("history_id"))
                "undo" -> Undo
                else -> null
            }
        }
    }
}
