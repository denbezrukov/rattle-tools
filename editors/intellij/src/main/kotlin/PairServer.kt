package io.github.denbezrukov.rattle

import com.intellij.codeInsight.completion.CompletionParameters
import com.intellij.codeInsight.lookup.AutoCompletionPolicy
import com.intellij.codeInsight.lookup.LookupElement
import com.intellij.codeInsight.lookup.LookupElementDecorator
import com.intellij.execution.ExecutionException
import com.intellij.execution.configurations.GeneralCommandLine
import com.intellij.execution.process.BaseProcessHandler
import com.intellij.ide.trustedProjects.TrustedProjects
import com.intellij.notification.NotificationGroupManager
import com.intellij.notification.NotificationType
import com.intellij.openapi.Disposable
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.Service
import com.intellij.openapi.editor.Document
import com.intellij.openapi.editor.EditorFactory
import com.intellij.openapi.editor.event.DocumentEvent
import com.intellij.openapi.editor.event.DocumentListener
import com.intellij.openapi.fileEditor.FileDocumentManager
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.fileEditor.FileEditorManagerListener
import com.intellij.openapi.project.BaseProjectDirectories
import com.intellij.openapi.project.BaseProjectDirectories.Companion.getBaseDirectories
import com.intellij.openapi.project.BaseProjectDirectoriesDiff
import com.intellij.openapi.project.BaseProjectDirectoriesListener
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.Computable
import com.intellij.openapi.vfs.VirtualFile
import com.intellij.platform.lsp.api.Lsp4jClient
import com.intellij.platform.lsp.api.LspClient
import com.intellij.platform.lsp.api.LspClientDescriptor
import com.intellij.platform.lsp.api.LspClientManager
import com.intellij.platform.lsp.api.LspIntegrationProvider
import com.intellij.platform.lsp.api.LspServerListener
import com.intellij.platform.lsp.api.LspServerNotificationsHandler
import com.intellij.platform.lsp.api.LspServerState
import com.intellij.platform.lsp.api.customization.LspCompletionSupport
import com.intellij.platform.lsp.api.customization.LspCustomization
import com.intellij.platform.lsp.api.customization.LspGoToDefinitionCustomizer
import com.intellij.platform.lsp.api.customization.LspGoToDefinitionDisabled
import com.intellij.platform.lsp.api.customization.LspGoToDefinitionSupport
import org.eclipse.lsp4j.CompletionItem
import org.eclipse.lsp4j.InitializeResult
import org.eclipse.lsp4j.PublishDiagnosticsParams
import java.nio.file.Path
import java.util.Collections
import java.util.WeakHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference

private const val TITLE = "Rattle Tools"
private const val SETUP = "In Settings → Tools → Rattle Tools, choose your own copy of rattle-tools outside the project. " +
    "Use an absolute path without symlinks. The executable must support lsp --pair."

private fun Project.pairRoot(): VirtualFile? = getBaseDirectories().singleOrNull()
    ?.takeIf { it.isValid && it.isDirectory && it.isInLocalFileSystem }

private fun Project.session() = getService(PairSession::class.java)

class PairProvider : LspIntegrationProvider {
    override fun fileOpened(project: Project, file: VirtualFile, clientStarter: LspIntegrationProvider.LspClientStarter) {
        if (project.isDefault || project.isDisposed || !file.isInLocalFileSystem) return
        if (!Member.candidate(file.name)) return
        val root = project.pairRoot() ?: return project.session().warn("Open one local folder containing the Rattle pair.")
        val descriptor = PairDescriptor(project, root)
        if (!descriptor.isSupportedFile(file)) return
        if (!TrustedProjects.isProjectTrusted(project)) {
            return project.session().warn("Rattle analysis requires a trusted project. Local highlighting is available.")
        }
        if (settings().selection.path.isBlank()) return project.session().warn(SETUP)
        // The native manager deduplicates by provider, descriptor class, name and roots.
        clientStarter.ensureClientStarted(descriptor)
    }
}

@Service(Service.Level.PROJECT)
internal class PairSession(private val project: Project) : Disposable {
    private val lastWarning = AtomicReference<String?>()
    @Volatile private var child: Process? = null
    @Volatile private var root: Path? = null
    val revision = AtomicLong()
    private val fileRevisions = Member.entries.associateWith { AtomicLong() }

    fun revisionFor(file: Member) = fileRevisions.getValue(file).get()

    init {
        EditorFactory.getInstance().eventMulticaster.addDocumentListener(object : DocumentListener {
            override fun beforeDocumentChange(event: DocumentEvent) {
                FileDocumentManager.getInstance().getFile(event.document)?.let { changed(it) }
            }
        }, this)
        val connection = project.messageBus.connect(this)
        connection.subscribe(BaseProjectDirectories.TOPIC, object : BaseProjectDirectoriesListener {
            override fun changed(project: Project, diff: BaseProjectDirectoriesDiff) {
                if (project.isDisposed) return
                root = null
                revision.incrementAndGet()
                val manager = LspClientManager.getInstance(project)
                manager.stopClients(PairProvider::class.java)
                if (settings().selection.path.isNotBlank()) manager.startClientsIfNeeded(PairProvider::class.java)
            }
        })
        connection.subscribe(FileEditorManagerListener.Before.FILE_EDITOR_MANAGER,
            object : FileEditorManagerListener.Before {
                override fun beforeFileOpened(source: FileEditorManager, file: VirtualFile) = changed(file)
                override fun beforeFileClosed(source: FileEditorManager, file: VirtualFile) = changed(file)
            })
        connection.subscribe(FileEditorManagerListener.FILE_EDITOR_MANAGER, object : FileEditorManagerListener {
            override fun fileClosed(source: FileEditorManager, file: VirtualFile) {
                val dir = root ?: return
                if (project.isDisposed || !file.isInLocalFileSystem || !Member.candidate(file.name)) return
                val member = Member.at(dir, Path.of(file.path)) ?: return
                // IDEA keeps a shared or dirty buffer on the same connection.
                if (source.isFileOpen(file)) return
                val files = FileDocumentManager.getInstance()
                if (files.getCachedDocument(file)?.let(files::isDocumentUnsaved) == true) return
                for (client in LspClientManager.getInstance(project).getClients(PairProvider::class.java)) {
                    (client.descriptor as? PairDescriptor)?.closing(member)
                }
            }
        })
    }

    private fun changed(file: VirtualFile) {
        val dir = root ?: return
        if (!file.isInLocalFileSystem || !Member.candidate(file.name)) return
        val member = Member.at(dir, Path.of(file.path)) ?: return
        revision.incrementAndGet()
        // Editing a hidden document can trigger didOpen without a tab event.
        fileRevisions.getValue(member).incrementAndGet()
    }

    fun runningAt(directory: Path) = directory == root && child?.isAlive == true

    fun warn(message: String) {
        if (project.isDisposed || lastWarning.getAndSet(message) == message) return
        NotificationGroupManager.getInstance().getNotificationGroup(TITLE)
            .createNotification(TITLE, message, NotificationType.WARNING).notify(project)
    }

    // Only the background process-start hook enters this lock. The manager
    // can retire a descriptor before the corresponding OS process terminates.
    @Synchronized
    fun launch(directory: Path, start: () -> BaseProcessHandler<*>): BaseProcessHandler<*> {
        if (child?.waitFor(5, TimeUnit.SECONDS) == false) {
            val message = "Previous rattle-tools process is still running. Check it before restarting."
            warn(message)
            throw ExecutionException(message)
        }
        val handler = start()
        child = handler.process
        root = directory
        revision.incrementAndGet()
        lastWarning.set(null)
        return handler
    }

    override fun dispose() {
        root = null
        revision.incrementAndGet()
    }
}

internal class PairDescriptor(project: Project, private val root: VirtualFile) :
    LspClientDescriptor(project, TITLE, root) {

    private val directory = Path.of(root.path)
    private val reports = Reports<Document>()
    @Volatile private var selection: PairSettings.Selection? = null
    @Volatile private var accepted = false

    private fun member(file: VirtualFile): Member? {
        if (!file.isValid || !file.isInLocalFileSystem || file.isDirectory) return null
        return Member.at(directory, Path.of(file.path))
    }

    override fun isSupportedFile(file: VirtualFile): Boolean = when (member(file)) {
        Member.CALLER -> file.fileType === RattleFileType
        Member.PROVIDER -> file.fileType === AnttFileType
        null -> false
    }

    override fun getLanguageId(file: VirtualFile): String {
        val member = member(file) ?: return super.getLanguageId(file)
        // IDEA 261's native adapter asks for the language ID in the write
        // action that builds didOpen, before a response can reach us.
        if (selection != null && !project.isDisposed && ApplicationManager.getApplication().isWriteAccessAllowed) {
            FileDocumentManager.getInstance().getCachedDocument(file)?.let {
                reports.opening(member, it, project.session().revisionFor(member))
            }
        }
        return member.language
    }

    fun closing(member: Member) = reports.closing(member)

    override fun startServerProcess(): BaseProcessHandler<*> =
        project.session().launch(directory) {
            selection = settings().selection
            super.startServerProcess()
        }

    override fun createCommandLine(): GeneralCommandLine {
        val chosen = selection ?: settings().selection
        val trusted = ApplicationManager.getApplication().runReadAction(Computable {
            !project.isDisposed && project.pairRoot() == root && Path.of(root.path) == directory &&
                TrustedProjects.isProjectTrusted(project)
        })
        val command = serverCommand(directory, chosen.path, trusted)
        if (command == null || chosen !== settings().selection || project.isDisposed) {
            if (!project.isDisposed) project.session().warn(SETUP)
            throw ExecutionException(SETUP)
        }
        return GeneralCommandLine(command).withWorkingDirectory(directory)
    }

    private fun client(): LspClient? {
        if (project.isDisposed || selection !== settings().selection || !project.session().runningAt(directory)) return null
        return LspClientManager.getInstance(project).getClients(PairProvider::class.java)
            .firstOrNull { it.descriptor === this && it.state == LspServerState.Running }
    }

    override val lspServerListener = object : LspServerListener {
        override fun serverInitialized(params: InitializeResult) {
            if (client() == null) return
            accepted = compatible(params)
            if (!accepted) {
                // Initialization still holds the connector lock. Stop asynchronously.
                ApplicationManager.getApplication().invokeLater {
                    if (client() == null) return@invokeLater
                    project.session().warn("Expected rattle-tools 0.1.0 with full sync, UTF-16, definition " +
                        "and dot completion. $SETUP")
                    LspClientManager.getInstance(project).stopClients(PairProvider::class.java)
                }
            }
        }

        override fun serverStopped(shutdownNormally: Boolean) { accepted = false }
    }

    private fun buffer(client: LspClient, file: Member): Buffer<Document>? {
        val virtual = root.findFileByRelativePath(file.relative) ?: return null
        val files = FileDocumentManager.getInstance()
        val document = files.getCachedDocument(virtual) ?: return null
        if (!files.isDocumentUnsaved(document) && !FileEditorManager.getInstance(project).isFileOpen(virtual)) return null
        return Buffer(document, client.getDocumentVersion(document))
    }

    override fun createLsp4jClient(handler: LspServerNotificationsHandler): Lsp4jClient =
        Lsp4jClient(object : LspServerNotificationsHandler by handler {
            override fun publishDiagnostics(params: PublishDiagnosticsParams) {
                if (!accepted) return
                val active = client() ?: return
                val file = Member.fromUri(directory, params.uri) ?: return
                if (reports.accept(file, params.version, buffer(active, Member.CALLER), buffer(active, Member.PROVIDER))) {
                    handler.publishDiagnostics(params)
                }
            }
        })

    private fun ready() = accepted && client()?.let {
        reports.ready(buffer(it, Member.CALLER), buffer(it, Member.PROVIDER))
    } == true

    override val lspCustomization = object : LspCustomization() {
        private val navigation = LspGoToDefinitionSupport()

        override val goToDefinitionCustomizer: LspGoToDefinitionCustomizer
            get() = if (ready()) navigation else LspGoToDefinitionDisabled

        override val completionCustomizer = GuardedCompletion()
    }

    // The host passes the same parameters to both hooks. A single "last
    // request" slot would attach old replies to a newer invocation.
    private inner class Request(
        private val revision: Long,
        private val caller: Buffer<Document>,
        private val provider: Buffer<Document>?
    ) {
        fun current(): Boolean {
            if (!accepted) return false
            val active = client() ?: return false
            if (revision != project.session().revision.get()) return false
            if (!caller.matches(buffer(active, Member.CALLER))) return false
            val now = buffer(active, Member.PROVIDER)
            return (provider?.matches(now) ?: (now == null)) && reports.ready(caller, now)
        }
    }

    private inner class GuardedCompletion : LspCompletionSupport() {
        private val requests = Collections.synchronizedMap(WeakHashMap<CompletionParameters, Request>())

        override fun shouldRunCodeCompletion(parameters: CompletionParameters): Boolean {
            if (!accepted) return false
            val active = client() ?: return false
            val revision = project.session().revision.get()
            val caller = buffer(active, Member.CALLER) ?: return false
            val provider = buffer(active, Member.PROVIDER)
            // IDEA suppresses word completion as soon as we accept the request.
            if (!reports.canComplete(parameters.editor.document, caller, provider)) return false
            requests[parameters] = Request(revision, caller, provider)
            return true
        }

        override fun createLookupElement(parameters: CompletionParameters, item: CompletionItem): LookupElement? {
            val request = requests[parameters] ?: return null
            if (!request.current()) return null
            val element = super.createLookupElement(parameters, item) ?: return null
            return object : LookupElementDecorator<LookupElement>(element) {
                override fun isValid() = super.isValid() && request.current()
                override fun getAutoCompletionPolicy() = AutoCompletionPolicy.NEVER_AUTOCOMPLETE
            }
        }
    }
}
