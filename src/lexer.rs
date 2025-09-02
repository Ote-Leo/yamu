#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequenceSymbol {
    Backtick,
    Hyphen,
    Period,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delimiter {
    Brace,
    BraceAsterisk,
    BraceCaret,
    BraceEqual,
    BraceHyphen,
    BracePlus,
    BraceDoubleQuote,
    BraceSingleQuote,
    BraceTilde,
    BraceUnderscore,
    Bracket,
    Parenthesis,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecialSymbol {
    Asterisk,
    Caret,
    Colon,
    BracketCaret,
    BracketExclaim,
    LessThan,
    Pipe,
    DoubleQuote,
    SingleQuote,
    Tilde,
    Underscore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Text,
    Escape,
    Nbsp,
    NewLine,
    HardBreak,
    Open(Delimiter),
    Close(Delimiter),
    Sequence(SequenceSymbol),
    Symbol(SpecialSymbol),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<'src> {
    pub content: &'src [u8],
    pub kind: TokenKind,
}

impl Token<'_> {
    pub fn len(&self) -> usize {
        self.content.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn is_special_byte(byte: &u8) -> bool {
    matches! {
        byte,
        b'*'
        | b'^'
        | b':'
        | b'<'
        | b'|'
        | b'"'
        | b'\''
        | b'\\'
        | b'~'
        | b'_'
        | b'`'
        | b'-'
        | b'.'
        | b'{' | b'}'
        | b'[' | b']'
        | b'(' | b')'
        | b'\r' | b'\n'
    }
}

/// Constructs a new slice by concatenating two **adjacent slices**, without allocating extra
/// memory.
fn concat_adjacent<'a>(left: &'a [u8], right: &'a [u8]) -> &'a [u8] {
    // Safety:
    // - `left` and `right` must come from the same original slice.
    // - `right` must start immediately after `left`.
    unsafe {
        let start = left.as_ptr();
        let right_start = right.as_ptr();
        assert_eq!(
            right_start,
            start.add(left.len()),
            "Slices are not adjancent"
        );

        let end = right_start.add(right.len());
        let length = end.offset_from(start) as usize;
        std::slice::from_raw_parts(start, length)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexer<'src> {
    source: &'src [u8],
    cursor: usize,
    next: Option<Token<'src>>,

    escape: bool,
    pub verbatim: bool,
}

impl<'src> Lexer<'src> {
    pub fn new(source: &'src [u8]) -> Self {
        Self {
            source,
            cursor: 0,
            next: None,

            escape: false,
            verbatim: false,
        }
    }

    pub fn remaining(&self) -> &'src [u8] {
        &self.source[self.cursor..]
    }

    /// Resets the lexer's state so that it would be save to modify the [`cursor`][Self::cursor]'s
    /// value.
    fn reset_cursor_state(&mut self) {
        self.next.take();
    }

    pub fn skip_bytes(&mut self, count: usize) {
        self.reset_cursor_state();
        self.cursor += count;
    }

    fn take_text(&mut self) -> TokenKind {
        while let Some(byte) = self.source.get(self.cursor) {
            if is_special_byte(byte) {
                break;
            }
            self.cursor += 1;
        }
        TokenKind::Text
    }

    fn take_sequence(&mut self, sequence_symbol: SequenceSymbol) -> TokenKind {
        let target_byte = match sequence_symbol {
            SequenceSymbol::Backtick => b'`',
            SequenceSymbol::Hyphen => b'-',
            SequenceSymbol::Period => b'.',
        };

        while let Some(&byte) = self.source.get(self.cursor) {
            if byte != target_byte {
                break;
            }
            self.cursor += 1;
        }

        TokenKind::Sequence(sequence_symbol)
    }

    fn shift_reduce(&mut self, kind: TokenKind) -> TokenKind {
        self.cursor += 1;
        kind
    }

    fn take_by_choice<Choices>(&mut self, choices: Choices, default: TokenKind) -> TokenKind
    where
        Choices: IntoIterator<Item = (u8, TokenKind)>,
    {
        let Some(&byte) = self.source.get(self.cursor) else {
            return default;
        };

        for (target_byte, kind) in choices.into_iter() {
            if target_byte == byte {
                return self.shift_reduce(kind);
            }
        }

        default
    }

    fn peek_byte(&self) -> Option<&u8> {
        self.source.get(self.cursor + 1)
    }

    fn next_byte(&mut self) -> Option<u8> {
        let byte = self.source.get(self.cursor)?;
        self.cursor += 1;
        Some(*byte)
    }

    fn lex_normal_mode(&mut self) -> Option<TokenKind> {
        use self::{Delimiter::*, SequenceSymbol::*, SpecialSymbol::*, TokenKind::*};

        let kind = match self.next_byte()? {
            b'\n' => NewLine,
            b'\r' => self.take_by_choice([(b'\n', NewLine)], NewLine),

            b'*' => self.take_by_choice([(b'}', Close(BraceAsterisk))], Symbol(Asterisk)),
            b'^' => self.take_by_choice([(b'}', Close(BraceCaret))], Symbol(Caret)),
            b':' => Symbol(Colon),
            b'<' => Symbol(LessThan),
            b'|' => Symbol(Pipe),
            b'\'' => self.take_by_choice([(b'}', Close(BraceSingleQuote))], Symbol(SingleQuote)),
            b'"' => self.take_by_choice([(b'}', Close(BraceDoubleQuote))], Symbol(DoubleQuote)),
            b'~' => self.take_by_choice([(b'}', Close(BraceTilde))], Symbol(Tilde)),
            b'_' => self.take_by_choice([(b'}', Close(BraceUnderscore))], Symbol(Underscore)),

            b'+' => self.take_by_choice([(b'}', Close(BracePlus))], Text),
            b'=' => self.take_by_choice([(b'}', Close(BraceEqual))], Text),

            b'{' => self.take_by_choice(
                [
                    (b'*', Open(BraceAsterisk)),
                    (b'^', Open(BraceCaret)),
                    (b'=', Open(BraceEqual)),
                    (b'-', Open(BraceHyphen)),
                    (b'+', Open(BracePlus)),
                    (b'"', Open(BraceDoubleQuote)),
                    (b'\'', Open(BraceSingleQuote)),
                    (b'~', Open(BraceTilde)),
                    (b'_', Open(BraceUnderscore)),
                ],
                Open(Brace),
            ),
            b'[' => self.take_by_choice(
                [(b'!', Symbol(BracketExclaim)), (b'^', Symbol(BracketCaret))],
                Open(Bracket),
            ),
            b']' => Close(Bracket),
            b'(' => Open(Parenthesis),
            b')' => Close(Parenthesis),

            b'-' => match self.source.get(self.cursor) {
                Some(b'}') => self.shift_reduce(Close(BraceHyphen)),
                Some(b'-') => self.take_sequence(Hyphen),
                _ => self.take_text(),
            },
            b'.' => self.take_sequence(Period),
            b'`' => self.take_sequence(Backtick),

            b'\\' => match self.source.get(self.cursor) {
                Some(b) if b.is_ascii_punctuation() || b.is_ascii_whitespace() => {
                    self.escape = !self.verbatim;
                    Escape
                }
                _ => Text,
            },

            _ => self.take_text(),
        };

        Some(kind)
    }

    fn lex_escape_mode(&mut self) -> Option<TokenKind> {
        use TokenKind::{HardBreak, Nbsp, Text};
        self.escape = false;

        let kind = match self.next_byte()? {
            b'\n' => HardBreak,
            b'\r' => self.take_by_choice([(b'\n', HardBreak)], HardBreak),

            b' ' | b'\t' => {
                let mut is_hard_break = false;

                while let Some(byte) = self.source.get(self.cursor) {
                    match byte {
                        b'\n' => {
                            self.cursor += 1;
                            is_hard_break = true;
                            break;
                        }
                        b'\r' => {
                            if let Some(b'\n') = self.peek_byte() {
                                self.cursor += 1;
                            }
                            self.cursor += 1;
                            is_hard_break = true;
                            break;
                        }
                        b' ' | b'\t' => self.cursor += 1,
                        _ => break,
                    }
                }

                if is_hard_break { HardBreak } else { Nbsp }
            }
            _ => Text,
        };

        Some(kind)
    }

    fn token(&mut self) -> Option<Token<'src>> {
        let start = self.cursor;

        let kind = if self.escape {
            self.lex_escape_mode()
        } else {
            self.lex_normal_mode()
        };
        let kind = kind?;

        debug_assert!(self.cursor > start);
        let content = &self.source[start..self.cursor];
        let token = Token { kind, content };
        Some(token)
    }

    fn next_token(&mut self) -> Option<Token<'src>> {
        use TokenKind::Text;
        let mut current = self.token();

        if let Some(Token {
            content,
            kind: Text,
        }) = &mut current
        {
            self.next = self.token();
            while let Some(Token {
                content: right,
                kind: Text,
            }) = self.next
            {
                *content = concat_adjacent(content, right);
                self.next = self.token();
            }
        }

        current
    }
}

impl<'src> Iterator for Lexer<'src> {
    type Item = Token<'src>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next.take() {
            None => self.next_token(),
            token => token,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Delimiter::*, SequenceSymbol::*, SpecialSymbol::*, TokenKind::*, *};

    macro_rules! test_lex {
        ($($st:ident,)? $src:expr $(,$($token:expr),* $(,)?)?) => {
            #[allow(unused)]
            let actual = super::Lexer::new($src.as_bytes()).collect::<Vec<_>>();
            let expected: Vec<Token> = vec![$($($token),*,)?];
            assert_eq!(expected, actual, "{:?}", $src);
        };
    }

    impl<'src> TokenKind {
        fn l(self, content: &'src str) -> super::Token<'src> {
            Token {
                kind: self,
                content: content.as_bytes(),
            }
        }
    }

    #[test]
    fn there_are_no_tokens_in_nothing() {
        test_lex!("");
    }

    #[test]
    fn basic() {
        test_lex!("abc", Text.l("abc"));
        test_lex!(
            "para w/ some _emphasis_ and *strong*.",
            Text.l("para w/ some "),
            Symbol(Underscore).l("_"),
            Text.l("emphasis"),
            Symbol(Underscore).l("_"),
            Text.l(" and "),
            Symbol(Asterisk).l("*"),
            Text.l("strong"),
            Symbol(Asterisk).l("*"),
            Sequence(Period).l("."),
        );
    }

    #[test]
    fn escape() {
        test_lex!(r#"\a"#, Text.l(r#"\a"#));
        test_lex!(r#"\\a"#, Escape.l(r#"\"#), Text.l(r#"\a"#));
        test_lex!(r#"\."#, Escape.l(r#"\"#), Text.l("."));
        test_lex!(r#"\ "#, Escape.l(r#"\"#), Nbsp.l(" "));
        test_lex!(r#"\{-"#, Escape.l(r#"\"#), Text.l("{-"));
    }

    #[test]
    fn hardbreaks_only_exist_after_an_escape() {
        test_lex!("\\\n", Escape.l(r#"\"#), HardBreak.l("\n"));
        test_lex!("\\\r", Escape.l(r#"\"#), HardBreak.l("\r"));
        test_lex!("\\\r\n", Escape.l(r#"\"#), HardBreak.l("\r\n"));
    }

    #[test]
    fn hardbreaks() {
        test_lex!("a\\\n", Text.l("a"), Escape.l("\\"), HardBreak.l("\n"));
        test_lex!(
            "a\\   \n",
            Text.l("a"),
            Escape.l("\\"),
            HardBreak.l("   \n")
        );
        test_lex!(
            "a\\\t \t \n",
            Text.l("a"),
            Escape.l("\\"),
            HardBreak.l("\t \t \n")
        );
        test_lex!(
            "a\\\t \t \nb",
            Text.l("a"),
            Escape.l("\\"),
            HardBreak.l("\t \t \n"),
            Text.l("b")
        );
    }

    #[test]
    fn delimiters() {
        test_lex!("{-", Open(BraceHyphen).l("{-"));
        test_lex!("-}", Close(BraceHyphen).l("-}"));
        test_lex!("{++}", Open(BracePlus).l("{+"), Close(BracePlus).l("+}"));
    }

    #[test]
    fn special_symbols() {
        test_lex!(
            r#"'*^[!<|"~_"#,
            Symbol(SingleQuote).l("'"),
            Symbol(Asterisk).l("*"),
            Symbol(Caret).l("^"),
            Symbol(BracketExclaim).l("[!"),
            Symbol(LessThan).l("<"),
            Symbol(Pipe).l("|"),
            Symbol(DoubleQuote).l("\""),
            Symbol(Tilde).l("~"),
            Symbol(Underscore).l("_"),
        );
        test_lex!(
            "''''",
            Symbol(SingleQuote).l("'"),
            Symbol(SingleQuote).l("'"),
            Symbol(SingleQuote).l("'"),
            Symbol(SingleQuote).l("'"),
        );
    }

    #[test]
    fn sequences() {
        test_lex!("`", Sequence(Backtick).l("`"));
        test_lex!("```", Sequence(Backtick).l("```"));
        test_lex!(
            "`-.",
            Sequence(Backtick).l("`"),
            Text.l("-"),
            Sequence(Period).l("."),
        );
    }
}
