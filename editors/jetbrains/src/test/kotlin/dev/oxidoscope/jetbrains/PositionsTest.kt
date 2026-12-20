package dev.oxidoscope.jetbrains

import kotlin.test.Test
import kotlin.test.assertEquals

class PositionsTest {
    private fun pos(line: Int, character: Int) = Position(line, character)

    @Test
    fun asciiOffsetToPosition() {
        val text = "fn main() {\n    let x = 1;\n}\n"
        assertEquals(pos(0, 0), offsetToPosition(text, 0))
        assertEquals(pos(0, 11), offsetToPosition(text, 11))
        assertEquals(pos(1, 0), offsetToPosition(text, 12))
        assertEquals(pos(1, 8), offsetToPosition(text, 20))
        assertEquals(pos(3, 0), offsetToPosition(text, text.length))
    }

    @Test
    fun asciiPositionToOffset() {
        val text = "fn main() {\n    let x = 1;\n}\n"
        assertEquals(0, positionToOffset(text, pos(0, 0)))
        assertEquals(20, positionToOffset(text, pos(1, 8)))
        assertEquals(text.length, positionToOffset(text, pos(3, 0)))
    }

    @Test
    fun tabsCountAsOneUnit() {
        val text = "\t\tlet x;"
        assertEquals(pos(0, 2), offsetToPosition(text, 2))
        assertEquals(2, positionToOffset(text, pos(0, 2)))
    }

    @Test
    fun emojiBeforeCaretCountsTwoUnits() {
        val text = "// \uD83E\uDD80 crab\nlet y;"
        val crabEnd = text.indexOf("crab") + "crab".length
        assertEquals(pos(0, 3 + 2 + 1 + 4), offsetToPosition(text, crabEnd))
        assertEquals(crabEnd, positionToOffset(text, pos(0, 10)))
        assertEquals(pos(1, 2), offsetToPosition(text, text.length - 4))
    }

    @Test
    fun roundTrip() {
        val text = "a\n\uD83E\uDD80\t b\n\nlast"
        for (offset in 0..text.length) {
            assertEquals(offset, positionToOffset(text, offsetToPosition(text, offset)))
        }
    }

    @Test
    fun linePastEndClampsToLastLine() {
        val text = "one\ntwo"
        assertEquals(4, positionToOffset(text, pos(9, 0)))
        assertEquals(text.length, positionToOffset(text, pos(9, 99)))
    }

    @Test
    fun characterPastLineEndClampsToLineLength() {
        val text = "one\ntwo\n"
        assertEquals(3, positionToOffset(text, pos(0, 99)))
        assertEquals(7, positionToOffset(text, pos(1, 99)))
    }

    @Test
    fun negativeCharacterClampsToLineStart() {
        assertEquals(4, positionToOffset("one\ntwo", pos(1, -3)))
    }

    @Test
    fun emptyText() {
        assertEquals(pos(0, 0), offsetToPosition("", 0))
        assertEquals(pos(0, 0), offsetToPosition("", 5))
        assertEquals(0, positionToOffset("", pos(0, 0)))
        assertEquals(0, positionToOffset("", pos(4, 4)))
    }
}
