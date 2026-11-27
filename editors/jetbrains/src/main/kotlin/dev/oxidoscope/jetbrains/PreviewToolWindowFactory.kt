package dev.oxidoscope.jetbrains

import com.intellij.openapi.project.DumbAware
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.Disposer
import com.intellij.openapi.wm.ToolWindow
import com.intellij.openapi.wm.ToolWindowFactory
import com.intellij.ui.components.JBLabel
import com.intellij.ui.content.ContentFactory
import com.intellij.ui.jcef.JBCefApp
import javax.swing.SwingConstants

class PreviewToolWindowFactory : ToolWindowFactory, DumbAware {
    override fun createToolWindowContent(project: Project, toolWindow: ToolWindow) {
        val factory = ContentFactory.getInstance()
        if (!JBCefApp.isSupported()) {
            val label = JBLabel("Oxidoscope needs JCEF, which is not available in this IDE.", SwingConstants.CENTER)
            toolWindow.contentManager.addContent(factory.createContent(label, null, false))
            return
        }
        val panel = PreviewPanel(project)
        val content = factory.createContent(panel.component, null, false)
        Disposer.register(content, panel)
        toolWindow.contentManager.addContent(content)
    }
}
