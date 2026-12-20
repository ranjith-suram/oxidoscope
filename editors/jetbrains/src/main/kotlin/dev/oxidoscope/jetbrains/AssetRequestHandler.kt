package dev.oxidoscope.jetbrains

import org.cef.browser.CefBrowser
import org.cef.callback.CefCallback
import org.cef.handler.CefRequestHandlerAdapter
import org.cef.handler.CefResourceHandler
import org.cef.handler.CefResourceRequestHandler
import org.cef.handler.CefResourceRequestHandlerAdapter
import org.cef.misc.BoolRef
import org.cef.misc.IntRef
import org.cef.network.CefRequest
import org.cef.network.CefResponse
import java.lang.reflect.InvocationHandler
import java.lang.reflect.Method
import java.lang.reflect.Proxy
import java.net.URI
import java.security.SecureRandom
import java.util.Base64

/**
 * Serves the bundled UI (the plugin jar's /ui directory) under a fixed origin and blocks
 * everything else: navigations elsewhere are cancelled and any other request gets a 403, so
 * the preview page cannot reach the network (spike S3, R4).
 *
 * index.html is rewritten on the way out: the JS bridge to the shell is injected before the
 * first script, and the dev flag is set on `<body>`.
 */
internal class AssetRequestHandler(
    private val bridgeScript: String,
    private val dev: Boolean,
) : CefRequestHandlerAdapter() {

    private val resources = object : CefResourceRequestHandlerAdapter() {
        override fun getResourceHandler(browser: CefBrowser?, frame: org.cef.browser.CefFrame?, request: CefRequest): CefResourceHandler =
            respond(request.url)
    }

    override fun onBeforeBrowse(
        browser: CefBrowser?,
        frame: org.cef.browser.CefFrame?,
        request: CefRequest,
        userGesture: Boolean,
        isRedirect: Boolean,
    ): Boolean = !(request.url.startsWith("$ORIGIN/") || isLocalScheme(request.url))

    override fun getResourceRequestHandler(
        browser: CefBrowser?,
        frame: org.cef.browser.CefFrame?,
        request: CefRequest,
        isNavigation: Boolean,
        isDownload: Boolean,
        requestInitiator: String?,
        disableDefaultHandling: BoolRef?,
    ): CefResourceRequestHandler? = if (isLocalScheme(request.url)) null else resources

    private fun isLocalScheme(url: String): Boolean =
        LOCAL_SCHEMES.any { url.startsWith("$it:") }

    private fun respond(url: String): CefResourceHandler {
        if (!url.startsWith("$ORIGIN/")) return Reply(403, "text/plain", "forbidden".toByteArray()).handler()
        val path = runCatching { URI(url).path }.getOrNull() ?: return Reply(400, "text/plain", ByteArray(0)).handler()
        val name = path.removePrefix("/").ifEmpty { "index.html" }
        if (!SAFE_NAME.matches(name)) return Reply(404, "text/plain", "not found".toByteArray()).handler()
        val bytes = javaClass.getResourceAsStream("/ui/$name")?.use { it.readBytes() }
            ?: return Reply(404, "text/plain", "not found".toByteArray()).handler()
        if (name != "index.html") return Reply(200, mimeType(name), bytes).handler()

        val nonce = ByteArray(16).also { SecureRandom().nextBytes(it) }.let { Base64.getEncoder().encodeToString(it) }
        val html = String(bytes, Charsets.UTF_8)
            .replaceFirst("<script", "<script nonce=\"$nonce\">$bridgeScript</script>\n    <script", ignoreCase = false)
            .replace("<script type=\"module\"", "<script nonce=\"$nonce\" type=\"module\"")
            .replaceFirst("<body>", if (dev) "<body data-oxidoscope-dev=\"true\">" else "<body>")
        return Reply(200, "text/html", html.toByteArray(), mapOf("Content-Security-Policy" to csp(nonce))).handler()
    }

    /** Same shape as the VS Code shell's CSP: nonce-based scripts, no eval, workers from blob:. */
    private fun csp(nonce: String) = listOf(
        "default-src 'none'",
        "script-src 'nonce-$nonce' 'wasm-unsafe-eval'",
        "style-src 'self' 'unsafe-inline'",
        "worker-src blob:",
        "connect-src 'self'",
        "font-src 'self'",
        "img-src 'self' data:",
    ).joinToString("; ")

    private fun mimeType(name: String) = when (name.substringAfterLast('.', "").lowercase()) {
        "html" -> "text/html"
        "js", "mjs" -> "text/javascript"
        "css" -> "text/css"
        "wasm" -> "application/wasm"
        "json" -> "application/json"
        "svg" -> "image/svg+xml"
        else -> "application/octet-stream"
    }

    /**
     * One canned HTTP response. CefResourceHandler gained `open`/`read`/`skip` (taking callback
     * types that older IDEs lack) in 2026.2 while keeping the old methods abstract, so it is
     * implemented through a dynamic proxy that answers both generations by method name.
     */
    private class Reply(
        private val status: Int,
        private val mime: String,
        private val body: ByteArray,
        private val headers: Map<String, String> = emptyMap(),
    ) : InvocationHandler {
        private var offset = 0

        fun handler(): CefResourceHandler = Proxy.newProxyInstance(
            CefResourceHandler::class.java.classLoader,
            arrayOf(CefResourceHandler::class.java),
            this,
        ) as CefResourceHandler

        override fun invoke(proxy: Any, method: Method, args: Array<out Any?>?): Any? {
            val a = args ?: emptyArray()
            return when (method.name) {
                "processRequest" -> {
                    (a[1] as CefCallback).Continue()
                    true
                }
                "open" -> {
                    (a[1] as BoolRef).set(true)
                    true
                }
                "getResponseHeaders" -> {
                    val response = a[0] as CefResponse
                    response.status = status
                    response.mimeType = mime
                    headers.forEach { (name, value) -> response.setHeaderByName(name, value, true) }
                    (a[1] as IntRef).set(body.size)
                    null
                }
                "readResponse", "read" -> {
                    val out = a[0] as ByteArray
                    val count = minOf(a[1] as Int, body.size - offset)
                    if (count <= 0) {
                        (a[2] as IntRef).set(0)
                        false
                    } else {
                        System.arraycopy(body, offset, out, 0, count)
                        offset += count
                        (a[2] as IntRef).set(count)
                        true
                    }
                }
                "skip" -> {
                    val count = minOf(a[0] as Long, (body.size - offset).toLong())
                    offset += count.toInt()
                    val skipped = a[1]!!
                    skipped.javaClass.getMethod("set", java.lang.Long.TYPE).invoke(skipped, count)
                    true
                }
                "cancel" -> null
                "hashCode" -> System.identityHashCode(proxy)
                "equals" -> proxy === a[0]
                "toString" -> "Reply($status, $mime)"
                else -> error("unexpected CefResourceHandler method ${method.name}")
            }
        }
    }

    companion object {
        const val HOST = "oxidoscope.localhost"
        const val ORIGIN = "http://$HOST"
        const val INDEX_URL = "$ORIGIN/index.html"
        private val LOCAL_SCHEMES = listOf("blob", "data", "about")
        private val SAFE_NAME = Regex("[A-Za-z0-9._-]+")
    }
}
