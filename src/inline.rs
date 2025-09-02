use crate::lexer::{Delimiter, Lexer, SequenceSymbol, SpecialSymbol, Token, TokenKind};

pub type RichText<'src> = Vec<Inline<'src>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentKind<'src> {
    AutoLink { is_email: bool },
    Code,
    Text,
    RawInline { format: &'src [u8] },
    Symbol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerKind {
    Delete,
    Empahsis,
    Insert,
    Mark,
    Strong,
    SubScript,
    SuperScript,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentContainerKind {
    InlineLink { is_email: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    LeftDoubleQuote,
    RightDoubleQuote,
    LeftSingleQuote,
    RightSingleQuote,
    Ellipsis,
    EmDash,
    EnDash,
    HardBreak,
    SoftBreak,
    NonBreakingSpace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineKind<'src> {
    Content {
        content: &'src [u8],
        kind: ContentKind<'src>,
    },
    Container {
        children: RichText<'src>,
        kind: ContainerKind,
    },
    ContentContainer {
        content: &'src [u8],
        children: RichText<'src>,
        kind: ContentContainerKind,
    },
    Symbol {
        kind: SymbolKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inline<'src> {
    pub meta: Option<crate::NodeId>,
    pub kind: InlineKind<'src>,
}

impl<'src> Inline<'src> {
    fn content_node(content: &'src [u8], kind: ContentKind<'src>) -> Self {
        Self {
            meta: None,
            kind: InlineKind::Content { content, kind },
        }
    }

    fn text<B: AsRef<[u8]> + ?Sized>(content: &'src B) -> Self {
        Inline::content_node(content.as_ref(), ContentKind::Text)
    }

    fn symbol<B: AsRef<[u8]> + ?Sized>(content: &'src B) -> Self {
        Inline::content_node(content.as_ref(), ContentKind::Symbol)
    }

    fn auto_link<B: AsRef<[u8]> + ?Sized>(content: &'src B, is_email: bool) -> Self {
        Inline::content_node(content.as_ref(), ContentKind::AutoLink { is_email })
    }
}

impl Inline<'static> {
    const fn symbol_node(kind: SymbolKind) -> Self {
        Self {
            meta: None,
            kind: InlineKind::Symbol { kind },
        }
    }

    const fn ellipsis() -> Self {
        Inline::symbol_node(SymbolKind::Ellipsis)
    }

    const fn em_dash() -> Self {
        Inline::symbol_node(SymbolKind::EmDash)
    }

    const fn en_dash() -> Self {
        Inline::symbol_node(SymbolKind::EnDash)
    }

    const fn non_breaking_space() -> Self {
        Inline::symbol_node(SymbolKind::NonBreakingSpace)
    }

    const fn hardbreak() -> Self {
        Inline::symbol_node(SymbolKind::HardBreak)
    }

    const fn softbreak() -> Self {
        Inline::symbol_node(SymbolKind::SoftBreak)
    }

    const fn left_double_quote() -> Self {
        Inline::symbol_node(SymbolKind::LeftDoubleQuote)
    }

    const fn right_double_quote() -> Self {
        Inline::symbol_node(SymbolKind::RightDoubleQuote)
    }

    const fn left_single_quote() -> Self {
        Inline::symbol_node(SymbolKind::LeftSingleQuote)
    }

    const fn right_single_quote() -> Self {
        Inline::symbol_node(SymbolKind::RightSingleQuote)
    }
}

enum ControlFlow {
    /// At least one node have been parsed, continue parsing the line.
    Continue,
    /// Parsing the line have been completed.
    Done,
    /// More lines are needed to emit an event. Unlike for the `Next` variant, the internal ahead
    /// buffer has already been examined, and more lines need to retrieved from the block parser.
    More,
    /// Next line is needed to determine the node.
    Next,
}

#[derive(Debug, Clone)]
pub struct Parser<'src> {
    lexer: Lexer<'src>,
}

impl<'src> Parser<'src> {
    pub fn new(source: &'src [u8]) -> Self {
        Self {
            lexer: Lexer::new(source),
        }
    }

    fn push_node(&self, node: Inline<'src>, nodes: &mut Vec<Inline<'src>>) -> Option<ControlFlow> {
        nodes.push(node);
        Some(ControlFlow::Continue)
    }

    fn try_autolink(&mut self, nodes: &mut Vec<Inline<'src>>) -> Option<ControlFlow> {
        let mut length = 0;
        let mut terminated = false;
        let mut is_email = false;
        let mut is_url = false;

        let remaining = self.lexer.remaining();
        for (j, byte) in remaining.iter().enumerate() {
            match byte {
                b'>' => {
                    length = j;
                    terminated = true;
                    break;
                }

                // TODO: we need a smarter url classifaciation (dare I say regex)
                b':' => is_url = true,
                b'@' => is_email = true,

                b'<' => return None,
                w if w.is_ascii_whitespace() => return None,
                _ => (),
            }
        }

        let valid_autolink = is_url || is_email;
        if !(terminated && valid_autolink) {
            return None;
        }
        self.lexer.skip_bytes(length + 1);

        let content = &remaining[..length];
        let node = Inline::auto_link(content, is_email);
        self.push_node(node, nodes)
    }

    fn try_symbol(&mut self, nodes: &mut Vec<Inline<'src>>) -> Option<ControlFlow> {
        let mut terminated = false;
        let mut length = 0;

        let remaining = self.lexer.remaining();
        for (j, &byte) in remaining.iter().enumerate() {
            if byte == b':' {
                length = j;
                terminated = true;
                break;
            }
            if !(byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'+' || byte == b'_') {
                return None;
            }
        }

        if !(terminated && length > 0) {
            return None;
        }
        self.lexer.skip_bytes(length + 1);

        let content = &remaining[..length];
        let node = Inline::symbol(content);
        self.push_node(node, nodes)
    }

    /// Just interpret the current token as [`Text`][ContentKind::Text]
    fn push_text(&mut self, token: &Token<'src>, nodes: &mut Vec<Inline<'src>>) -> ControlFlow {
        let node = Inline::text(token.content);
        self.push_node(node, nodes).unwrap()
    }

    fn push_ellipses(&self, dots: &'src [u8], nodes: &mut Vec<Inline<'src>>) -> ControlFlow {
        const ELLIPSIS_WIDTH: usize = 3;

        let mut start = 0;
        while dots[start..].len() > ELLIPSIS_WIDTH {
            nodes.push(Inline::ellipsis());
            start += ELLIPSIS_WIDTH;
        }

        let content = &dots[start..];
        if content.len() == ELLIPSIS_WIDTH {
            nodes.push(Inline::ellipsis());
        } else {
            let node = Inline::text(content);
            nodes.push(node);
        }
        ControlFlow::Continue
    }

    fn push_dashes(&self, dashes: &'src [u8], nodes: &mut Vec<Inline<'src>>) -> ControlFlow {
        const EM_DASH_WIDTH: usize = 3;
        const EN_DASH_WIDTH: usize = 2;

        let length = dashes.len();

        let (m, n) = if length % EN_DASH_WIDTH == 0 {
            (0, length / EN_DASH_WIDTH)
        } else {
            let n = {
                let mut n = 0;

                loop {
                    if (length - EN_DASH_WIDTH * n) % EM_DASH_WIDTH == 0 {
                        break n;
                    }
                    n += 1;
                }
            };

            ((length - EN_DASH_WIDTH * n) / EM_DASH_WIDTH, n)
        };

        for _ in 0..m {
            nodes.push(Inline::em_dash());
        }

        for _ in 0..n {
            nodes.push(Inline::en_dash());
        }
        ControlFlow::Continue
    }

    pub fn parse(&mut self) -> RichText<'src> {
        let mut content = vec![];

        while let Some(token) = self.lexer.next() {
            use TokenKind::*;

            let control_flow = match &token.kind {
                Text => Some(self.push_text(&token, &mut content)),
                Escape => Some(ControlFlow::Continue),
                Nbsp => self.push_node(Inline::non_breaking_space(), &mut content),
                NewLine => self.push_node(Inline::softbreak(), &mut content),
                HardBreak => self.push_node(Inline::hardbreak(), &mut content),
                Open(delimiter) => {
                    use Delimiter::*;
                    match delimiter {
                        Brace => todo!(),
                        BraceAsterisk => todo!(),
                        BraceCaret => todo!(),
                        BraceEqual => todo!(),
                        BraceHyphen => todo!(),
                        BracePlus => todo!(),
                        BraceDoubleQuote => {
                            self.push_node(Inline::left_double_quote(), &mut content)
                        }
                        BraceSingleQuote => {
                            self.push_node(Inline::left_single_quote(), &mut content)
                        }
                        BraceTilde => todo!(),
                        BraceUnderscore => todo!(),
                        Bracket => todo!(),
                        Parenthesis => todo!(),
                    }
                }
                Close(delimiter) => {
                    use Delimiter::*;
                    match delimiter {
                        Brace => todo!(),
                        BraceAsterisk => todo!(),
                        BraceCaret => todo!(),
                        BraceEqual => todo!(),
                        BraceHyphen => todo!(),
                        BracePlus => todo!(),
                        BraceDoubleQuote => {
                            self.push_node(Inline::right_double_quote(), &mut content)
                        }
                        BraceSingleQuote => {
                            self.push_node(Inline::right_single_quote(), &mut content)
                        }
                        BraceTilde => todo!(),
                        BraceUnderscore => todo!(),
                        Bracket => todo!(),
                        Parenthesis => todo!(),
                    }
                }
                Sequence(sequence_symbol) => {
                    use SequenceSymbol::*;
                    match sequence_symbol {
                        Backtick => todo!(),
                        Hyphen => Some(self.push_dashes(token.content, &mut content)),
                        Period => Some(self.push_ellipses(token.content, &mut content)),
                    }
                }
                Symbol(special_symbol) => {
                    use SpecialSymbol::*;
                    match special_symbol {
                        Asterisk => todo!(),
                        Caret => todo!(),
                        Colon => self.try_symbol(&mut content),
                        BracketCaret => todo!(),
                        BracketExclaim => todo!(),
                        LessThan => self.try_autolink(&mut content),
                        Pipe => Some(self.push_text(&token, &mut content)),
                        DoubleQuote => todo!(),
                        SingleQuote => todo!(),
                        Tilde => todo!(),
                        Underscore => todo!(),
                    }
                }
            };

            if let Some(control_flow) = control_flow {
                use ControlFlow::*;
                match control_flow {
                    Continue => continue,
                    Done => todo!("handle the Done control flow case"),
                    More => todo!("handle the More control flow case"),
                    Next => todo!("handle the Next controlo flow case"),
                }
            } else {
                self.push_text(&token, &mut content);
            }
        }

        content
    }
}
