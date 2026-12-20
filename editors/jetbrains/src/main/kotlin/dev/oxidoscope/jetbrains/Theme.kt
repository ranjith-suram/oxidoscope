package dev.oxidoscope.jetbrains

import com.intellij.ide.ui.LafManager
import com.intellij.openapi.editor.colors.EditorColorsManager
import com.intellij.ui.ColorUtil
import com.intellij.ui.JBColor
import com.intellij.util.ui.JBFont
import com.intellij.util.ui.JBUI
import java.awt.Color

/**
 * Maps IntelliJ colours and fonts to the UI's `--ox-*` tokens. Background, foreground and the
 * monospace font come from the editor colour scheme (the preview sits beside an editor);
 * muted, accent, border and the UI font come from the look-and-feel.
 */
internal object Theme {
    fun message(): HostMessage.Theme {
        val scheme = EditorColorsManager.getInstance().globalScheme
        val background = scheme.defaultBackground
        val dark = ColorUtil.isDark(background)
        val kind = when {
            LafManager.getInstance().currentUIThemeLookAndFeel.name.contains("high contrast", ignoreCase = true) -> "highContrast"
            dark -> "dark"
            else -> "light"
        }
        val uiFont = JBFont.label()
        val tokens = mapOf(
            "--ox-bg" to css(background),
            "--ox-fg" to css(scheme.defaultForeground),
            "--ox-muted" to css(JBUI.CurrentTheme.ContextHelp.FOREGROUND),
            "--ox-accent" to css(JBUI.CurrentTheme.Link.Foreground.ENABLED),
            "--ox-error" to css(JBColor.RED),
            "--ox-border" to css(JBColor.border()),
            "--ox-font" to family(uiFont.family, "sans-serif"),
            "--ox-font-size" to "${uiFont.size}px",
            "--ox-mono" to family(scheme.editorFontName, "monospace"),
            "--ox-mono-size" to "${scheme.editorFontSize}px",
        )
        return HostMessage.Theme(kind, tokens)
    }

    private fun css(color: Color): String = "#%02x%02x%02x".format(color.red, color.green, color.blue)

    private fun family(name: String, generic: String): String = "\"${name.replace("\"", "")}\", $generic"
}
