package dev.oxidoscope.jetbrains

/**
 * Minimal JSON helpers so the skeleton needs no serialization library. Replaced by
 * generated Kotlin types (`cargo xtask gen-types`) plus kotlinx.serialization later.
 */
internal object Json {
    fun string(value: String): String = buildString(value.length + 2) {
        append('"')
        for (c in value) {
            when (c) {
                '"' -> append("\\\"")
                '\\' -> append("\\\\")
                '\n' -> append("\\n")
                '\r' -> append("\\r")
                '\t' -> append("\\t")
                ' ' -> append("\\u2028")
                ' ' -> append("\\u2029")
                else -> if (c < ' ') append("\\u%04x".format(c.code)) else append(c)
            }
        }
        append('"')
    }

    /** First `"name":"value"` in [json]; enough for the flat messages the UI sends today. */
    fun stringField(json: String, name: String): String? =
        Regex("\"$name\"\\s*:\\s*\"((?:[^\"\\\\]|\\\\.)*)\"").find(json)?.groupValues?.get(1)
            ?.replace("\\\"", "\"")?.replace("\\\\", "\\")

    /** First `"name":123` in [json]. */
    fun intField(json: String, name: String): Int? =
        Regex("\"$name\"\\s*:\\s*(-?\\d+)").find(json)?.groupValues?.get(1)?.toIntOrNull()
}
