package io.github.denbezrukov.rattle

import org.eclipse.lsp4j.InitializeResult
import org.eclipse.lsp4j.TextDocumentSyncKind
import java.io.IOException
import java.net.URI
import java.net.URISyntaxException
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path

internal enum class Member(val relative: String, val language: String) {
    CALLER("src/lib.rt", "rattle"),
    PROVIDER("specs/Lib.antt", "antt");

    private val nameOnDisk = relative.substringAfterLast('/')

    companion object {
        fun candidate(name: String) = entries.any { it.nameOnDisk == name }

        fun at(root: Path, file: Path): Member? = match(root, file.toString())

        // An unversioned close can arrive after the file disappears from the VFS.
        fun fromUri(root: Path, text: String): Member? {
            val uri = try {
                URI(text)
            } catch (_: URISyntaxException) {
                return null
            }
            if (uri.scheme != "file" || uri.isOpaque || uri.authority != null ||
                uri.query != null || uri.fragment != null || uri.rawPath.contains("%2f", ignoreCase = true)) return null
            return match(root, uri.path)
        }

        private fun match(root: Path, path: String) =
            entries.firstOrNull { root.resolve(it.relative).toString() == path }
    }
}

// IDEA trims the executable and converts backslashes even on Unix. Check
// again after resolving directories so the host runs the file we checked.
private fun literalPath(value: String) =
    !value.endsWith(' ') && value.none { it == '\\' || it.isISOControl() }

// The IDE setting is the only source of a command. Require a private, installed
// executable even when the project and the configured directory have aliases.
internal fun serverCommand(root: Path, setting: String, trusted: Boolean): List<String>? {
    if (!trusted || !root.isAbsolute || setting.endsWith('/') || !literalPath(setting)) return null
    return try {
        val file = Path.of(setting)
        if (!file.isAbsolute || file != file.normalize() || file.startsWith(root)) return null
        if (!Files.isDirectory(root, NOFOLLOW_LINKS) || !Files.isRegularFile(file, NOFOLLOW_LINKS)) return null
        val binary = file.toRealPath()
        val path = binary.toString()
        if (!literalPath(path) || Path.of(path) != binary) return null
        val project = root.toRealPath()
        if (binary.startsWith(project) || !Files.isExecutable(binary)) return null
        // A linked directory can enter the project and lead back out.
        for (dir in generateSequence(file.parent) { it.parent }) {
            if (!Files.isDirectory(dir, NOFOLLOW_LINKS) || Files.isSameFile(dir, project)) return null
        }
        if (Files.getAttribute(binary, "unix:nlink", NOFOLLOW_LINKS) != 1) return null
        listOf(path, "lsp", "--pair")
    } catch (_: IOException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    } catch (_: UnsupportedOperationException) {
        null
    } catch (_: SecurityException) {
        null
    }
}

internal fun compatible(result: InitializeResult): Boolean {
    val server = result.serverInfo ?: return false
    if (server.name != "rattle-tools" || server.version != "0.1.0") return false
    val caps = result.capabilities ?: return false
    val sync = caps.textDocumentSync ?: return false
    val full = sync.left == TextDocumentSyncKind.Full ||
        (sync.right?.openClose == true && sync.right?.change == TextDocumentSyncKind.Full)
    val definition = caps.definitionProvider ?: return false
    return full && (caps.positionEncoding ?: "utf-16") == "utf-16" &&
        (definition.left == true || definition.right != null) &&
        caps.completionProvider?.triggerCharacters?.contains(".") == true
}

internal class Buffer<D : Any>(val document: D, val version: Int) {
    fun matches(other: Buffer<D>?) = document === other?.document && version == other.version
}

// One instance per connection. The server publishes the provider before the
// caller in each batch, even when both lists are empty. A caller-only report
// during restart must not clear errors while a dirty provider awaits replay.
internal class Reports<D : Any> {
    // An open may be replaced before even its first report. Only retain the
    // newest document. Each older open still owes one unversioned close.
    private class Stream<D : Any> {
        private var document: D? = null
        private var openRevision = 0L
        private var pendingCloses = 0L
        val open get() = document != null || pendingCloses != 0L

        fun opening(next: D, revision: Long) {
            if (document === next && openRevision == revision) return
            closing()
            document = next
            openRevision = revision
        }

        fun closing() {
            if (document != null) {
                pendingCloses++
                document = null
            }
        }

        fun current(buffer: Buffer<D>?) =
            pendingCloses == 0L && buffer != null && document === buffer.document

        fun accept(version: Int?, buffer: Buffer<D>?): Boolean {
            if (version != null) return current(buffer) && version == buffer?.version
            if (pendingCloses > 0) pendingCloses-- else document = null
            return !open && buffer == null
        }
    }

    private val callers = Stream<D>()
    private val providers = Stream<D>()
    private var acknowledged: Buffer<D>? = null
    private var preceding: Buffer<D>? = null

    @Synchronized
    fun opening(file: Member, document: D, revision: Long) {
        (if (file == Member.PROVIDER) providers else callers).opening(document, revision)
    }

    @Synchronized
    fun closing(file: Member) {
        if (file == Member.PROVIDER) {
            providers.closing()
            acknowledged = null
            preceding = null
        } else callers.closing()
    }

    fun canComplete(document: D, caller: Buffer<D>, provider: Buffer<D>?): Boolean =
        document === caller.document && ready(caller, provider)

    @Synchronized
    fun ready(caller: Buffer<D>?, provider: Buffer<D>?): Boolean {
        if (!callers.current(caller)) return false
        return if (provider == null) !providers.open else providers.current(provider) && provider.matches(acknowledged)
    }

    @Synchronized
    fun accept(file: Member, version: Int?, caller: Buffer<D>?, provider: Buffer<D>?): Boolean {
        val previous = preceding
        preceding = null
        if (file == Member.PROVIDER) {
            val current = providers.accept(version, provider)
            acknowledged = if (current && version != null) provider else null
            preceding = acknowledged
            return current
        }
        if (!callers.accept(version, caller)) return false
        if (version == null) return true
        return if (provider == null) !providers.open else providers.current(provider) && provider.matches(previous)
    }
}
