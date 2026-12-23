//! Structural pass for Rattle. Signatures decide when to read embedded
//! tokens. A separate body check can walk the same file-relative leaves.

use crate::regions::{Introducer, expects_type};
use crate::{
    Diagnostic, DiagnosticCause as Cause, Language, Limits, Region, RegionKind, Span, Token,
    TokenCursor, TokenKind,
};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemKind {
    Function,
    Struct,
    Enum,
    Trait,
    Impl,
    Module,
    Ghost,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub keyword: Span,
    /// An incomplete header cannot establish trustworthy clause ownership.
    pub damaged: bool,
    /// For an impl, the implemented type's name or the impl keyword if unnamed.
    pub name: Span,
    /// Braced source including both braces. Absent for declarations without a body.
    pub body: Option<Span>,
}

/// An immutable source and its flat syntax records. Offsets never cross revisions.
#[derive(Debug)]
pub struct RattleFile<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    items: Vec<Item>,
    regions: Vec<Region>,
    opaque: Vec<Range<usize>>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> RattleFile<'a> {
    pub fn text(&self) -> &'a str {
        self.text
    }
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }
    /// Token ranges of macro groups whose contents are outside structural checks.
    pub fn macro_groups(&self) -> &[Range<usize>] {
        &self.opaque
    }
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
}

/// Frame declarations, bodies and embedded AnTT without macro expansion or type checking.
pub fn parse_rattle(text: &str, limits: Limits) -> RattleFile<'_> {
    let file = RattleFile {
        text,
        tokens: Vec::new(),
        items: Vec::new(),
        regions: Vec::new(),
        opaque: Vec::new(),
        diagnostics: Vec::new(),
    };
    Parser {
        cursor: TokenCursor::new(text, limits),
        file,
        blocks: Vec::new(),
        conditions: Vec::new(),
        levels: Vec::new(),
        header: Vec::new(),
        angle_depth: 0,
        generic_close: None,
        cast_end: None,
        result_paths: Vec::new(),
        local: None,
        type_groups: Vec::new(),
        damaged_header: false,
        declaration_kind: None,
        uncertain: false,
        pending: None,
        location: Location::default(),
        limits,
        cast_angles: CastAngles::default(),
    }
    .run()
}

// Advance once per token, including trivia. Recounting each line prefix
// from scratch would make a line full of small regions quadratic.
#[derive(Default)]
struct Location {
    line_start: u32,
    column: u32,
}

impl Location {
    fn advance(&mut self, text: &str, token: Token) {
        let s = token.spelling(text);
        if let Some(i) = s.rfind(['\r', '\n']) {
            let suffix = &s[i + 1..];
            self.line_start = token.span.end() - suffix.len() as u32;
            self.column = suffix.chars().count() as u32;
        } else {
            self.column += s.chars().count() as u32;
        }
    }
}

// A block-like statement can end without a semicolon. Its closing brace
// then allows a new closure or qualified path. A block used as an operand
// (e.g. let n = { x } < y) instead leaves the same punctuation infix.
#[derive(Clone, Copy, PartialEq)]
enum Statement {
    Start,
    BlockLike,
    Pattern,
    Guard,
    Path,
    Expression,
}

// Conditions can contain block operands and other conditions. Only
// the body of a match switches to pattern syntax at each arm.
struct Condition {
    depth: usize,
    structs: bool,
    is_match: bool,
}

struct LevelBound {
    depth: usize,
    structs: bool,
    declaration: Declaration,
    item: usize,
}

struct Block {
    statement: Statement,
    arms: bool,
    open: Span,
    item: Option<usize>,
    /// Nearest enclosing function, including through anonymous blocks.
    function: Option<Span>,
    region_start: usize,
    /// Only the outermost skipped body needs an independent host scan.
    check_body: bool,
    host_depth: usize,
    // A binding pattern or a const argument can contain macros. Walk the
    // block and return to the surrounding type or binding at its close.
    resume: Option<TypeContext>,
}

#[derive(Clone, Copy, PartialEq)]
enum Declaration {
    Function,
    Container(Span),
    ClosureParameters,
    AfterParameters,
    InlineContract,
}

#[derive(Clone, Copy, PartialEq)]
enum Local {
    Binding,
    Alias,
    Type,
    Cast { depth: usize, bounds: bool },
}

// Each path inside a bound list can take its own macro suffix. For instance,
// F(A) -> dyn Fn(B) -> G(C) -> dyn T !(x) + 'a !(y) closes G and then F.
struct ResultPath {
    angles: usize,
    // Several trait results may share one path with one possible macro suffix.
    lists: usize,
}

// Entering an expression (e.g. an array length) can reset the header.
// Restore the surrounding closure or local type at its matching delimiter.
struct TypeContext {
    local: Option<Local>,
    angles: usize,
    result_paths: Vec<ResultPath>,
    declaration: Option<Declaration>,
}

// An operator can end a cast before an apparent closing angle.
// '&', '*', '+' and '-' depend on the preceding type or bound.
fn ends_cast(word: &str) -> bool {
    matches!(word, "||" | "/" | "%" | "=>" | "." | "|" | "^" | "..")
        || (word.ends_with('=') && !matches!(word, "=" | ">=" | ">>="))
}

// A plain '<' after a cast can also begin the right operand of a
// comparison. Only commit to a type argument list if it closes at the
// same delimiter depth. Remember nested pairs so even casts inside
// other casts never scan the same suffix repeatedly.
#[derive(Default)]
struct CastAngles {
    through: u32,
    pairs: Vec<(u32, bool)>,
}

impl CastAngles {
    fn closes(&mut self, text: &str, start: u32, limits: Limits) -> bool {
        if start >= self.through {
            self.scan(text, start, limits);
        }
        while self.pairs.pop_if(|(at, _)| *at < start).is_some() {}
        self.pairs.last() == Some(&(start, true))
    }

    fn scan(&mut self, text: &str, start: u32, limits: Limits) {
        #[derive(Clone, Copy)]
        struct Open {
            depth: usize,
            pair: usize,
            bounds: bool,
        }

        let rest = &text[start as usize..];
        let mut cursor = TokenCursor::new(rest, limits);
        let mut pending = Vec::new();
        let mut operand = false;
        let mut borrow = false;
        self.pairs.clear();
        loop {
            let outer = cursor.depth();
            let Some(t) = cursor.next_token(Language::Rattle) else {
                break;
            };
            if matches!(t.kind, TokenKind::Eof | TokenKind::Unscanned) {
                break;
            }
            self.through = start + t.span.end();
            if t.is_trivia() {
                continue;
            }
            let depth = cursor.depth();
            let word = t.spelling(rest);
            let change = angle_change(word);
            if change > 0 {
                let open = Open {
                    depth,
                    pair: self.pairs.len(),
                    bounds: false,
                };
                self.pairs.push((start + t.span.start(), false));
                pending.extend(std::iter::repeat_n(open, change as usize));
            } else if change < 0 {
                let mut last = None;
                for _ in change..0 {
                    if let Some(open) = pending.pop_if(|p| p.depth == depth) {
                        // M<<T as Tr>::Item> closes the qualifier separately.
                        // A single >> opposite << is a shift expression.
                        self.pairs[open.pair].1 = last != Some(open.pair)
                            && pending.last().is_none_or(|p| p.pair != open.pair);
                        last = Some(open.pair);
                    }
                }
                // During recovery, keep a nested type such as F<T> + Copy
                // inside the surrounding macro path even with a missing dyn.
                if let Some(parent) = pending.last_mut().filter(|p| p.depth == depth) {
                    parent.bounds = true;
                }
            } else if matches!(word, ")" | "]" | "}") {
                if outer == 0 {
                    break;
                }
                while pending.pop_if(|p| p.depth > depth).is_some() {}
            } else if let Some(open) = pending.last_mut().filter(|p| p.depth == depth) {
                if word == ";"
                    || ends_cast(word)
                    || (operand && matches!(word, "&&" | "&" | "*"))
                    || (word == "+" && !open.bounds)
                {
                    while pending.pop_if(|p| p.depth == depth).is_some() {}
                } else if word == "," {
                    open.bounds = false;
                } else if matches!(word, "impl" | "dyn" | ":") {
                    open.bounds = true;
                }
            }
            if pending.is_empty() {
                break;
            }
            operand = (t.is_name() && !matches!(word, "as" | "mut" | "const"))
                || (t.kind == TokenKind::Lifetime && !borrow)
                || matches!(word, ")" | "]" | "}" | ">" | ">>");
            borrow = matches!(word, "&" | "&&");
        }
        self.pairs.reverse();
    }
}

struct TypeGroup {
    depth: usize,
    resume: TypeContext,
}

struct Parser<'a> {
    cursor: TokenCursor<'a>,
    file: RattleFile<'a>,
    blocks: Vec<Block>,
    conditions: Vec<Condition>,
    levels: Vec<LevelBound>,
    // Significant tokens of the current header, with bracketed groups elided.
    header: Vec<Token>,
    angle_depth: usize,
    // Distinguish the end of type arguments from a comparison or shift.
    generic_close: Option<Span>,
    // A never type or trailing bound separator can end a cast.
    cast_end: Option<Span>,
    result_paths: Vec<ResultPath>,
    local: Option<Local>,
    type_groups: Vec<TypeGroup>,
    damaged_header: bool,
    declaration_kind: Option<Declaration>,
    // If host framing disagrees there is no trustworthy restart offset.
    uncertain: bool,
    // A signature remains pending across any number of clauses.
    pending: Option<usize>,
    location: Location,
    limits: Limits,
    cast_angles: CastAngles,
}

impl<'a> Parser<'a> {
    fn next(&mut self, language: Language) -> Option<Token> {
        let token = self.cursor.next_token(language)?;
        self.location.advance(self.file.text, token);
        self.file.tokens.push(token);
        Some(token)
    }

    fn run(mut self) -> RattleFile<'a> {
        let text = self.file.text;
        while let Some(t) = self.next(Language::Rattle) {
            if t.is_trivia() {
                continue;
            }
            match t.kind {
                TokenKind::Eof => break,
                TokenKind::Unscanned => {
                    self.next(Language::Rattle);
                    break;
                }
                _ => {}
            }
            let word = t.spelling(text);
            if self.ends_level(t, word) {
                self.finish_level();
            }
            self.recover_header(t);
            match word {
                "{" | "[" | "(" if self.is_macro() => {
                    let start = self.file.tokens.len() - 1;
                    let end = self.group(t);
                    self.file.opaque.push(start..self.file.tokens.len());
                    self.result_paths
                        .pop_if(|path| path.angles == self.angle_depth);
                    if self.declaration_kind.is_some()
                        || self.angle_depth != 0
                        || self.local.is_some()
                    {
                        // A macro type is part of the current signature or argument list.
                        self.header.extend(end);
                    } else {
                        self.reset_header();
                    }
                }
                "(" | "["
                    if self.in_item_signature()
                        || self
                            .header
                            .last()
                            .is_some_and(|prev| prev.spelling(text) == "#") =>
                {
                    self.header.push(t);
                    if let Some(end) = self.group(t) {
                        self.header.push(end);
                    }
                }
                "{" if self.in_item_signature() && self.in_type_argument() => {
                    self.group(t);
                }
                "{" if self.declaration_kind == Some(Declaration::ClosureParameters)
                    || self.in_type_argument() =>
                {
                    // A record pattern or const argument, not a clause or body.
                    let resume = self.take_type_context();
                    self.block(t, Some(resume));
                }
                "{" => self.open(t),
                "}" => self.close(t),
                "(" | "[" if self.enter_type_group() => self.header.push(t),
                ")" | "]" if self.leave_type_group() => self.header.push(t),
                ")" | "]" if self.in_signature() => {
                    self.damaged_header = true;
                    self.file
                        .diagnostics
                        .push(Cause::UnbalancedGroup.at(t.span));
                }
                ";" if self
                    .type_groups
                    .last()
                    .is_some_and(|g| g.depth == self.cursor.depth()) =>
                {
                    // The length is an expression in its own right.
                    self.reset_header();
                }
                ";" => {
                    self.declaration();
                    self.reset_header();
                    self.pending = None;
                }
                "," if self
                    .pending
                    .is_some_and(|id| self.file.items[id].kind == ItemKind::Ghost) =>
                {
                    self.pending = None;
                    self.reset_header();
                }
                spelling => {
                    self.track_type(t, spelling);
                    self.header.push(t)
                }
            }
            self.track_statement(t);
        }
        if !self.levels.is_empty() {
            self.finish_level();
        }
        let refused = self
            .cursor
            .diagnostics()
            .iter()
            .any(|d| d.code == "resource.limit");
        if let Some(block) = self.blocks.first() {
            if !refused {
                self.file
                    .diagnostics
                    .push(Cause::UnclosedBrace.at(block.open));
            }
            // Even after a resource refusal the unclosed body has not
            // passed its independent host check.
            self.damage_since(block.region_start);
        } else if !refused
            && self.file.diagnostics.is_empty()
            && self.cursor.diagnostics().is_empty()
        {
            self.declaration();
            self.missing_body();
        }
        self.file
            .diagnostics
            .extend_from_slice(self.cursor.diagnostics());
        self.file
    }

    // Consume balanced arguments, attributes or opaque macro payloads once.
    // The cursor applies the same token and nesting budget throughout.
    fn group(&mut self, open: Token) -> Option<Token> {
        let parent_depth = self.cursor.depth() - 1;
        let mut depth = 1usize;
        while let Some(t) = self.next(Language::Rattle) {
            if t.kind == TokenKind::Eof {
                self.file
                    .diagnostics
                    .push(Cause::UnbalancedGroup.at(open.span));
                return None;
            }
            match t.spelling(self.file.text) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        if !self.cursor.finish_group(parent_depth) {
                            self.damaged_header = true;
                            self.file
                                .diagnostics
                                .push(Cause::UnbalancedGroup.at(open.span));
                        }
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn function(&self) -> Option<Span> {
        // An expression in a level predicate belongs to the suspended
        // declaration. A block within it inherits that owner on entry.
        if let Some(level) = self.levels.last()
            && self
                .blocks
                .last()
                .is_none_or(|b| b.host_depth < level.depth)
        {
            return Some(self.file.items[level.item].name);
        }
        self.blocks.last().and_then(|b| b.function)
    }

    // A result type can start with one or more borrows or pointers.
    fn follows_arrow(text: &str, before: &[Token]) -> bool {
        let mut tokens = before.iter().rev().peekable();
        while let Some(t) = tokens.next() {
            if t.kind == TokenKind::Lifetime {
                continue;
            }
            match t.spelling(text) {
                "&" | "&&" | "*" => {}
                "mut" | "const" => {
                    tokens.next_if(|prev| prev.spelling(text) == "pin");
                }
                word => return word == "->",
            }
        }
        false
    }

    fn after(&self, token: Token) -> impl Iterator<Item = (TokenKind, &'a str)> {
        let rest = &self.file.text[token.span.end() as usize..];
        let mut probe = TokenCursor::new(rest, self.remaining());
        std::iter::from_fn(move || probe.next_token(Language::Rattle))
            .filter(|t| !t.is_trivia())
            .map(move |t| (t.kind, t.spelling(rest)))
    }

    // A standalone dyn or impl cast may continue after '+'. A trait
    // path has no macro suffix, but its arguments and results can.
    fn next_bound(&self, plus: Token) -> bool {
        let mut tokens = self.after(plus).peekable();
        tokens.next_if(|(_, word)| *word == "(");
        match tokens.next() {
            Some((TokenKind::Lifetime, _) | (_, "?" | "::")) => true,
            Some((TokenKind::Word | TokenKind::EscapedName, _)) => {
                !matches!(tokens.next(), Some((_, "!")))
            }
            _ => false,
        }
    }

    fn remaining(&self) -> Limits {
        Limits {
            max_tokens: self.limits.max_tokens - self.file.tokens.len(),
            max_nesting: self.limits.max_nesting - self.cursor.depth(),
        }
    }

    // A type path can end in inputs with or without level arguments,
    // or in the result of that segment, e.g. F(T) -> [U; 2].
    fn ends_path(&self, before: &[Token], last: Token) -> bool {
        if self.generic_close == Some(last.span) {
            return true;
        }
        if !self.in_type_path() {
            return false;
        }
        let text = self.file.text;
        if last.kind == TokenKind::Lifetime {
            // A lifetime bound can end the result. A borrow before the
            // never type and a break label both need their following bang.
            return self.in_result_bounds()
                && before
                    .last()
                    .is_some_and(|t| matches!(t.spelling(text), "+" | "dyn" | "impl"));
        }
        match last.spelling(text) {
            ")" | "]" | "}" => true,
            // A bound list permits a trailing plus.
            "+" | "dyn" | "impl" => self.in_result_bounds(),
            // In F(T) -> &! !{...} the first bang is the never type.
            "!" => Self::follows_arrow(text, before),
            _ => false,
        }
    }

    fn is_macro(&self) -> bool {
        let text = self.file.text;
        match self.header.as_slice() {
            [before @ .., close, bang]
                if bang.spelling(text) == "!" && self.ends_path(before, *close) =>
            {
                true
            }
            [before @ .., name, bang] if bang.spelling(text) == "!" && name.is_name() => {
                let qualified = before
                    .last()
                    .is_some_and(|p| matches!(p.spelling(text), "::" | "."));
                qualified
                    || match name.spelling(text) {
                        // A type named prove is a macro. An array length
                        // or const expression has its own expression context.
                        "prove" => self.in_type_path() || self.in_pattern(),
                        // A bang can also be negation or the never type,
                        // including after a borrow, pointer or impl's 'for'.
                        "return" | "break" | "if" | "while" | "match" | "yield" | "in" | "else"
                        | "for" | "mut" | "const" | "as" | "impl" => false,
                        _ => true,
                    }
            }
            [.., rules, bang, _] => {
                rules.spelling(text) == "macro_rules" && bang.spelling(text) == "!"
            }
            _ => false,
        }
    }

    fn in_pattern(&self) -> bool {
        // A constant argument or an array length in a pattern starts
        // a new expression, in which prove! again introduces a proof.
        self.local == Some(Local::Binding)
            || self.declaration_kind == Some(Declaration::ClosureParameters)
            || self.blocks.last().is_some_and(|b| {
                b.statement == Statement::Pattern
                    && self
                        .type_groups
                        .last()
                        .is_none_or(|g| g.depth <= b.host_depth)
            })
    }

    fn track_statement(&mut self, token: Token) {
        use Statement::*;
        let depth = self.cursor.depth();
        let text = self.file.text;
        let word = token.spelling(text);
        // Discard pending bodies at the boundary of a damaged expression.
        while self
            .conditions
            .pop_if(|c| c.depth > depth || (c.depth == depth && word == ";"))
            .is_some()
        {}
        let Some(block) = self.blocks.last() else {
            return;
        };
        // Nested arguments and array lengths need their own operators.
        if depth != block.host_depth + 1 || token.span == block.open {
            return;
        }
        let next = match (block.statement, word) {
            (Pattern, "if") if block.arms => Guard,
            (Pattern | Guard, "=>") if block.arms => Start,
            (Pattern | Guard, _) => return,
            (_, ",") if block.arms && self.angle_depth == 0 && !self.in_signature() => Pattern,
            (_, ";") => Start,
            (Start, "#" | "[") => Start, // Attributes precede the statement.
            (BlockLike, "}") if self.conditions.last().is_some_and(|c| c.depth == depth) => {
                BlockLike
            }
            (Start | BlockLike, "}")
                if block.arms
                    && !matches!(
                        self.after(token).next(),
                        Some((_, "else" | "finally" | "." | "?"))
                    ) =>
            {
                Pattern
            }
            (Start | BlockLike, "}") => Start,
            (BlockLike, _) => BlockLike,
            (
                Start,
                "if" | "while" | "match" | "for" | "else" | "loop" | "unsafe" | "do" | "finally",
            ) => BlockLike,
            (Start, "const") if matches!(self.after(token).next(), Some((_, "{"))) => BlockLike,
            (Start, _) if token.kind == TokenKind::Lifetime => BlockLike,
            (Start, "return" | "break" | "yield" | "async" | "move" | "let") => Expression,
            // A plain path with a braced macro call also ends a statement.
            // Its braces were consumed together by group() or guest().
            (Start, "::") | (Path, "::" | "!") => Path,
            (Start, _) if token.is_name() => Path,
            (Path, _)
                if token.is_name()
                    && matches!(self.header.as_slice(), [.., colon, _] if colon.spelling(text) == "::") =>
            {
                Path
            }
            // A match arm needs a comma here. Without it this call can
            // still be the left operand in the arm expression.
            (Path, "{") if !block.arms => Start,
            _ => Expression,
        };
        self.blocks.last_mut().unwrap().statement = next;
    }

    fn previous_token(&self) -> Option<&Token> {
        self.file.tokens[..self.file.tokens.len() - 1]
            .iter()
            .rev()
            .find(|t| !t.is_trivia())
    }

    fn expects_operand(&self, previous: Option<&Token>) -> bool {
        let text = self.file.text;
        let prev = previous.map(|t| t.spelling(text));
        // A grouped attribute leaves just its brackets in the header.
        let hint = matches!(self.header.as_slice(), [.., pound, open, close]
            if pound.spelling(text) == "#" && open.spelling(text) == "[" && close.spelling(text) == "]");
        // A break label comes before the optional value expression.
        let labeled_break = matches!(self.header.as_slice(), [.., jump, label]
            if jump.spelling(text) == "break" && label.kind == TokenKind::Lifetime);
        hint || labeled_break
            || match prev {
                None => true,
                Some(
                    "move" | "return" | "async" | "break" | "in" | "mut" | "const" | "if" | "while"
                    | "match" | "yield",
                ) => true,
                Some("}") => self.blocks.last().is_some_and(|b| {
                    matches!(b.statement, Statement::Start | Statement::Pattern)
                        && self.cursor.depth() == b.host_depth + 1
                }),
                Some(")" | "]" | "?" | "." | "::") => false,
                Some(_) => previous.is_some_and(|t| {
                    t.kind == TokenKind::Punctuation
                        && self.generic_close != Some(t.span)
                        && self.cast_end != Some(t.span)
                }),
            }
    }

    // Rattle distinguishes a contextual clause from a value by its next
    // significant token. In particular, `for<'a>` is a binder and `spec &&`
    // can end a type. A following operator or clause cannot name this one.
    fn starts_clause(&self, token: Token) -> bool {
        let word = token.spelling(self.file.text);
        if matches!(word, "requires" | "ensures" | "ghost") {
            return true;
        }
        if !Introducer::starts_clause(word) {
            return false;
        }
        match self.after(token).next() {
            Some((kind, _)) if word == "for" => Self::quoted(kind),
            Some((_, "{")) => true,
            Some((kind, next)) => Self::label(kind, next),
            None => false,
        }
    }

    fn label(kind: TokenKind, word: &str) -> bool {
        matches!(kind, TokenKind::Word | TokenKind::EscapedName)
            && !matches!(
                word,
                "as" | "if" | "in" | "else" | "for" | "requires" | "ensures" | "ghost"
            )
    }

    fn quoted(kind: TokenKind) -> bool {
        matches!(
            kind,
            TokenKind::StringLiteral | TokenKind::Character | TokenKind::Byte
        )
    }

    // A bound list can be empty, and a final plus need not be followed
    // by another trait. In either case the next word can start a clause.
    fn optional_bound(word: &str) -> bool {
        matches!(word, "dyn" | "impl" | "+")
    }

    fn clause(&self) -> Option<Introducer> {
        let text = self.file.text;
        let mut header = self.header.as_slice();
        if let [.., keyword, name] = header
            && keyword.spelling(text) == "for"
            && Self::quoted(name.kind)
        {
            return Some(Introducer::new(
                RegionKind::For,
                keyword.span,
                Some(name.span),
                false,
            ));
        }
        // A typed closure and a resumed where list can both end in a
        // result type. Only the where list also has logic predicates.
        // In `logic spec spec {p}` the second spec introduces the clause.
        let predicates = self.declaration_kind == Some(Declaration::Function)
            && header
                .first()
                .is_some_and(|t| matches!(t.spelling(text), "," | "logic"));
        if predicates || self.declaration_kind == Some(Declaration::InlineContract) {
            let mut start = 0;
            for (i, t) in header.iter().enumerate() {
                if i < start {
                    continue;
                }
                let before = &header[start..i];
                let word = t.spelling(text);
                let bound = before.last().is_some_and(|p| {
                    let prev = p.spelling(text);
                    Self::optional_bound(prev) || (predicates && prev == ":")
                });
                if predicates
                    && word == "logic"
                    && (bound || !expects_type(text, before))
                    && header
                        .get(i + 1)
                        .is_some_and(|n| Self::label(n.kind, n.spelling(text)))
                {
                    start = i + 2;
                } else if bound && Introducer::starts_clause(word) {
                    start = i;
                }
            }
            header = &header[start..];
        }
        Introducer::clause(text, header)
    }

    // A closure without a result type or clauses can have any expression
    // as its body. Return to expression mode before consuming its first token.
    fn inline_header(&mut self, token: Token) -> bool {
        use Declaration::{AfterParameters, ClosureParameters, InlineContract};
        let text = self.file.text;
        let word = token.spelling(text);
        let previous = self.previous_token().copied();
        let prev = previous.map(|t| t.spelling(text));
        match self.declaration_kind {
            Some(ClosureParameters) => {
                if matches!(word, "if" | "=>" | ")" | "]") {
                    // A leading | can also start a pattern. A guard, arrow
                    // or enclosing group's end rules out a parameter list.
                    // An inner group's end restores the list separately.
                    self.declaration_kind = None;
                } else if word == "|" {
                    self.declaration_kind = Some(AfterParameters);
                }
                return true;
            }
            Some(AfterParameters) => {
                if word == "move" && prev == Some("async") {
                    return true;
                }
                if word == "->" || self.starts_clause(token) {
                    self.declaration_kind = Some(InlineContract);
                    return true;
                }
                self.declaration_kind = None;
            }
            Some(InlineContract) => return true,
            Some(_) => return false,
            None => {}
        }
        let operand = self.expects_operand(previous.as_ref());
        self.declaration_kind = match word {
            "async" => Some(AfterParameters),
            "||" if operand => Some(AfterParameters),
            "|" if operand => Some(ClosureParameters),
            _ => None,
        };
        self.declaration_kind.is_some()
    }

    // A named function is a declaration. A bare fn(...) can still be
    // part of the previous result type, including through unsafe/extern.
    fn recover_header(&mut self, t: Token) {
        let text = self.file.text;
        if self.function().is_some() && self.pending.is_none() && self.inline_header(t) {
            return;
        }
        if t.is_name()
            && self
                .header
                .last()
                .is_some_and(|prev| prev.spelling(text) == "fn")
        {
            if self.pending.is_some() || self.declaration_kind == Some(Declaration::Function) {
                let keyword = self.header.pop().unwrap();
                self.declaration();
                self.missing_body();
                self.header.push(keyword);
            }
            self.declaration_kind = Some(Declaration::Function);
            return;
        }
        let begins = match t.spelling(text) {
            "enum" | "struct" | "trait" | "mod" => true,
            // A type alias, local binding or generic argument can contain
            // an opaque type. Only an item prefix can introduce an impl.
            "impl" if self.angle_depth == 0 => {
                if self.pending.is_some() || self.declaration_kind == Some(Declaration::Function) {
                    // Recover a missing body, but keep a result or bound.
                    !expects_type(text, &self.header)
                } else {
                    // The closing brackets of an attribute or pub(restriction)
                    // can immediately precede the keyword.
                    self.header.last().is_none_or(|prev| {
                        matches!(
                            prev.spelling(text),
                            "pub" | "final" | "async" | "unsafe" | "]" | ")"
                        )
                    })
                }
            }
            _ => false,
        };
        if begins {
            if self.pending.is_some() || self.declaration_kind == Some(Declaration::Function) {
                self.declaration();
                self.missing_body();
            }
            self.declaration_kind = Some(Declaration::Container(t.span));
        }
    }

    fn reset_header(&mut self) {
        self.header.clear();
        self.angle_depth = 0;
        self.generic_close = None;
        self.cast_end = None;
        self.result_paths.clear();
        self.local = None;
        self.damaged_header = false;
        self.declaration_kind = None;
    }

    fn missing_body(&mut self) {
        if let Some(id) = self.pending.take() {
            self.file.items[id].damaged = true;
            self.file
                .diagnostics
                .push(Cause::ExpectedBody.at(self.file.items[id].name));
        }
        self.reset_header();
    }

    // A nested function has the same signature grammar as an outer one.
    // In particular, a semicolon in an array length is not an item terminator.
    fn in_signature(&self) -> bool {
        self.function().is_none() || self.declaration_kind.is_some()
    }

    // The body reader skips named item headers but visits closure types.
    // Walk the latter so every macro inside them gets an opaque token range.
    fn in_item_signature(&self) -> bool {
        self.function().is_none()
            || matches!(
                self.declaration_kind,
                Some(Declaration::Function | Declaration::Container(_))
            )
    }

    fn take_type_context(&mut self) -> TypeContext {
        TypeContext {
            local: self.local,
            angles: self.angle_depth,
            result_paths: std::mem::take(&mut self.result_paths),
            declaration: self.declaration_kind,
        }
    }

    fn restore_type(&mut self, context: TypeContext) {
        self.local = context.local;
        self.angle_depth = context.angles;
        self.result_paths = context.result_paths;
        self.declaration_kind = context.declaration;
    }

    fn enter_type_group(&mut self) -> bool {
        if self.declaration_kind.is_none()
            && self.angle_depth == 0
            && !matches!(self.local, Some(Local::Type | Local::Cast { .. }))
        {
            return false;
        }
        let resume = self.take_type_context();
        self.type_groups.push(TypeGroup {
            depth: self.cursor.depth(),
            resume,
        });
        self.declaration_kind = None;
        self.local = Some(Local::Type);
        self.angle_depth = 0;
        true
    }

    fn leave_type_group(&mut self) -> bool {
        let Some(group) = self
            .type_groups
            .pop_if(|g| g.depth == self.cursor.depth() + 1)
        else {
            return false;
        };
        self.restore_type(group.resume);
        true
    }

    fn in_type_path(&self) -> bool {
        self.in_signature()
            || self.angle_depth != 0
            || matches!(
                self.local,
                Some(Local::Alias | Local::Type | Local::Cast { .. })
            )
    }

    fn starts_type_arguments(&self) -> bool {
        // Value paths use ::<T>, but can start with a type qualifier
        // such as <M!(...) as Trait>::item. Infix < remains a comparison.
        let prev = self.previous_token();
        self.in_type_path()
            || prev
                .is_some_and(|t| matches!(t.spelling(self.file.text), "::" | "let" | "for" | "ref"))
            || self.expects_operand(prev)
    }

    fn in_result_bounds(&self) -> bool {
        self.result_paths
            .last()
            .is_some_and(|path| path.angles == self.angle_depth && path.lists != 0)
    }

    fn track_result_bounds(&mut self, token: Token, word: &str) {
        let angles = self.angle_depth;
        if word == "+" {
            // No bound was supplied after a previous plus, dyn or impl.
            // Close just that list before offering this plus to its parent.
            // At the root of a cast it is instead the addition operator.
            if self
                .header
                .last()
                .is_some_and(|t| Self::optional_bound(t.spelling(self.file.text)))
            {
                if let Some(path) = self
                    .result_paths
                    .last_mut()
                    .filter(|p| p.angles == angles && p.lists != 0)
                {
                    path.lists -= 1;
                } else if angles == 0 && matches!(self.local, Some(Local::Cast { .. })) {
                    self.local = None;
                }
            }
            // A new bound finishes any unconsumed result paths of the
            // previous bound, up to the nearest enclosing bound list.
            while self
                .result_paths
                .pop_if(|p| p.angles == angles && p.lists == 0)
                .is_some()
            {}
            return;
        }
        let bounds = matches!(word, "dyn" | "impl");
        let starts_path = match word {
            "<" | "<<" | "::" => true,
            "mut" | "const" | "fn" | "for" | "unsafe" | "extern" | "_" => false,
            _ => token.is_name(),
        };
        if !starts_path
            || !self.in_type_path()
            // Check the modifier before walking back to an arrow. Otherwise
            // each pin in a chain of references revisits every earlier one.
            || (word == "pin" && matches!(self.after(token).next(), Some((_, "mut" | "const"))))
            || !Self::follows_arrow(self.file.text, &self.header)
        {
            return;
        }
        if let Some(parent) = self.result_paths.last_mut().filter(|p| p.angles == angles) {
            // A trait path in a bound has no macro suffix of its own.
            // A dyn or impl result continues the current path, whereas
            // a named result type introduces a distinct path.
            if bounds {
                parent.lists += 1;
            } else {
                self.result_paths.push(ResultPath { angles, lists: 0 });
            }
        } else if bounds {
            self.result_paths.push(ResultPath { angles, lists: 1 });
        }
    }

    // Returns true for a comparison or shift that must not be reconsidered
    // as the start of a qualified type or generic argument list.
    fn track_cast(&mut self, token: Token, word: &str, start: usize, bounds: bool) -> bool {
        let depth = self.cursor.depth();
        let prev = self.header.last().map(|t| t.spelling(self.file.text));
        // A borrow lifetime introduces a type. A lifetime bound ends one.
        let borrow_lifetime = matches!(self.header.as_slice(), [.., borrow, lifetime]
            if lifetime.kind == TokenKind::Lifetime && matches!(borrow.spelling(self.file.text), "&" | "&&"));
        let binary = matches!(word, "&&" | "&" | "*")
            && !matches!(
                prev,
                Some(
                    "as" | "<"
                        | "<<"
                        | "("
                        | "["
                        | ","
                        | "&"
                        | "&&"
                        | "->"
                        | "="
                        | ":"
                        | "const"
                        | "mut"
                )
            )
            && !borrow_lifetime;
        // Negative constant arguments start with a separate minus.
        let negative = self.angle_depth != 0 && matches!(prev, Some("<" | ","));
        // A trait bound cannot start with a type qualifier. An angle after
        // dyn, impl or a trailing plus therefore starts an operator, even
        // if a shift or a later argument supplies a matching '>'.
        let complete = prev.is_some_and(Self::optional_bound)
            || matches!(prev, Some("!" | "_" | ")" | "]" | "}" | ">" | ">>"))
            || (!borrow_lifetime
                && self
                    .header
                    .last()
                    .is_some_and(|t| t.kind == TokenKind::Lifetime));
        let comparison = self.angle_depth == 0
            && matches!(word, "<" | "<<")
            && prev != Some("::")
            && (complete || {
                let mut limits = self.remaining();
                limits.max_tokens += 1; // Include the current angle token in the probe.
                !self
                    .cast_angles
                    .closes(self.file.text, token.span.start(), limits)
            });
        let trailing_plus = word == "+" && (bounds || self.in_result_bounds());
        if self.angle_depth == 0 && (word == "!" || trailing_plus) {
            self.cast_end = Some(token.span);
        }
        if depth < start
            || comparison
            || binary
            || (word == "-" && !negative)
            || (matches!(word, ">" | ">>") && self.angle_depth < word.len())
            || ends_cast(word)
            || (word == "+"
                && self.angle_depth == 0
                && self.result_paths.is_empty()
                && !(bounds && self.next_bound(token)))
            || (word == "," && depth == start && self.angle_depth == 0)
        {
            self.local = None;
            self.angle_depth = 0;
            self.result_paths.clear();
        } else if self.angle_depth == 0
            && self.result_paths.is_empty()
            && matches!(word, "dyn" | "impl")
        {
            self.local = Some(Local::Cast {
                depth: start,
                bounds: true,
            });
        }
        comparison
    }

    // A level predicate in a where list has a full expression on its right.
    // Suspend the named item while the ordinary expression reader handles
    // calls, patterns, closures, block operands and nested declarations.
    fn start_level(&mut self, word: &str) {
        let Some(declaration @ (Declaration::Function | Declaration::Container(_))) =
            self.declaration_kind
        else {
            return;
        };
        if word != ">="
            || self.angle_depth != 0
            || !matches!(self.header.as_slice(), [.., sep, name]
                if name.is_name() && matches!(sep.spelling(self.file.text), "where" | ","))
        {
            return;
        }
        self.declaration();
        if let Some(item) = self.pending.take() {
            self.levels.push(LevelBound {
                structs: false,
                depth: self.cursor.depth(),
                declaration,
                item,
            });
            self.reset_header();
        }
    }

    fn finish_level(&mut self) {
        let level = self.levels.pop().unwrap();
        self.reset_header();
        self.pending = Some(level.item);
        self.declaration_kind = Some(level.declaration);
    }

    // Conditions normally exclude record literals. A return value or an
    // explicit break value is an ordinary expression and enables them again.
    // Keep that choice across operators and blocks at the same depth only.
    fn jump_value(&mut self, token: Token, word: &str, depth: usize) {
        if word == "break" {
            let mut next = self.after(token).peekable();
            next.next_if(|(kind, _)| *kind == TokenKind::Lifetime);
            if matches!(next.next(), Some((_, "{"))) {
                return;
            }
        }
        if let Some(condition) = self.conditions.last_mut().filter(|c| c.depth == depth) {
            condition.structs = true;
        } else if let Some(level) = self.levels.last_mut().filter(|l| l.depth == depth) {
            level.structs = true;
        }
    }

    // The same brace decision applies to a level condition, a loop and a
    // match scrutinee. A range or break can omit its operand before a body.
    fn condition_operand(&self, structs: bool) -> bool {
        let Some(prev) = self.previous_token() else {
            return true;
        };
        let text = self.file.text;
        if matches!(self.header.as_slice(), [.., jump, label]
            if jump.spelling(text) == "break" && label.kind == TokenKind::Lifetime)
        {
            return structs;
        }
        match prev.spelling(text) {
            "break" | ".." | "..=" => return structs,
            "unsafe" | "loop" | "else" | "do" => return true,
            // A completed do block reset the header before this word.
            "finally" if self.header.len() == 1 => return true,
            "}" | "true" | "false" | "_" | "continue" | "await" => return false,
            _ => {}
        }
        if structs && !matches!(self.local, Some(Local::Cast { .. })) {
            if self.generic_close == Some(prev.span) {
                return true;
            }
            if prev.is_name()
                && !matches!(self.header.as_slice(),
                [.., dot, _] if dot.spelling(text) == ".")
            {
                return true;
            }
        }
        self.expects_operand(Some(prev))
    }

    fn ends_level(&self, token: Token, word: &str) -> bool {
        let Some(level) = self.levels.last() else {
            return false;
        };
        let depth = self.cursor.depth() - usize::from(word == "{");
        if depth < level.depth || (depth == level.depth && word == ";") {
            return true;
        }
        if depth != level.depth
            || self.angle_depth != 0
            || self.conditions.last().is_some_and(|c| c.depth == depth)
        {
            return false;
        }
        if self.declaration_kind.is_some() {
            return false;
        }
        if word == "," {
            return true;
        }
        if self.local == Some(Local::Binding) {
            return false;
        }
        if word == "{" {
            // A cast can end either in the never type or in a macro.
            return !self.is_macro() && !self.condition_operand(level.structs);
        }
        if word == "logic" {
            if !self
                .after(token)
                .next()
                .is_some_and(|(k, s)| Self::label(k, s))
            {
                return false;
            }
        } else if !self.starts_clause(token) {
            return false;
        }
        let prev = self.previous_token();
        let text = self.file.text;
        if matches!(self.local, Some(Local::Cast { .. }))
            && prev.is_some_and(|t| !Self::optional_bound(t.spelling(text)))
            && expects_type(text, &self.header)
        {
            return false;
        }
        match prev.map(|t| t.spelling(text)) {
            Some("}") => true,
            Some("." | "::" | "as") => false,
            _ => !self.expects_operand(prev),
        }
    }

    fn track_type(&mut self, token: Token, word: &str) {
        use Local::*;
        let depth = self.cursor.depth();
        self.start_level(word);
        self.track_result_bounds(token, word);
        if let Some(Cast {
            depth: start,
            bounds,
        }) = self.local
            && self.track_cast(token, word, start, bounds)
        {
            return;
        }
        let change = angle_change(word);
        if matches!(word, ">" | ">>") && self.angle_depth >= word.len() {
            self.generic_close = Some(token.span);
        }
        if change < 0 || (change > 0 && self.starts_type_arguments()) {
            self.angle_depth = self.angle_depth.saturating_add_signed(change);
        }
        let ends_list = matches!(word, "," | "=" | ">=" | ">>=" | "|" | "where" | "as");
        while self
            .result_paths
            .pop_if(|path| {
                path.angles > self.angle_depth || (ends_list && path.angles == self.angle_depth)
            })
            .is_some()
        {}
        if self.angle_depth == 0 && !self.in_signature() {
            let guard = word == "if"
                && self.blocks.last().is_some_and(|b| {
                    b.arms && b.statement == Statement::Pattern && depth == b.host_depth + 1
                });
            let condition =
                !guard && !self.in_type_path() && matches!(word, "if" | "match" | "while" | "for");
            if condition {
                self.conditions.push(Condition {
                    depth,
                    is_match: word == "match",
                    structs: false,
                });
            } else if matches!(word, "return" | "break") {
                self.jump_value(token, word, depth);
            }
            self.local = match (self.local, word) {
                (_, "let" | "static") => Some(Binding),
                (_, "for") if condition => Some(Binding),
                (Some(Binding), "in") => None,
                (_, "type") => Some(Alias),
                (Some(Binding), ":") | (Some(Alias), "=" | ">=" | ">>=") => Some(Type),
                (_, ":")
                    if self
                        .header
                        .first()
                        .is_some_and(|t| t.spelling(self.file.text) == "const") =>
                {
                    Some(Type)
                }
                (None | Some(Cast { .. }), "as") => Some(Cast {
                    depth,
                    bounds: false,
                }),
                (_, "=" | ">=" | ">>=") => None,
                (current, _) => current,
            };
        }
    }

    fn in_type_argument(&self) -> bool {
        self.angle_depth > 0
            && self.header.last().is_some_and(|t| {
                matches!(t.spelling(self.file.text), "<" | "," | "=" | ">=" | ">>=")
            })
    }

    fn declaration(&mut self) {
        if self.pending.is_some() || self.declaration_kind == Some(Declaration::InlineContract) {
            return;
        }
        let text = self.file.text;
        for (i, kw) in self.header.iter().enumerate() {
            let kind = match kw.spelling(text) {
                "fn" => ItemKind::Function,
                "trait" => ItemKind::Trait,
                "impl" if self.declaration_kind == Some(Declaration::Container(kw.span)) => {
                    ItemKind::Impl
                }
                "struct" => ItemKind::Struct,
                "enum" => ItemKind::Enum,
                "mod" => ItemKind::Module,
                "ghost" => ItemKind::Ghost,
                _ => continue,
            };
            let rest = &self.header[i + 1..];
            let name = if kind == ItemKind::Impl {
                impl_name(text, rest).unwrap_or(kw.span)
            } else if let Some(name) = rest.first().filter(|t| t.is_name()) {
                name.span
            } else if kind == ItemKind::Ghost {
                kw.span
            } else {
                continue;
            };
            let mut damaged = self.damaged_header || self.uncertain;
            if kind == ItemKind::Function && !has_parameters(text, &rest[1..]) {
                damaged = true;
                self.file
                    .diagnostics
                    .push(Cause::ExpectedParameters.at(name));
            }
            self.pending = Some(self.file.items.len());
            self.file.items.push(Item {
                kind,
                keyword: kw.span,
                damaged,
                name,
                body: None,
            });
            break;
        }
    }

    // A named struct or enum variant has a comma-separated field
    // list. A trait or impl instead requires a semicolon after a ghost item.
    fn in_named_fields(&self) -> bool {
        match self.blocks.as_slice() {
            [.., Block { item: Some(i), .. }] => self.file.items[*i].kind == ItemKind::Struct,
            [.., Block { item: Some(i), .. }, Block { item: None, .. }] => {
                self.file.items[*i].kind == ItemKind::Enum
            }
            _ => false,
        }
    }

    fn open(&mut self, open: Token) {
        let text = self.file.text;
        if self.declaration_kind == Some(Declaration::InlineContract)
            && let Some(owner) = self.function()
            && let Some(intro) = self.clause()
        {
            self.guest(open, owner, intro);
            self.reset_header();
            self.declaration_kind = Some(Declaration::InlineContract);
            return;
        }
        self.declaration();
        if let Some(id) = self.pending {
            let item = &self.file.items[id];
            let intro = match item.kind {
                ItemKind::Function => self.clause(),
                ItemKind::Ghost => Some(Introducer::new(
                    RegionKind::Ghost,
                    item.keyword,
                    (item.name != item.keyword).then_some(item.name),
                    false,
                )),
                _ => None,
            };
            if let Some(intro) = intro {
                let field = item.kind == ItemKind::Ghost && self.in_named_fields();
                self.guest(open, item.name, intro);
                if field {
                    // The last field may end at the closing brace, without a comma.
                    self.pending = None;
                }
                self.reset_header();
                return;
            }
        }
        if let (Some(owner), [.., name, bang]) = (self.function(), self.header.as_slice())
            && name.spelling(text) == "prove"
            && bang.spelling(text) == "!"
        {
            self.guest(
                open,
                owner,
                Introducer::new(RegionKind::Proof, name.span, None, false),
            );
            self.reset_header();
            return;
        }

        let resume = (self.local == Some(Local::Binding)).then(|| self.take_type_context());
        self.block(open, resume);
    }

    fn block(&mut self, open: Token, resume: Option<TypeContext>) {
        let item = self.pending.take();
        let function = item
            .map(|i| &self.file.items[i])
            .filter(|item| item.kind == ItemKind::Function)
            .map(|item| item.name);
        let parent = self.function();
        let check_body = parent.is_none() && function.is_some();
        let depth = self.cursor.depth() - 1;
        let pattern = !self.in_type_argument()
            && (self.in_pattern()
                || (self.local == Some(Local::Type) && !self.type_groups.is_empty()));
        // In if {x} < y { ... } the first block supplies an operand.
        // Leave the condition pending until the body actually begins.
        // A closure with a result or clauses has its own required block.
        // Its enclosing condition still needs a body after the closure.
        let arms = if !pattern
            && resume.is_none()
            && self.declaration_kind != Some(Declaration::InlineContract)
            && let Some(condition) = self.conditions.last().filter(|c| c.depth == depth)
        {
            let operand = self.condition_operand(condition.structs);
            !operand && self.conditions.pop().is_some_and(|c| c.is_match)
        } else {
            false
        };
        self.blocks.push(Block {
            statement: if pattern || arms {
                Statement::Pattern
            } else {
                Statement::Start
            },
            arms,
            open: open.span,
            item,
            function: function.or(parent),
            region_start: self.file.regions.len(),
            check_body,
            host_depth: self.cursor.depth() - 1,
            resume,
        });
        self.reset_header();
    }

    fn close(&mut self, t: Token) {
        if self.pending.is_some() || self.declaration_kind == Some(Declaration::Function) {
            self.declaration();
            self.missing_body();
        }
        self.reset_header();
        self.pending = None;
        let Some(block) = self.blocks.pop() else {
            self.file
                .diagnostics
                .push(Cause::UnexpectedBrace.at(t.span));
            return;
        };
        if let Some(context) = block.resume {
            self.restore_type(context);
        }
        if !self.cursor.finish_group(block.host_depth) {
            self.file
                .diagnostics
                .push(Cause::UnbalancedGroup.at(block.open));
        }
        // A missing group delimiter must not leak a type into a later block.
        while self
            .type_groups
            .pop_if(|a| a.depth > block.host_depth)
            .is_some()
        {}
        let body = &self.file.text[block.open.end() as usize..t.span.end() as usize];
        if block.check_body
            && let Err(cause) = check_host(body, self.limits.max_nesting - block.host_depth, false)
        {
            self.uncertain = true;
            if let Some(id) = block.item {
                self.file.items[id].damaged = true;
            }
            self.file.diagnostics.push(cause.at(block.open));
            self.damage_since(block.region_start);
            return;
        }
        if let Some(id) = block.item {
            if let Some(parent) = self.blocks.last_mut() {
                parent.statement = Statement::Start;
            }
            self.file.items[id].body = Some(
                Span::checked(
                    self.file.text,
                    block.open.start() as usize,
                    t.span.end() as usize,
                )
                .unwrap(),
            );
        }
    }

    fn damage_since(&mut self, start: usize) {
        for region in &mut self.file.regions[start..] {
            region.damaged = true;
        }
    }

    fn guest(&mut self, open: Token, owner: Span, intro: Introducer) {
        let text = self.file.text;
        let host_depth = self.cursor.depth() - 1;
        let start = open.span.end();
        let Location { line_start, column } = self.location;
        let first = self.file.tokens.len();
        let before = self.cursor.diagnostics().len();
        let mut depth = 1usize;
        let mut end = text.len() as u32;
        let mut closed = false;
        let mut stray = false;
        let mut previous_depth = self.cursor.depth();
        while let Some(token) = self.next(Language::EmbeddedAntt) {
            if token.kind == TokenKind::Eof {
                break;
            }
            if token.kind != TokenKind::Punctuation {
                continue;
            }
            let word = token.spelling(text);
            let remaining = self.cursor.depth();
            if matches!(word, ")" | "]" | "}" | "⦄") && remaining >= previous_depth {
                stray = true;
            }
            previous_depth = remaining;
            match word {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        end = token.span.start();
                        closed = true;
                        break;
                    }
                }
                _ => {}
            }
        }
        let balanced = self.cursor.finish_group(host_depth) && !stray;
        let interior = Span::checked(text, start as usize, end as usize).unwrap();
        let body = &text[start as usize..end as usize];
        let mut damaged = self.uncertain
            || before != self.cursor.diagnostics().len()
            || self.pending.is_some_and(|id| self.file.items[id].damaged);
        // When Rattle skips an item inside a body it counts all three
        // bracket families. A proof expression is only in the outer scan.
        let nested = self.function().is_some() && self.pending.is_some();
        let cause = if !closed && !damaged {
            Some(Cause::UnclosedBrace)
        } else if closed
            && nested
            && let Err(cause) = check_host(
                &text[start as usize..=end as usize],
                self.limits.max_nesting - host_depth,
                true,
            )
        {
            Some(cause)
        } else if closed && !balanced {
            Some(Cause::UnbalancedGuest)
        } else if body.contains(['\r', '\n']) && !body.starts_with(['\r', '\n']) {
            Some(Cause::ExpectedLineBreak)
        } else {
            None
        };
        if let Some(cause) = cause {
            damaged = true;
            self.file.diagnostics.push(cause.at(open.span));
        }
        self.file.regions.push(Region {
            kind: intro.kind,
            keyword: intro.keyword,
            owner,
            name: intro.name,
            starred: intro.starred,
            interior,
            line_start,
            column,
            damaged,
            tokens: first..self.file.tokens.len() - 1,
        });
    }
}

// Generic syntax can split a joint punctuation token, including a
// closing angle joined to the assignment of a default argument.
fn angle_change(word: &str) -> isize {
    match word {
        "<" => 1,
        "<<" => 2,
        ">" | ">=" => -1,
        ">>" | ">>=" => -2,
        _ => 0,
    }
}

// The header retains only the delimiters of parenthesized groups.
// A tuple result or Fn() bound cannot supply the function's parameters.
fn has_parameters(text: &str, after_name: &[Token]) -> bool {
    let mut words = after_name.iter().map(|t| t.spelling(text)).peekable();
    if words.next_if_eq(&"<").is_some() {
        let mut depth = 1usize;
        while depth > 0 {
            let Some(word) = words.next() else {
                return false;
            };
            let Some(next) = depth.checked_add_signed(angle_change(word)) else {
                return false;
            };
            if next == 0 && word.ends_with('=') {
                return false;
            }
            depth = next;
        }
    }
    words.next() == Some("(") && words.next() == Some(")")
}

// After 'for', a lifetime list introduces a binder. A type projection
// like '<T as Trait>::Item' starts with a type instead.
fn lifetime_list(text: &str, tokens: &[Token]) -> bool {
    let [open, first, ..] = tokens else {
        return false;
    };
    open.spelling(text) == "<" && (first.kind == TokenKind::Lifetime || first.spelling(text) == ">")
}

fn impl_name(text: &str, tokens: &[Token]) -> Option<Span> {
    let mut args = 0usize;
    let mut name = None;
    let mut anonymous = false;
    for (i, t) in tokens.iter().enumerate() {
        let word = t.spelling(text);
        args = args.saturating_add_signed(angle_change(word));
        if args != 0 {
            continue;
        }
        match word {
            // Neither the optional impl alias nor a bound names the target.
            "where" | "as" => break,
            "for" if lifetime_list(text, &tokens[i + 1..]) => {}
            "for" => {
                name = None;
                anonymous = false;
            }
            // A trait bound or a function's result cannot name the type.
            "fn" | "->" | "dyn" | "impl" => {
                name = None;
                anonymous = true;
            }
            "mut" | "const" | "_" | "!" => name = None,
            _ if !anonymous && t.is_name() => name = Some(t.span),
            _ => {}
        }
    }
    name
}

// The outer skip pass checks braces under Rattle rules, even across a
// prove! or nested clause. In this pass r#" can start inside a word.
// Restrict the scan to the proposed body so malformed text cannot force
// repeated searches over the remaining file.
fn check_host(mut tail: &str, limit: usize, all_brackets: bool) -> Result<(), Cause> {
    use crate::tokens::Scan;
    let mut depth = 1usize;
    while !tail.is_empty() {
        let n = match tail.as_bytes()[0] {
            b if b == b'{' || all_brackets && matches!(b, b'(' | b'[') => {
                if depth >= limit {
                    return Err(Cause::NestingLimit);
                }
                depth += 1;
                1
            }
            b if b == b'}' || all_brackets && matches!(b, b')' | b']') => {
                if depth == 1 {
                    return if tail.len() == 1 {
                        Ok(())
                    } else {
                        Err(Cause::BodyBoundary)
                    };
                }
                depth -= 1;
                1
            }
            b'/' | b'"' | b'\'' => match crate::rattle_lexer::scan(tail, limit - depth) {
                Scan::Leaf(_, n) => n,
                Scan::Damage(Cause::UnterminatedCharacter, _) => 1,
                Scan::TooDeep(_) => return Err(Cause::NestingLimit),
                _ => return Err(Cause::BodyBoundary),
            },
            b'r' if matches!(tail.as_bytes().get(1), Some(b'"' | b'#')) => {
                match crate::rattle_lexer::scan(tail, limit - depth) {
                    Scan::Leaf(TokenKind::StringLiteral, n) => n,
                    Scan::Damage(_, _) => return Err(Cause::BodyBoundary),
                    _ => 1,
                }
            }
            _ => tail.chars().next().unwrap().len_utf8(),
        };
        tail = &tail[n..];
    }
    Err(Cause::BodyBoundary)
}
