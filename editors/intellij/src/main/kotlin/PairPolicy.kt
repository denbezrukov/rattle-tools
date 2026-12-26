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

// The IDE setting is the only source of a command. Require a private, installed
// executable even when the project and the configured directory have aliases.
internal fun serverCommand(root: Path, setting: String, trusted: Boolean): List<String>? {
    if (!trusted || !root.isAbsolute || setting.any { it.isISOControl() }) return null
    return try {
        val file = Path.of(setting)
        if (!file.isAbsolute || file != file.normalize() || file.startsWith(root)) return null
        if (!Files.isDirectory(root, NOFOLLOW_LINKS) || !Files.isRegularFile(file, NOFOLLOW_LINKS)) return null
        val binary = file.toRealPath()
        val project = root.toRealPath()
        if (binary.startsWith(project) || !Files.isExecutable(binary)) return null
        if (generateSequence(file.parent) { it.parent }.any { Files.isSameFile(it, project) }) return null
        if (Files.getAttribute(binary, "unix:nlink", NOFOLLOW_LINKS) != 1) return null
        listOf(binary.toString(), "lsp", "--pair")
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
    // A replacement Document can start at exactly the old version. Associate
    // each stream with one Document until the server confirms didClose.
    private class Stream<D : Any> {
        var open = false
            private set
        private var document: D? = null

        fun accept(version: Int?, current: Buffer<D>?): Boolean {
            if (version == null) {
                open = false
                document = null
                return current == null
            }
            if (!open) {
                open = true
                document = current?.document
            }
            return current != null && document === current.document && version == current.version
        }
    }

    private val callers = Stream<D>()
    private val providers = Stream<D>()
    private var acknowledged: Buffer<D>? = null
    private var preceding: Buffer<D>? = null

    @Synchronized
    fun ready(provider: Buffer<D>?) = if (provider == null) !providers.open else provider.matches(acknowledged)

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
        return if (provider == null) !providers.open else provider.matches(previous)
    }
}
