package io.github.denbezrukov.rattle

import org.eclipse.lsp4j.CompletionOptions
import org.eclipse.lsp4j.DefinitionOptions
import org.eclipse.lsp4j.InitializeResult
import org.eclipse.lsp4j.ServerCapabilities
import org.eclipse.lsp4j.ServerInfo
import org.eclipse.lsp4j.TextDocumentSyncKind
import org.eclipse.lsp4j.TextDocumentSyncOptions
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.nio.file.Files
import java.nio.file.Path

class PairPolicyTest {
    @get:Rule val folder = TemporaryFolder()

    @Test fun exactPairPaths() {
        val root = folder.newFolder("two words").toPath()
        assertEquals(Member.CALLER, Member.at(root, root.resolve("src/lib.rt")))
        assertEquals(Member.PROVIDER, Member.at(root, root.resolve("specs/Lib.antt")))
        for (path in listOf(
            "src/lib.rs", "src/lib.rt.bak", "src/Lib.rt", "specs/lib.antt",
            "specs/Lib.core.antt", "other/src/lib.rt", "src/../src/lib.rt", "../src/lib.rt"
        )) {
            assertNull(path, Member.at(root, root.resolve(path)))
        }
    }

    private fun executable(path: Path): Path {
        Files.createFile(path)
        assertTrue(path.toFile().setExecutable(true, true))
        return path
    }

    @Test fun trustedLiteralCommandOnly() {
        val root = folder.newFolder("pair").toPath().toRealPath()
        val file = executable(root.resolveSibling("pair-tools ; echo ignored"))
        assertEquals(
            listOf(file.toRealPath().toString(), "lsp", "--pair"),
            serverCommand(root, file.toString(), true)
        )
        assertNull(serverCommand(root, file.toString(), false))
        for (bad in listOf("", "rattle-tools", "./tool", "bad\u0000path", file.toString() + " --arg",
            root.toString(), root.resolveSibling("absent").toString(), folder.newFile("no-exec").path)) {
            assertNull(bad, serverCommand(root, bad, true))
        }
    }

    @Test fun onlyAcceptPathsThatSurviveIdeaCommandPreparation() {
        val root = folder.newFolder("pair").toPath().toRealPath()
        val normal = executable(root.resolveSibling("private tool"))
        val spaced = executable(root.resolveSibling("private tool "))
        val withSlash = executable(Files.createDirectory(root.resolveSibling("tools")).resolve("server"))
        val withBackslash = executable(root.resolveSibling("tools\\server"))
        val indirect = executable(Files.createDirectory(root.resolveSibling("my\\tools")).resolve("server"))
        val alias = Files.createSymbolicLink(root.resolveSibling("alias"), indirect.parent)

        for (file in listOf(normal, withSlash)) {
            assertEquals(file.toRealPath().toString(), serverCommand(root, file.toString(), true)?.first())
        }
        assertNull(serverCommand(root, "$normal/", true))
        for (file in listOf(spaced, withBackslash, alias.resolve("server"))) {
            assertNull(file.toString(), serverCommand(root, file.toString(), true))
        }
    }

    @Test fun refuseProjectExecutablesAndAliases() {
        val root = folder.newFolder("pair").toPath().toRealPath()
        val inside = executable(root.resolve("tool"))
        val outside = executable(root.resolveSibling("tool"))
        val inward = Files.createSymbolicLink(root.resolveSibling("inward"), inside)
        val outward = Files.createSymbolicLink(root.resolve("outward"), outside)
        val hardLink = Files.createLink(root.resolveSibling("duplicate"), inside)
        val alias = Files.createSymbolicLink(root.resolveSibling("alias"), root)
        for (file in listOf(inside, inward, outward, hardLink, alias.resolve("tool"),
            root.resolve("../tool"), root.resolveSibling("alias/outward"))) {
            assertNull(file.toString(), serverCommand(root, file.toString(), true))
        }
        assertNull(serverCommand(alias, outside.toString(), true))
    }

    @Test fun requireDirectInstallationDirectories() {
        val root = folder.newFolder("pair").toPath().toRealPath()
        val tools = Files.createDirectory(root.resolveSibling("trusted tools"))
        val binary = executable(tools.resolve("server"))
        val output = Files.createDirectory(root.resolve("output"))
        val pointer = Files.createSymbolicLink(output.resolve("bin"), tools)
        val alias = Files.createSymbolicLink(root.resolveSibling("alias"), output)
        val indirect = Files.createSymbolicLink(root.resolveSibling("current"), pointer)

        assertEquals(binary.toString(), serverCommand(root, binary.toString(), true)?.first())
        for (dir in listOf(alias.resolve("bin"), indirect)) {
            val file = dir.resolve("server")
            assertEquals(binary, file.toRealPath())
            assertNull(file.toString(), serverCommand(root, file.toString(), true))
        }
    }

    private fun handshake() = InitializeResult(ServerCapabilities().apply {
        positionEncoding = "utf-16"
        setTextDocumentSync(TextDocumentSyncKind.Full)
        setDefinitionProvider(true)
        completionProvider = CompletionOptions().apply { triggerCharacters = listOf(".") }
    }, ServerInfo("rattle-tools", "0.1.0"))

    @Test fun bothFormsOfFullSync() {
        val result = handshake()
        assertTrue(compatible(result))
        result.capabilities.apply {
            positionEncoding = null
            setDefinitionProvider(DefinitionOptions())
            setTextDocumentSync(TextDocumentSyncOptions().apply {
                openClose = true
                change = TextDocumentSyncKind.Full
            })
        }
        assertTrue(compatible(result))
    }

    @Test fun rejectPartialOrWrongServer() {
        fun rejected(change: ServerCapabilities.() -> Unit) =
            assertFalse(compatible(handshake().also { it.capabilities.change() }))
        rejected { completionProvider = null }
        rejected { completionProvider.triggerCharacters = listOf(":") }
        rejected { positionEncoding = "utf-8" }
        rejected { setDefinitionProvider(false) }
        rejected { setTextDocumentSync(TextDocumentSyncKind.Incremental) }
        rejected { setTextDocumentSync(TextDocumentSyncOptions().apply { change = TextDocumentSyncKind.Full }) }
        assertFalse(compatible(handshake().apply { serverInfo = null }))
        assertFalse(compatible(handshake().apply { serverInfo.name = "other" }))
        assertFalse(compatible(handshake().apply { serverInfo.version = "0.0.1" }))
    }

    @Test fun requireCurrentProviderBeforeCallerReport() {
        val gate = Reports<Any>()
        val caller = Buffer(Any(), 5)
        val provider = Buffer(Any(), 7)
        gate.opening(Member.CALLER, caller.document, 0)
        gate.opening(Member.PROVIDER, provider.document, 0)
        fun push(file: Member, version: Int?) = gate.accept(file, version, caller, provider)
        assertFalse(gate.ready(caller, provider))
        assertFalse(push(Member.CALLER, 5))
        assertFalse(push(Member.PROVIDER, 6))
        assertFalse(push(Member.CALLER, 5))
        assertTrue(push(Member.PROVIDER, 7))
        assertTrue(push(Member.CALLER, 5))
        assertTrue(gate.ready(caller, provider))
        assertFalse(push(Member.CALLER, 5)) // cannot reuse the previous batch
        assertTrue(push(Member.PROVIDER, 7))
        assertFalse(push(Member.CALLER, 4))
        assertFalse(push(Member.CALLER, null))
        assertFalse(gate.ready(caller, Buffer(provider.document, 8)))
        assertFalse(gate.ready(caller, Buffer(Any(), 7)))
        assertFalse(Reports<Any>().ready(caller, provider))
    }

    @Test fun callerOnlyAndCloseUseDisk() {
        val gate = Reports<Any>()
        val caller = Buffer(Any(), 1)
        val provider = Buffer(Any(), 2)
        gate.opening(Member.CALLER, caller.document, 0)
        assertTrue(gate.ready(caller, null))
        assertTrue(gate.accept(Member.CALLER, 1, caller, null))
        gate.opening(Member.PROVIDER, provider.document, 0)
        assertTrue(gate.accept(Member.PROVIDER, 2, caller, provider))
        assertTrue(gate.accept(Member.PROVIDER, null, caller, null))
        assertFalse(gate.ready(caller, provider))
        assertTrue(gate.accept(Member.CALLER, 1, caller, null))
        assertTrue(gate.accept(Member.CALLER, null, null, null))
    }

    @Test fun onlyTheLiveCallerCanRequestCompletion() {
        data class Page(val text: String)
        val gate = Reports<Page>()
        val caller = Buffer(Page("specs."), 1)
        val provider = Buffer(Page("abbrev pub larger"), 1)
        val copy = Buffer(caller.document.copy(), 1)

        gate.opening(Member.CALLER, caller.document, 0)
        assertTrue(gate.canComplete(caller.document, caller, null))
        assertFalse(gate.canComplete(copy.document, caller, null))

        gate.opening(Member.PROVIDER, provider.document, 0)
        assertFalse(gate.canComplete(caller.document, caller, provider))
        assertTrue(gate.accept(Member.PROVIDER, 1, caller, provider))
        assertTrue(gate.canComplete(caller.document, caller, provider))
        assertFalse(gate.canComplete(provider.document, caller, provider))
        assertFalse(gate.canComplete(copy.document, caller, provider))
        assertFalse(gate.canComplete(caller.document, caller, Buffer(provider.document, 2)))

        // Reopening the same text and version must not revive the old editor.
        gate.closing(Member.CALLER)
        gate.opening(Member.CALLER, copy.document, 1)
        assertFalse(gate.canComplete(copy.document, copy, provider))
        assertFalse(gate.accept(Member.CALLER, null, copy, provider))
        assertTrue(gate.canComplete(copy.document, copy, provider))
        assertFalse(gate.canComplete(caller.document, copy, provider))
    }

    @Test fun delayedBatchCannotOutliveDiscard() {
        val caller = Buffer(Any(), 5)
        val provider = Buffer(Any(), 7)
        for (closedBeforeReport in listOf(false, true)) {
            val gate = Reports<Any>()
            gate.opening(Member.CALLER, caller.document, 0)
            gate.opening(Member.PROVIDER, provider.document, 0)
            assertTrue(gate.accept(Member.PROVIDER, 6, caller, Buffer(provider.document, 6)))
            assertTrue(gate.accept(Member.CALLER, 5, caller, Buffer(provider.document, 6)))
            val current = if (closedBeforeReport) null else provider
            assertEquals(!closedBeforeReport, gate.accept(Member.PROVIDER, 7, caller, current))
            assertFalse(gate.ready(caller, null))
            assertFalse(gate.accept(Member.CALLER, 5, caller, null))
            assertTrue(gate.accept(Member.PROVIDER, null, caller, null))
            assertTrue(gate.ready(caller, null))
            assertTrue(gate.accept(Member.CALLER, 5, caller, null))
        }
    }

    @Test fun closeUriStillMatchesAfterRemoval() {
        val root = folder.newFolder("two words λ").toPath()
        val path = root.resolve(Member.PROVIDER.relative)
        val uri = path.toUri().toASCIIString()
        assertFalse(Files.exists(path))
        assertEquals(Member.PROVIDER, Member.fromUri(root, uri))
        for (invalid in listOf(
            "$uri/", "$uri?q", "$uri#tag", uri.replace("file:///", "file://elsewhere/"),
            uri.replace("specs/", "specs%2F"), uri.replace("Lib.", "lib."), "untitled:Lib.antt", "%"
        )) {
            assertNull(invalid, Member.fromUri(root, invalid))
        }
    }

    @Test fun versionReuseRequiresThePreviousClose() {
        for (role in Member.entries) {
            val caller = Buffer(Any(), 0)
            val provider = Buffer(Any(), 0)
            val gate = Reports<Any>()
            gate.opening(Member.CALLER, caller.document, 0)
            gate.opening(Member.PROVIDER, provider.document, 0)
            assertTrue(gate.accept(Member.PROVIDER, 0, caller, provider))
            assertTrue(gate.accept(Member.CALLER, 0, caller, provider))
            val nextCaller = if (role == Member.CALLER) Buffer(Any(), 0) else caller
            val nextProvider = if (role == Member.PROVIDER) Buffer(Any(), 0) else provider
            fun report(file: Member) = gate.accept(file, 0, nextCaller, nextProvider)

            // An update for the first open arrives while the IDE already
            // holds a different document with the same version.
            assertEquals(role != Member.PROVIDER, report(Member.PROVIDER))
            assertFalse(report(Member.CALLER))
            assertFalse(gate.ready(nextCaller, nextProvider))
            assertFalse(gate.accept(role, null, nextCaller, nextProvider))
            gate.opening(role, if (role == Member.CALLER) nextCaller.document else nextProvider.document, 0)
            assertTrue(report(Member.PROVIDER))
            assertTrue(report(Member.CALLER))
            assertTrue(gate.ready(nextCaller, nextProvider))
        }
    }

    @Test fun delayedFirstReportCannotIdentifyAnOpen() {
        for (role in Member.entries) for (sameDocument in listOf(false, true)) {
            val caller = Buffer(Any(), 1)
            val provider = Buffer(Any(), 1)
            val gate = Reports<Any>()
            gate.opening(Member.CALLER, caller.document, 0)
            gate.opening(Member.PROVIDER, provider.document, 0)
            gate.closing(role)
            val next = if (sameDocument) {
                if (role == Member.CALLER) caller else provider
            } else Buffer(Any(), 1)
            val c = if (role == Member.CALLER) next else caller
            val p = if (role == Member.PROVIDER) next else provider
            gate.opening(role, next.document, 0)
            assertFalse(gate.ready(c, p))
            assertEquals(role != Member.PROVIDER, gate.accept(Member.PROVIDER, 1, c, p))
            assertFalse(gate.accept(Member.CALLER, 1, c, p))
            assertFalse(gate.accept(role, null, c, p))
            assertTrue(gate.accept(Member.PROVIDER, 1, c, p))
            assertTrue(gate.accept(Member.CALLER, 1, c, p))
            assertTrue(gate.ready(c, p))
        }
    }

    @Test fun waitForEachPreviousClose() {
        val gate = Reports<Any>()
        val caller = Buffer(Any(), 4)
        val provider = Buffer(Any(), 1)
        gate.opening(Member.CALLER, caller.document, 0)
        repeat(100) {
            gate.opening(Member.PROVIDER, provider.document, 0)
            gate.opening(Member.PROVIDER, provider.document, 0)
            gate.closing(Member.PROVIDER)
            gate.closing(Member.PROVIDER)
        }
        gate.opening(Member.PROVIDER, provider.document, 0)
        repeat(100) {
            assertFalse(gate.accept(Member.PROVIDER, 1, caller, provider))
            assertFalse(gate.accept(Member.CALLER, 4, caller, provider))
            assertFalse(gate.accept(Member.PROVIDER, null, caller, provider))
        }
        assertTrue(gate.accept(Member.PROVIDER, 1, caller, provider))
        assertTrue(gate.accept(Member.CALLER, 4, caller, provider))
        assertTrue(gate.ready(caller, provider))
    }

    @Test fun hiddenDropThenReopenOfTheSameDocument() {
        // A tab can reopen the same version. A background edit can also
        // open a new version while the tab stays closed.
        for (nextVersion in listOf(1, 2)) {
            val gate = Reports<Any>()
            val caller = Buffer(Any(), 4)
            val provider = Buffer(Any(), 1)
            gate.opening(Member.CALLER, caller.document, 0)
            gate.opening(Member.PROVIDER, provider.document, 0)
            assertTrue(gate.accept(Member.PROVIDER, 1, caller, provider))
            assertTrue(gate.accept(Member.CALLER, 4, caller, provider))
            assertTrue(gate.ready(caller, provider))

            // No second tab-close event when the hidden buffer is dropped.
            val next = Buffer(provider.document, nextVersion)
            gate.opening(Member.PROVIDER, next.document, 1)
            gate.opening(Member.PROVIDER, next.document, 1)
            assertFalse(gate.ready(caller, next))
            assertFalse(gate.accept(Member.PROVIDER, null, caller, next))
            assertFalse(gate.accept(Member.CALLER, 4, caller, next))
            assertTrue(gate.accept(Member.PROVIDER, nextVersion, caller, next))
            assertTrue(gate.accept(Member.CALLER, 4, caller, next))
            assertTrue(gate.ready(caller, next))
        }
    }
}
