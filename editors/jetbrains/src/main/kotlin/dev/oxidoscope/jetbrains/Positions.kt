package dev.oxidoscope.jetbrains

/**
 * Conversions between document offsets and protocol positions (zero-based line, UTF-16
 * column). Kotlin strings are UTF-16, so the column is `offset - lineStart`. IntelliJ
 * documents always use `\n`. Pure functions on [CharSequence]: no platform types.
 */
fun offsetToPosition(text: CharSequence, offset: Int): Position {
    val end = offset.coerceIn(0, text.length)
    var line = 0
    var lineStart = 0
    for (i in 0 until end) {
        if (text[i] == '\n') {
            line++
            lineStart = i + 1
        }
    }
    return Position(line, end - lineStart)
}

/** Clamps the line to the last line and the column to the line length (without the break). */
fun positionToOffset(text: CharSequence, position: Position): Int {
    var line = 0
    var lineStart = 0
    while (line < position.line) {
        val next = indexOfLineBreak(text, lineStart)
        if (next < 0) break
        lineStart = next + 1
        line++
    }
    val lineEnd = indexOfLineBreak(text, lineStart).let { if (it < 0) text.length else it }
    return lineStart + position.character.coerceIn(0, lineEnd - lineStart)
}

private fun indexOfLineBreak(text: CharSequence, from: Int): Int {
    for (i in from until text.length) if (text[i] == '\n') return i
    return -1
}
