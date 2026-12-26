package io.github.denbezrukov.rattle

import com.intellij.lang.Language
import com.intellij.lexer.LexerBase
import com.intellij.openapi.editor.DefaultLanguageHighlighterColors as Colors
import com.intellij.openapi.editor.colors.TextAttributesKey
import com.intellij.openapi.fileTypes.LanguageFileType
import com.intellij.openapi.fileTypes.SyntaxHighlighter
import com.intellij.openapi.fileTypes.SyntaxHighlighterFactory
import com.intellij.openapi.project.Project
import com.intellij.openapi.vfs.VirtualFile
import com.intellij.psi.TokenType
import com.intellij.psi.tree.IElementType
import javax.swing.Icon

private object Rattle : Language("Rattle")
private object Antt : Language("AnTT")

object RattleFileType : LanguageFileType(Rattle) {
    override fun getName() = "Rattle"
    override fun getDescription() = "Rattle source"
    override fun getDefaultExtension() = "rt"
    override fun getIcon(): Icon? = null
}

object AnttFileType : LanguageFileType(Antt) {
    override fun getName() = "AnTT"
    override fun getDescription() = "AnTT source"
    override fun getDefaultExtension() = "antt"
    override fun getIcon(): Icon? = null
}

class RattleHighlighterFactory : SyntaxHighlighterFactory() {
    override fun getSyntaxHighlighter(project: Project?, virtualFile: VirtualFile?): SyntaxHighlighter = Highlight(false)
}

class AnttHighlighterFactory : SyntaxHighlighterFactory() {
    override fun getSyntaxHighlighter(project: Project?, virtualFile: VirtualFile?): SyntaxHighlighter = Highlight(true)
}

private val rattleWords = setOf(
    "as", "async", "await", "break", "const", "continue", "else", "enum", "extern", "false",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while",
    "ensures", "ghost", "panics_only_if", "proof", "requires", "spec", "total_if"
)
private val anttWords = setOf(
    "abbrev", "as", "axiom", "coe", "com", "data", "deriving", "do", "elim", "fcoe", "from",
    "hcom", "in", "infix", "infixl", "infixr", "instance", "let", "mod", "module", "mutual",
    "open", "package", "pattern", "pub", "record", "ruleset", "tcoe", "Type", "unfold",
    "unfoldable", "unfolding", "use", "where", "λ"
)

private val plain = IElementType("text", Language.ANY)
private val line = IElementType("line comment", Language.ANY)
private val block = IElementType("block comment", Language.ANY)
private val keyword = IElementType("keyword", Language.ANY)
private val literal = IElementType("literal", Language.ANY)
private val number = IElementType("number", Language.ANY)

private class Highlight(private val antt: Boolean) : SyntaxHighlighter {
    override fun getHighlightingLexer() = ColorLexer(antt)

    override fun getTokenHighlights(tokenType: IElementType): Array<TextAttributesKey> = when (tokenType) {
        line -> arrayOf(Colors.LINE_COMMENT)
        block -> arrayOf(Colors.BLOCK_COMMENT)
        keyword -> arrayOf(Colors.KEYWORD)
        literal -> arrayOf(Colors.STRING)
        number -> arrayOf(Colors.NUMBER)
        else -> TextAttributesKey.EMPTY_ARRAY
    }
}

// One token per string or nested comment. Every token boundary can restart
// with state zero. Contracts and names are interpreted by the server.
private class ColorLexer(private val antt: Boolean) : LexerBase() {
    private val words = if (antt) anttWords else rattleWords
    private val open = if (antt) "{-" else "/*"
    private val close = if (antt) "-}" else "*/"
    private var text: CharSequence = ""
    private var limit = 0
    private var start = 0
    private var end = 0
    private var kind: IElementType? = null

    override fun start(buffer: CharSequence, startOffset: Int, endOffset: Int, initialState: Int) {
        text = buffer
        limit = endOffset
        end = startOffset
        advance()
    }

    override fun getBufferSequence() = text
    override fun getBufferEnd() = limit
    override fun getState() = 0
    override fun getTokenType() = kind
    override fun getTokenStart() = start
    override fun getTokenEnd() = end

    override fun advance() {
        start = end
        kind = if (end < limit) next() else null
    }

    private fun take(s: String): Boolean {
        if (s.length > limit - end || !text.regionMatches(end, s, 0, s.length)) return false
        end += s.length
        return true
    }

    private fun next(): IElementType {
        if (take(if (antt) "--" else "//")) {
            while (end < limit && text[end] !in "\r\n") end++
            return line
        }
        if (take(open)) {
            var depth = 1
            while (end < limit && depth > 0) {
                when {
                    take(open) -> depth++
                    take(close) -> depth--
                    else -> end++
                }
            }
            return block
        }
        if (!antt && (take("r") || take("br") || take("cr"))) {
            val first = end
            while (take("#")) Unit
            val hashes = end - first
            if (take("\"")) {
                val terminator = "\"" + "#".repeat(hashes)
                while (end < limit && !take(terminator)) end++
                return literal
            }
            end = start
            if (take("r#")) {
                while (end < limit && word(text[end])) end++
                return plain
            }
        }
        if (take("\"") || (!antt && (take("b\"") || take("c\"")))) {
            while (end < limit) {
                if (take("\"")) break
                if (take("\\") && end == limit) break
                if (antt && text[end] in "\r\n") break
                end++
            }
            return literal
        }
        if (antt && take("«")) {
            while (end < limit && text[end] !in "»\r\n") end++
            take("»")
            return plain
        }
        if (take("b'") || (!antt && take("'"))) {
            val afterQuote = end
            when {
                take("\\x") -> end = minOf(end + 2, limit)
                take("\\") -> if (end < limit) end++
                end < limit -> scalar()
            }
            if (take("'")) return literal
            end = afterQuote
            while (end < limit && word(text[end])) end++
            return plain
        }
        if (text[end].isWhitespace()) {
            while (end < limit && text[end].isWhitespace()) end++
            return TokenType.WHITE_SPACE
        }
        if (word(text[end])) {
            while (end < limit && word(text[end])) end++
            if (text[start].isDigit()) return number
            if (end - start <= 16 && text.subSequence(start, end).toString() in words) return keyword
        } else {
            scalar()
        }
        return plain
    }

    private fun word(c: Char) = if (antt) !c.isWhitespace() && c !in "\"(),.;@{}«»⦃⦄" else c.isLetterOrDigit() || c == '_'

    private fun scalar() {
        if (text[end++].isHighSurrogate() && end < limit && text[end].isLowSurrogate()) end++
    }
}
