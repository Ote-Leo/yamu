use std::io;

use crate::{
    Renderer,
    inline::{ContainerKind, ContentContainerKind, ContentKind, Inline, InlineKind, SymbolKind},
};

fn open_anchor<W: io::Write>(is_email: bool, destination: &[u8], output: &mut W) -> io::Result<()> {
    output.write_all(b"<a href=\"")?;
    if is_email {
        output.write_all(b"mailto:")?;
    }
    output.write_all(destination)?;
    output.write_all(b"\">")?;

    Ok(())
}

impl<'src> Inline<'src> {
    fn open_tag<W: io::Write>(&self, output: &mut W) -> io::Result<()> {
        use InlineKind::*;
        let bytes: &[u8] = match self.kind {
            Content { content, ref kind } => {
                use ContentKind::*;
                match &kind {
                    AutoLink { is_email } => return open_anchor(*is_email, content, output),
                    Code => b"<code>",
                    Symbol | Text | RawInline { .. } => return Ok(()),
                }
            }
            Container { ref kind, .. } => {
                use ContainerKind::*;
                match kind {
                    Delete => b"<del>",
                    Empahsis => b"<em>",
                    Insert => b"<ins>",
                    Mark => b"<mark>",
                    Strong => b"<strong>",
                    SubScript => b"<sub>",
                    SuperScript => b"<sup>",
                }
            }
            ContentContainer {
                content, ref kind, ..
            } => {
                use ContentContainerKind::*;
                match &kind {
                    InlineLink { is_email } => return open_anchor(*is_email, content, output),
                }
            }
            Symbol { .. } => return Ok(()),
        };

        output.write_all(bytes)?;
        Ok(())
    }

    fn close_tag<W: io::Write>(&self, output: &mut W) -> io::Result<()> {
        use InlineKind::*;
        let bytes: &[u8] = match self.kind {
            Content { ref kind, .. } => {
                use ContentKind::*;
                match &kind {
                    AutoLink { .. } => b"</a>",
                    Code => b"</code>",
                    Symbol | Text | RawInline { .. } => return Ok(()),
                }
            }
            Container { ref kind, .. } => {
                use ContainerKind::*;
                match kind {
                    Delete => b"</del>",
                    Empahsis => b"</em>",
                    Insert => b"</ins>",
                    Mark => b"</mark>",
                    Strong => b"</strong>",
                    SubScript => b"</sub>",
                    SuperScript => b"</sup>",
                }
            }
            ContentContainer { ref kind, .. } => {
                use ContentContainerKind::*;
                match &kind {
                    InlineLink { .. } => b"</a>",
                }
            }
            Symbol { .. } => return Ok(()),
        };

        output.write_all(bytes)?;
        Ok(())
    }
}

enum ChildKind<'src, 'cont> {
    Node(&'cont Inline<'src>),
    Close(&'cont Inline<'src>),
}

pub trait SymbolResolver {
    fn resolve(&self, symbol: &[u8], output: &mut dyn io::Write) -> io::Result<()>;

    fn unknown(&self, symbol: &[u8], output: &mut dyn io::Write) -> io::Result<()> {
        output.write_all(b":")?;
        write_raw_text(symbol, output)?;
        output.write_all(b":")?;
        Ok(())
    }
}

#[derive(Default)]
pub struct HtmlRenderer {
    symbol_resolver: Option<Box<dyn SymbolResolver>>,
}

fn escape_byte(byte: u8, output: &mut dyn io::Write) -> io::Result<()> {
    let bytes: &[u8] = match byte {
        b'<' => b"&lt;",
        b'>' => b"&gt;",
        b'&' => b"&amp;",
        _ => unreachable!(),
    };

    output.write_all(bytes)
}

fn write_raw_text(content: &[u8], output: &mut dyn io::Write) -> io::Result<()> {
    let mut i = 0;
    for (j, &byte) in content.iter().enumerate() {
        match byte {
            b'<' | b'>' | b'&' => {
                output.write_all(&content[i..j])?;
                escape_byte(byte, output)?;
                i = j + 1;
            }
            _ => continue,
        }
    }
    output.write_all(&content[i..])?;
    Ok(())
}

fn write_symbol<W: io::Write>(symbol: &SymbolKind, output: &mut W) -> io::Result<()> {
    use SymbolKind::*;
    let bytes: &[u8] = match symbol {
        LeftDoubleQuote => b"&ldquo;",
        RightDoubleQuote => b"&rdquo;",
        LeftSingleQuote => b"&lsquo;",
        RightSingleQuote => b"&rsquo;",
        Ellipsis => b"&hellip;",
        EmDash => b"&mdash;",
        EnDash => b"&ndash;",
        HardBreak => b"<br/>",
        NonBreakingSpace => b"&nbsp;",
        SoftBreak => b"\n",
    };

    output.write_all(bytes)
}

impl Renderer for HtmlRenderer {
    fn render<W: io::Write>(&self, node: &Inline<'_>, output: &mut W) -> io::Result<()> {
        use ChildKind::*;
        use InlineKind::*;

        let mut node_stack = vec![Node(node)];
        while let Some(node) = node_stack.pop() {
            match &node {
                Node(node) => match &node.kind {
                    Container { children, .. } | ContentContainer { children, .. } => {
                        node.open_tag(output)?;
                        node_stack.push(Close(node));
                        for child in children.iter().rev() {
                            node_stack.push(Node(child));
                        }
                    }
                    Content {
                        content,
                        kind: ContentKind::RawInline { format },
                    } => {
                        if format != b"html" {
                            continue;
                        }
                        output.write_all(content)?;
                    }
                    Content {
                        content,
                        kind: ContentKind::Symbol,
                    } => {
                        if let Some(ref resolver) = self.symbol_resolver {
                            resolver.resolve(content, output)?;
                        } else {
                            output.write_all(b":")?;
                            write_raw_text(content, output)?;
                            output.write_all(b":")?;
                        }
                    }
                    Content { content, .. } => {
                        node.open_tag(output)?;
                        write_raw_text(content, output)?;
                        node.close_tag(output)?;
                    }
                    Symbol { kind: symbol } => write_symbol(symbol, output)?,
                },
                Close(container) => container.close_tag(output)?,
            }
        }

        Ok(())
    }
}

pub fn render_rich_text<W: io::Write>(rich_text: &[Inline<'_>], output: &mut W) -> io::Result<()> {
    let renderer = HtmlRenderer::default();
    for node in rich_text.iter() {
        renderer.render(node, output)?;
    }
    Ok(())
}
