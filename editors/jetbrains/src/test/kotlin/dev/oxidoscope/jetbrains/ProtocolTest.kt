package dev.oxidoscope.jetbrains

import kotlin.test.Test
import kotlin.test.assertEquals

class ProtocolTest {
    @Test
    fun decodesUiMessages() {
        assertEquals(UiMessage.Ready, Wire.decode("""{"type":"ready"}"""))
        assertEquals(UiMessage.Ping(7), Wire.decode("""{"type":"ping","id":7}"""))
        assertEquals(
            UiMessage.Log("info", "[S3] \"quoted\" \u2028"),
            Wire.decode("""{"type":"log","level":"info","message":"[S3] \"quoted\" \u2028"}"""),
        )
        val reveal = """{"type":"reveal","uri":"file:///a.rs","range":{"start":{"line":1,"character":2},"end":{"line":3,"character":4}}}"""
        assertEquals(
            UiMessage.Reveal("file:///a.rs", Range(Position(1, 2), Position(3, 4))),
            Wire.decode(reveal),
        )
    }

    @Test
    fun encodesHostMessagesWithTypeTag() {
        assertEquals("""{"type":"pong","id":3}""", Wire.encode(HostMessage.Pong(3)))
        assertEquals(
            """{"type":"caret","uri":"u","position":{"line":1,"character":2}}""",
            Wire.encode(HostMessage.Caret("u", Position(1, 2))),
        )
        assertEquals(
            """{"type":"theme","kind":"dark","tokens":{"--ox-bg":"#000000"}}""",
            Wire.encode(HostMessage.Theme("dark", mapOf("--ox-bg" to "#000000"))),
        )
        assertEquals(
            """{"type":"document","uri":"u","text":"a\nb","version":5}""",
            Wire.encode(HostMessage.Document("u", "a\nb", 5)),
        )
    }
}
