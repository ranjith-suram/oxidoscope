package dev.oxidoscope.jetbrains

import com.intellij.ide.ui.LafManagerListener
import com.intellij.openapi.Disposable
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.diagnostic.thisLogger
import com.intellij.openapi.editor.EditorFactory
import com.intellij.openapi.editor.ScrollType
import com.intellij.openapi.editor.colors.EditorColorsListener
import com.intellij.openapi.editor.colors.EditorColorsManager
import com.intellij.openapi.editor.event.CaretEvent
import com.intellij.openapi.editor.event.CaretListener
import com.intellij.openapi.editor.event.DocumentEvent
import com.intellij.openapi.editor.event.DocumentListener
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
import kotlinx.serialization.SerializationException
import javax.swing.JComponent

/**
 * Hosts the shared preview UI (ui/dist, bundled under /ui) in a JCEF browser and bridges
 * messages both ways (protocol v1, see Protocol.kt and ui/src/host/protocol.ts).
 *
 * By default the bundle is served from the plugin jar by [AssetRequestHandler]; the system
 * property `oxidoscope.jcef.inline=true` selects the skeleton's inline-HTML page instead, which
 * cannot load the WASM module.
 */
class PreviewPanel(private val project: Project) : Disposable {
    private val browser = JBCefBrowser()
    private val toShell = JBCefJSQuery.create(browser as JBCefBrowserBase)
    private val debounce = Alarm(Alarm.ThreadToUse.SWING_THREAD, this)
    private val dev = System.getProperty("oxidoscope.dev") == "true" ||
        ApplicationManager.getApplication().isInternal
    private val bridgeScript = "window.__oxidoscopeHost = { postMessage: function (msg) { ${toShell.inject("msg")} } };"
    private var requestHandler: AssetRequestHandler? = null
    private var ready = false
    @Volatile private var disposed = false

    val component: JComponent get() = browser.component

    init {
        toShell.addHandler { text ->
            ApplicationManager.getApplication().invokeLater { onUiMessage(text) }
            null
        }
        if (System.getProperty("oxidoscope.jcef.inline") == "true") {
            browser.loadHTML(inlinePage())
        } else {
            val handler = AssetRequestHandler(bridgeScript, dev)
            requestHandler = handler
            browser.jbCefClient.addRequestHandler(handler, browser.cefBrowser)
            browser.loadURL(AssetRequestHandler.INDEX_URL)
        }
        subscribeToEditors()
        subscribeToTheme()
    }

    private fun inlinePage(): String {
        fun resource(name: String) =
            javaClass.getResource("/ui/$name")?.readText() ?: error("missing /ui/$name in plugin resources")
        return """
            <!doctype html>
            <html lang="en">
            <head>
              <meta charset="UTF-8">
              <style>${resource("oxidoscope.css")}</style>
              <script>$bridgeScript</script>
            </head>
            <body${if (dev) " data-oxidoscope-dev=\"true\"" else ""}>
              <div id="app"></div>
              <script type="module">${resource("oxidoscope.js").replace("</script", "<\\/script")}</script>
            </body>
            </html>
        """.trimIndent()
    }

    private fun onUiMessage(text: String) {
        val message = try {
            Wire.decode(text)
        } catch (e: SerializationException) {
            thisLogger().warn("[ui] undecodable message: ${text.take(200)}", e)
            return
        }
        when (message) {
            UiMessage.Ready -> {
                ready = true
                sendTheme()
                sendDocument()
            }
            is UiMessage.Reveal -> reveal(message)
            is UiMessage.Log -> when (message.level) {
                "error" -> thisLogger().warn("[ui] ${message.message}")
                "warn" -> thisLogger().warn("[ui] ${message.message}")
                else -> thisLogger().info("[ui] ${message.message}")
            }
            is UiMessage.Ping -> post(HostMessage.Pong(message.id))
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

    private fun subscribeToTheme() {
        val connection = ApplicationManager.getApplication().messageBus.connect(this)
        connection.subscribe(LafManagerListener.TOPIC, LafManagerListener { sendThemeLater() })
        connection.subscribe(EditorColorsManager.TOPIC, EditorColorsListener { sendThemeLater() })
    }

    private fun activeRustEditor() =
        FileEditorManager.getInstance(project).selectedTextEditor
            ?.takeIf { it.virtualFile?.extension == "rs" }

    private fun sendTheme() {
        if (ready) post(Theme.message())
    }

    private fun sendThemeLater() {
        ApplicationManager.getApplication().invokeLater({ sendTheme() }, { disposed })
    }

    private fun sendDocument() {
        val editor = activeRustEditor() ?: return
        if (!ready) return
        val file = editor.virtualFile ?: return
        post(HostMessage.Document(file.url, editor.document.text, editor.document.modificationStamp))
        sendCaret()
    }

    private fun sendCaret() {
        val editor = activeRustEditor() ?: return
        if (!ready) return
        val file = editor.virtualFile ?: return
        val position = offsetToPosition(editor.document.charsSequence, editor.caretModel.offset)
        post(HostMessage.Caret(file.url, position))
    }

    private fun reveal(message: UiMessage.Reveal) {
        val file = VirtualFileManager.getInstance().findFileByUrl(message.uri) ?: return
        val editor = FileEditorManager.getInstance(project)
            .openTextEditor(OpenFileDescriptor(project, file), true) ?: return
        val text = editor.document.charsSequence
        val start = positionToOffset(text, message.range.start)
        val end = positionToOffset(text, message.range.end)
        editor.caretModel.moveToOffset(start)
        editor.selectionModel.setSelection(start, end)
        editor.scrollingModel.scrollToCaret(ScrollType.MAKE_VISIBLE)
    }

    private fun post(message: HostMessage) {
        browser.cefBrowser.executeJavaScript(
            "window.__oxidoscopeReceive && window.__oxidoscopeReceive(${Wire.encode(message)});",
            "",
            0,
        )
    }

    override fun dispose() {
        disposed = true
        Disposer.dispose(toShell)
        requestHandler?.let { browser.jbCefClient.removeRequestHandler(it, browser.cefBrowser) }
        Disposer.dispose(browser)
    }

    private companion object {
        const val DEBOUNCE_MS = 100
    }
}
