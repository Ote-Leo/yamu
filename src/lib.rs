use std::io;

pub mod html_rederer;

pub type NodeId = u32;
pub type RichText<'src> = Vec<Inline<'src>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentKind<'src> {
    AutoLink { is_email: bool },
    Code,
    Text,
    RawInline { format: &'src [u8] },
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
    meta: Option<NodeId>,
    kind: InlineKind<'src>,
}

pub trait Renderer {
    fn render<W: io::Write>(&self, node: &Inline<'_>, output: &mut W) -> io::Result<()>;
}
