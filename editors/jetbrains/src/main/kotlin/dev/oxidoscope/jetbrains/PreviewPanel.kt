package dev.oxidoscope.jetbrains

import com.intellij.openapi.Disposable
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.diagnostic.thisLogger
import com.intellij.openapi.editor.EditorFactory
import com.intellij.openapi.editor.event.CaretEvent
import com.intellij.openapi.editor.event.CaretListener
import com.intellij.openapi.editor.event.DocumentEvent
import com.intellij.openapi.editor.event.DocumentListener
import com.intellij.openapi.fileEditor.FileDocumentManager
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.fileEditor.FileEditorManagerEvent
import com.intellij.openapi.fileEditor.FileEditorManagerListener
import com.intellij.openapi.fileEditor.OpenFileDescriptor
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.Disposer
import com.intellij.openapi.vfs.VirtualFileManager
import com.intellij.ui.jcef.JBCefBrowser
import com.intellij.ui.jcef.JBCefBrowserBase
import com.intellij.ui.jcef.JBCefJSQuery
import com.intellij.util.Alarm
import javax.swing.JComponent

/**
 * Hosts the shared preview UI (ui/dist, bundled under /ui) in a JCEF browser and bridges
 * messages both ways. Message shapes mirror ui/src/host/protocol.ts.
 */
class PreviewPanel(private val project: Project) : Disposable {
    private val browser = JBCefBrowser()
    private val toShell = JBCefJSQuery.create(browser as JBCefBrowserBase)
    private val debounce = Alarm(Alarm.ThreadToUse.SWING_THREAD, this)
    private var ready = false

    val component: JComponent get() = browser.component

    init {
        toShell.addHandler { json ->
            ApplicationManager.getApplication().invokeLater { onUiMessage(json) }
            null
        }
        browser.loadHTML(buildPage())
        subscribeToEditors()
    }

    /**
     * Skeleton approach: inline the bundle into one HTML string. Spike S3 evaluates serving
     * /ui through a JCEF resource handler instead, which the WASM module will need.
     */
    private fun buildPage(): String {
        fun resource(name: String) =
            javaClass.getResource("/ui/$name")?.readText() ?: error("missing /ui/$name in plugin resources")
        val bridge = "window.__oxidoscopeHost = { postMessage: function (msg) { ${toShell.inject("msg")} } };"
        return """
            <!doctype html>
            <html lang="en">
            <head>
              <meta charset="UTF-8">
              <style>${resource("oxidoscope.css")}</style>
              <script>$bridge</script>
            </head>
            <body>
              <div id="app"></div>
              <script type="module">${resource("oxidoscope.js").replace("</script", "<\\/script")}</script>
            </body>
            </html>
        """.trimIndent()
    }

    private fun onUiMessage(json: String) {
        when (Json.stringField(json, "type")) {
            "ready" -> {
                ready = true
                sendDocument()
            }
            "reveal" -> reveal(json)
            "log" -> thisLogger().info("[ui] ${Json.stringField(json, "message")}")
        }
    }

    private fun subscribeToEditors() {
        project.messageBus.connect(this).subscribe(
            FileEditorManagerListener.FILE_EDITOR_MANAGER,
            object : FileEditorManagerListener {
                override fun selectionChanged(event: FileEditorManagerEvent) = sendDocument()
            },
        )
        val multicaster = EditorFactory.getInstance().eventMulticaster
        multicaster.addDocumentListener(object : DocumentListener {
            override fun documentChanged(event: DocumentEvent) {
                val active = activeRustEditor() ?: return
                if (event.document == active.document) {
                    debounce.cancelAllRequests()
                    debounce.addRequest({ sendDocument() }, DEBOUNCE_MS)
                }
            }
        }, this)
        multicaster.addCaretListener(object : CaretListener {
            override fun caretPositionChanged(event: CaretEvent) {
                if (event.editor == activeRustEditor()) sendCaret()
            }
        }, this)
    }

    private fun activeRustEditor() =
        FileEditorManager.getInstance(project).selectedTextEditor
            ?.takeIf { it.virtualFile?.extension == "rs" }

    private fun sendDocument() {
        val editor = activeRustEditor() ?: return
        if (!ready) return
        val file = editor.virtualFile ?: return
        post(
            """{"type":"document","uri":${Json.string(file.url)},"text":${Json.string(editor.document.text)},""" +
                """"version":${editor.document.modificationStamp}}""",
        )
        sendCaret()
    }

    private fun sendCaret() {
        val editor = activeRustEditor() ?: return
        if (!ready) return
        val file = editor.virtualFile ?: return
        val pos = editor.caretModel.logicalPosition
        // Logical column counts characters; it matches UTF-16 except for tabs and surrogate pairs.
        // Spike S3 replaces this with an offset-based UTF-16 conversion.
        post("""{"type":"caret","uri":${Json.string(file.url)},"position":{"line":${pos.line},"character":${pos.column}}}""")
    }

    private fun reveal(json: String) {
        val url = Json.stringField(json, "uri") ?: return
        val line = Json.intField(json, "line") ?: return
        val file = VirtualFileManager.getInstance().findFileByUrl(url) ?: return
        val document = FileDocumentManager.getInstance().getDocument(file) ?: return
        val offset = document.getLineStartOffset(line.coerceIn(0, document.lineCount - 1))
        OpenFileDescriptor(project, file, offset).navigate(true)
    }

    private fun post(json: String) {
        browser.cefBrowser.executeJavaScript("window.__oxidoscopeReceive && window.__oxidoscopeReceive($json);", "", 0)
    }

    override fun dispose() {
        Disposer.dispose(toShell)
        Disposer.dispose(browser)
    }

    private companion object {
        const val DEBOUNCE_MS = 100
    }
}
