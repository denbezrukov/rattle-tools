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
        val root = folder.newFolder("pair").toPath()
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

    @Test fun refuseProjectExecutablesAndAliases() {
        val root = folder.newFolder("pair").toPath()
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
        fun push(file: Member, version: Int?) = gate.accept(file, version, caller, provider)
        assertFalse(gate.ready(provider))
        assertFalse(push(Member.CALLER, 5))
        assertFalse(push(Member.PROVIDER, 6))
        assertFalse(push(Member.CALLER, 5))
        assertTrue(push(Member.PROVIDER, 7))
        assertTrue(push(Member.CALLER, 5))
        assertTrue(gate.ready(provider))
        assertFalse(push(Member.CALLER, 5)) // cannot reuse the previous batch
        assertTrue(push(Member.PROVIDER, 7))
        assertFalse(push(Member.CALLER, 4))
        assertFalse(push(Member.CALLER, null))
        assertFalse(gate.ready(Buffer(provider.document, 8)))
        assertFalse(gate.ready(Buffer(Any(), 7)))
        assertFalse(Reports<Any>().ready(provider))
    }

    @Test fun callerOnlyAndCloseUseDisk() {
        val gate = Reports<Any>()
        val caller = Buffer(Any(), 1)
        val provider = Buffer(Any(), 2)
        assertTrue(gate.ready(null))
        assertTrue(gate.accept(Member.CALLER, 1, caller, null))
        assertTrue(gate.accept(Member.PROVIDER, 2, caller, provider))
        assertTrue(gate.accept(Member.PROVIDER, null, caller, null))
        assertFalse(gate.ready(provider))
        assertTrue(gate.accept(Member.CALLER, 1, caller, null))
        assertTrue(gate.accept(Member.CALLER, null, null, null))
    }

    @Test fun delayedBatchCannotOutliveDiscard() {
        val caller = Buffer(Any(), 5)
        val provider = Buffer(Any(), 7)
        for (closedBeforeReport in listOf(false, true)) {
            val gate = Reports<Any>()
            assertTrue(gate.accept(Member.PROVIDER, 6, caller, Buffer(provider.document, 6)))
            assertTrue(gate.accept(Member.CALLER, 5, caller, Buffer(provider.document, 6)))
            val current = if (closedBeforeReport) null else provider
            assertEquals(!closedBeforeReport, gate.accept(Member.PROVIDER, 7, caller, current))
            assertFalse(gate.ready(null))
            assertFalse(gate.accept(Member.CALLER, 5, caller, null))
            assertTrue(gate.accept(Member.PROVIDER, null, caller, null))
            assertTrue(gate.ready(null))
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
            assertTrue(gate.accept(Member.PROVIDER, 0, caller, provider))
            assertTrue(gate.accept(Member.CALLER, 0, caller, provider))
            val nextCaller = if (role == Member.CALLER) Buffer(Any(), 0) else caller
            val nextProvider = if (role == Member.PROVIDER) Buffer(Any(), 0) else provider
            fun report(file: Member) = gate.accept(file, 0, nextCaller, nextProvider)

            // An update for the first open arrives while the IDE already
            // holds a different document with the same version.
            assertEquals(role != Member.PROVIDER, report(Member.PROVIDER))
            assertFalse(report(Member.CALLER))
            assertEquals(role != Member.PROVIDER, gate.ready(nextProvider))
            assertFalse(gate.accept(role, null, nextCaller, nextProvider))
            assertTrue(report(Member.PROVIDER))
            assertTrue(report(Member.CALLER))
            assertTrue(gate.ready(nextProvider))
        }
    }
}
