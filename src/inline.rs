use crate::lexer::{Lexer, SequenceSymbol, SpecialSymbol, Token, TokenKind};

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
        use self::{ContentKind::AutoLink, InlineKind::Content};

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
        let node = Inline {
            meta: None,
            kind: Content {
                content,
                kind: AutoLink { is_email },
            },
        };
        self.push_node(node, nodes)
    }

    fn try_symbol(&mut self, nodes: &mut Vec<Inline<'src>>) -> Option<ControlFlow> {
        use self::{ContentKind::Symbol, InlineKind::Content};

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
        let node = Inline {
            meta: None,
            kind: Content {
                content,
                kind: Symbol,
            },
        };
        self.push_node(node, nodes)
    }

    /// Just interpret the current token as [`Text`][ContentKind::Text]
    fn push_text(&mut self, token: &Token<'src>, nodes: &mut Vec<Inline<'src>>) -> ControlFlow {
        let node = Inline {
            meta: None,
            kind: InlineKind::Content {
                content: token.content,
                kind: ContentKind::Text,
            },
        };

        self.push_node(node, nodes).unwrap()
    }

    pub fn parse(&mut self) -> RichText<'src> {
        let mut content = vec![];

        while let Some(token) = self.lexer.next() {
            use TokenKind::*;
            let control_flow = match &token.kind {
                Text => todo!(),
                Escape => todo!(),
                Nbsp => self.push_node(
                    Inline {
                        meta: None,
                        kind: InlineKind::Symbol {
                            kind: SymbolKind::NonBreakingSpace,
                        },
                    },
                    &mut content,
                ),
                NewLine => todo!(),
                HardBreak => self.push_node(
                    Inline {
                        meta: None,
                        kind: InlineKind::Symbol {
                            kind: SymbolKind::HardBreak,
                        },
                    },
                    &mut content,
                ),
                Open(delimiter) => todo!(),
                Close(delimiter) => todo!(),
                Sequence(sequence_symbol) => {
                    use SequenceSymbol::*;
                    match sequence_symbol {
                        Backtick => todo!(),
                        Hyphen => todo!(),
                        Period => todo!(),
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
                        Pipe => todo!(),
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
