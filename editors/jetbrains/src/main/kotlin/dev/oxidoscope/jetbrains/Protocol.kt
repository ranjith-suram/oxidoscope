package dev.oxidoscope.jetbrains

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * Protocol v1, mirroring ui/src/host/protocol.ts. Positions are zero-based line + UTF-16
 * column. The `type` class discriminator is the wire tag.
 */
@Serializable
data class Position(val line: Int, val character: Int)

@Serializable
data class Range(val start: Position, val end: Position)

/** UI → shell */
@Serializable
sealed interface UiMessage {
    @Serializable
    @SerialName("ready")
    data object Ready : UiMessage

    @Serializable
    @SerialName("reveal")
    data class Reveal(val uri: String, val range: Range) : UiMessage

    @Serializable
    @SerialName("log")
    data class Log(val level: String, val message: String) : UiMessage

    @Serializable
    @SerialName("ping")
    data class Ping(val id: Int) : UiMessage
}

/** Shell → UI */
@Serializable
sealed interface HostMessage {
    @Serializable
    @SerialName("document")
    data class Document(val uri: String, val text: String, val version: Long) : HostMessage

    @Serializable
    @SerialName("caret")
    data class Caret(val uri: String, val position: Position) : HostMessage

    @Serializable
    @SerialName("theme")
    data class Theme(val kind: String, val tokens: Map<String, String>) : HostMessage

    @Serializable
    @SerialName("pong")
    data class Pong(val id: Int) : HostMessage
}

internal object Wire {
    private val json = Json {
        classDiscriminator = "type"
        ignoreUnknownKeys = true
    }

    fun decode(text: String): UiMessage = json.decodeFromString(UiMessage.serializer(), text)

    fun encode(message: HostMessage): String = json.encodeToString(HostMessage.serializer(), message)
}
