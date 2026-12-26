package io.github.denbezrukov.rattle

import com.intellij.openapi.fileTypes.SyntaxHighlighterFactory
import com.intellij.openapi.vfs.VirtualFile
import com.intellij.platform.lsp.api.LspIntegrationProvider
import com.intellij.testFramework.builders.EmptyModuleFixtureBuilder
import com.intellij.testFramework.fixtures.CodeInsightFixtureTestCase

// The heavy JUnit 3 fixture gives the project a local content root.
class PairServerTest : CodeInsightFixtureTestCase<EmptyModuleFixtureBuilder<*>>() {
    private fun add(path: String, text: String = ""): VirtualFile =
        myFixture.addFileToProject(path, text).virtualFile

    @JvmName("testSameDescriptorForBothFiles")
    fun sameDescriptorForBothFiles() {
        val caller = add("src/lib.rt", "pub fn main() {}")
        val provider = add("specs/Lib.antt", "abbrev pub larger : ℕ")
        val root = requireNotNull(caller.parent.parent)
        assertTrue(root.isInLocalFileSystem)
        assertEquals(root, provider.parent.parent)
        assertSame(RattleFileType, caller.fileType)
        assertSame(AnttFileType, provider.fileType)
        assertEquals(1, LspIntegrationProvider.EP_NAME.extensionList.filterIsInstance<PairProvider>().size)

        val descriptor = PairDescriptor(project, root)
        assertSame(project, descriptor.project)
        assertEquals(root, descriptor.roots.single())
        for (file in listOf(caller, provider, caller)) {
            assertTrue(descriptor.isSupportedFile(file))
        }
        assertEquals("rattle", descriptor.getLanguageId(caller))
        assertEquals("antt", descriptor.getLanguageId(provider))
        assertFalse(descriptor.isSupportedFile(add("other/src/lib.rt")))
        assertFalse(descriptor.isSupportedFile(add("specs/Lib.core.antt")))

        for (file in listOf(caller, provider)) {
            val highlighter = requireNotNull(SyntaxHighlighterFactory.getSyntaxHighlighter(file.fileType, project, file))
            val lexer = highlighter.highlightingLexer
            lexer.start("pub fn")
            assertTrue(highlighter.getTokenHighlights(requireNotNull(lexer.tokenType)).isNotEmpty())
        }
    }

    @JvmName("testRustFileUnaffected")
    fun rustFileUnaffected() {
        val rust = add("src/lib.rs", "fn main() {}")
        assertNotSame(RattleFileType, rust.fileType)
        assertNotSame(AnttFileType, rust.fileType)
        assertFalse(PairDescriptor(project, rust.parent.parent).isSupportedFile(rust))
    }
}
