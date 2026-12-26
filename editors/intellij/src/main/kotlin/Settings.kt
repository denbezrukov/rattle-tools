package io.github.denbezrukov.rattle

import com.intellij.openapi.Disposable
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.PersistentStateComponent
import com.intellij.openapi.components.RoamingType
import com.intellij.openapi.components.Service
import com.intellij.openapi.components.State
import com.intellij.openapi.components.Storage
import com.intellij.openapi.options.Configurable
import com.intellij.openapi.project.ProjectManager
import com.intellij.platform.lsp.api.LspClientManager
import java.awt.BorderLayout
import javax.swing.JComponent
import javax.swing.JLabel
import javax.swing.JPanel
import javax.swing.JTextField

internal fun settings(): PairSettings =
    ApplicationManager.getApplication().getService(PairSettings::class.java)

@Service(Service.Level.APP)
@State(name = "RattleTools", storages = [Storage("rattleTools.xml", roamingType = RoamingType.DISABLED)])
internal class PairSettings : PersistentStateComponent<PairSettings.Config>, Disposable {
    class Config(var serverPath: String = "")

    // Identity distinguishes the first and last selections in A -> B -> A.
    class Selection(val path: String)
    @Volatile var selection = Selection("")
        private set
    @Volatile private var initialized = false
    @Volatile private var disposed = false

    override fun getState() = Config(selection.path)
    override fun loadState(state: Config) = select(state.serverPath)
    override fun initializeComponent() { initialized = true }
    override fun dispose() { disposed = true }

    @Synchronized
    fun select(path: String) {
        if (selection.path == path) return
        val next = Selection(path)
        selection = next
        if (!initialized) return

        val app = ApplicationManager.getApplication()
        app.invokeLater {
            if (disposed || app.isDisposed || selection !== next) return@invokeLater
            for (project in ProjectManager.getInstance().openProjects) {
                if (project.isDefault || project.isDisposed) continue
                val manager = LspClientManager.getInstance(project)
                manager.stopClients(PairProvider::class.java)
                if (path.isNotBlank()) manager.startClientsIfNeeded(PairProvider::class.java)
            }
        }
    }
}

class PairConfigurable : Configurable {
    private var field: JTextField? = null

    override fun getDisplayName() = "Rattle Tools"

    override fun createComponent(): JComponent {
        val path = JTextField(settings().selection.path, 45)
        field = path
        return JPanel(BorderLayout(0, 6)).apply {
            add(JPanel(BorderLayout(8, 6)).apply {
                add(JLabel("Server executable").apply { labelFor = path }, BorderLayout.WEST)
                add(path, BorderLayout.CENTER)
                add(JLabel("<html>Choose your own copy of rattle-tools outside the project. Use an absolute path without symlinks.<br>" +
                    "Arguments are fixed to <code>lsp --pair</code>. Clear this field for coloring only.</html>"),
                    BorderLayout.SOUTH)
            }, BorderLayout.NORTH)
        }
    }

    override fun getPreferredFocusedComponent() = field
    override fun isModified() = field?.let { it.text != settings().selection.path } ?: false
    override fun apply() { field?.let { settings().select(it.text) } }
    override fun reset() { field?.text = settings().selection.path }
    override fun disposeUIResources() { field = null }
}
