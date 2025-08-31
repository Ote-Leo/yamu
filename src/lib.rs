use std::io;

pub mod html_rederer;
pub mod inline;
pub mod lexer;

pub type NodeId = u32;

pub trait Renderer {
    fn render<W: io::Write>(&self, node: &inline::Inline<'_>, output: &mut W) -> io::Result<()>;
}
