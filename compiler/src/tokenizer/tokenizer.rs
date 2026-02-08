use crate::context::Context;
use super::tokens::{Token, TokenType};
use core::str;

pub fn tokenize(context: &Context) -> Vec<Token> {
    let mut tokenizer = Tokenizer::new(context);
    tokenizer.tokenize();
    tokenizer.tokens
}

struct Tokenizer<'a> {
    context: &'a Context,
    chars: &'a [u8],
    tokens: Vec<Token>,
    pos: usize,
}

impl<'a> Tokenizer<'a> {
    fn new(context: &'a Context) -> Self {
        Tokenizer {
            context,
            chars: context.source_code.as_bytes(),
            tokens: Vec::with_capacity(context.source_code.len() / 8),
            pos: 0,
        }
    }

    fn peek(&self, n: usize) -> Option<u8> {
        self.chars.get(self.pos + n).cloned()
    }

    fn peek_and(&self, n:usize, check: impl FnOnce(u8) -> bool) -> bool {
        match self.peek(n) {
            Some(c) => check(c),
            None => false,
        }
    }

    fn peek_and_is(&self, n: usize, value: u8) -> bool {
        match self.peek(n) {
            Some(c) => c == value,
            None => false,
        }
    }

    fn consume(&mut self, n:usize) {
        self.pos += n;
    }

    fn add_token(&mut self, start:usize, len: usize, token_type: TokenType) {
        let token = Token {
            token_type,
            len: len as u16,
            position: start as u32,
        };
        self.tokens.push(token);
    }

    // Utilities
    fn consume_scientific_notation(&mut self, start:usize) -> bool {
        if self.peek_and(0, |c| c == b'E' || c == b'e') {
            self.consume(1);
            if self.peek_and(0, |c| c == b'-' || c == b'+') {
                self.consume(1);
            }
            if self.peek_and(0, |c| c.is_ascii_digit()) {
                self.consume(1);
                while self.peek_and(0, |c| c.is_ascii_digit()) {
                    self.consume(1);
                }
                // Check for trailing characters
                if self.peek_and(0, |c| c.is_ascii_alphabetic() || c == b'.' || c == b'_') {
                    let mut len: usize = 1;
                    while self.peek_and(len, |c| c.is_ascii_alphanumeric() || c == b'_') {
                        len += 1;
                    }
                    self.context.report_error_diagnostic(
                        "Invalid identifier".to_string(),
                        start,
                        (self.pos - start) + len,
                    );
                    self.consume(len);
                } else {
                    return true;
                }
            } else {
                self.context.report_error_diagnostic(
                    "Invalid double constant".to_string(),
                    start,
                    self.pos - start,
                );
            }
        }
        false
    }

    fn tokenize(&mut self) {
        while let Some(c) = self.peek(0) {
            match c {
                // Alpha or underscore start
                c if c.is_ascii_alphabetic() || c == b'_' => {
                    let start = self.pos;
                    self.consume(1);
                    while self.peek_and(0, |c| c.is_ascii_alphanumeric() || c == b'_') {
                        self.consume(1);
                    }
                    let end = self.pos;
                    // Check if it is a keyword
                    let string = unsafe { str::from_utf8_unchecked(&self.chars[start..end]) };
                    match string {
                        "int" => {
                            self.add_token(start, end - start, TokenType::Int);
                        }
                        "long" => {
                            self.add_token(start, end - start, TokenType::Long);
                        }
                        "unsigned" => {
                            self.add_token(start, end - start, TokenType::Unsigned);
                        }
                        "signed" => {
                            self.add_token(start, end - start, TokenType::Signed);
                        }
                        "double" => {
                            self.add_token(start, end - start, TokenType::Double);
                        }
                        "void" => {
                            self.add_token(start, end - start, TokenType::Void);
                        }
                        "return" => {
                            self.add_token(start, end - start, TokenType::Return);
                        }
                        "if" => {
                            self.add_token(start, end - start, TokenType::If);
                        }
                        "else" => {
                            self.add_token(start, end - start, TokenType::Else);
                        }
                        "while" => {
                            self.add_token(start, end - start, TokenType::While);
                        }
                        "for" => {
                            self.add_token(start, end - start, TokenType::For);
                        }
                        "do" => {
                            self.add_token(start, end - start, TokenType::Do);
                        }
                        "continue" => {
                            self.add_token(start, end - start, TokenType::Continue);
                        }
                        "break" => {
                            self.add_token(start, end - start, TokenType::Break);
                        }
                        "goto" => {
                            self.add_token(start, end - start, TokenType::Goto);
                        }
                        "switch" => {
                            self.add_token(start, end - start, TokenType::Switch);
                        }
                        "case" => {
                            self.add_token(start, end - start, TokenType::Case);
                        }
                        "default" => {
                            self.add_token(start, end - start, TokenType::Default);
                        }
                        "extern" => {
                            self.add_token(start, end - start, TokenType::Extern);
                        }
                        "static" => {
                            self.add_token(start, end - start, TokenType::Static);
                        }
                        _ => {
                            // Identity
                            self.add_token(start, end - start, TokenType::Id);
                        }
                    }
                }
                // Digit start
                c if c.is_ascii_digit() => {
                    let start = self.pos;
                    self.consume(1);
                    while self.peek_and(0, |c| c.is_ascii_digit()) {
                        self.consume(1);
                    }

                    if self.consume_scientific_notation(start) {
                        // Double
                        self.add_token(start, self.pos - start, TokenType::DoubleConstant);
                    } else if self.peek_and_is(0, b'.') {
                        // Double
                        self.consume(1);

                        // Consume any digits
                        while self.peek_and(0, |c| c.is_ascii_digit()) {
                            self.consume(1);
                        }

                        self.consume_scientific_notation(start);
                        if self.peek_and(0, |c| c.is_ascii_alphabetic() || c == b'.' || c == b'_') {
                            let mut len: usize = 1;
                            while self.peek_and(len, |c| c.is_ascii_alphanumeric() || c == b'_') {
                                len += 1;
                            }
                            self.context.report_error_diagnostic(
                                "Invalid identifier".to_string(),
                                start,
                                (self.pos - start) + len,
                            );
                            self.consume(len);
                        } else {
                            self.add_token(start, self.pos - start, TokenType::DoubleConstant);
                        }
                    } else {
                        // Integer
                        let mut is_long = false;
                        let mut is_unsigned = false;
                        loop {
                            if !is_long && self.peek_and(0, |c| c == b'L' || c == b'l') {
                                is_long = true;
                                self.consume(1);
                                continue
                            } else if !is_unsigned && self.peek_and(0, |c| c == b'U' || c == b'u') {
                                is_unsigned = true;
                                self.consume(1);
                                continue
                            }
                            break;
                        }

                        // Check for alphanumeric after, which would make this an invalid identifier
                        if self.peek_and(0, |c| c.is_ascii_alphabetic() || c == b'.' || c == b'_') {
                            let mut len: usize = 1;
                            while self.peek_and(len, |c| c.is_ascii_alphanumeric() || c == b'_') {
                                len += 1;
                            }
                            self.context.report_error_diagnostic(
                                "Invalid identifier".to_string(),
                                start,
                                (self.pos - start) + len,
                            );
                            self.consume(len);
                        } else {
                            let ty = match (is_unsigned, is_long) {
                                (false, false) => TokenType::IntConstant,
                                (true, false) => TokenType::UnsignedIntConstant,
                                (false, true) => TokenType::LongConstant,
                                (true, true) => TokenType::UnsignedLongConstant,
                            };
                            self.add_token(start, self.pos - start, ty)
                        }
                    }
                }
                b'.' => {
                    // Double
                    let start = self.pos;
                    self.consume(1);

                    // Consume any digits
                    while self.peek_and(0, |c| c.is_ascii_digit()) {
                        self.consume(1);
                    }
                    self.consume_scientific_notation(start);
                    self.add_token(start, self.pos - start, TokenType::DoubleConstant);
                }
                // Symbols
                b';' => {
                    self.add_token(self.pos, 1, TokenType::SemiColon);
                    self.consume(1);
                }
                b'(' => {
                    self.add_token(self.pos, 1, TokenType::LeftParen);
                    self.consume(1);
                }
                b')' => {
                    self.add_token(self.pos, 1, TokenType::RightParen);
                    self.consume(1);
                }
                b'{' => {
                    self.add_token(self.pos, 1, TokenType::LeftBrace);
                    self.consume(1);
                }
                b'}' => {
                    self.add_token(self.pos, 1, TokenType::RightBrace);
                    self.consume(1);
                }
                b'~' => {
                    self.add_token(self.pos, 1, TokenType::Tilde);
                    self.consume(1);
                }
                b':' => {
                    self.add_token(self.pos, 1, TokenType::Colon);
                    self.consume(1);
                }
                b'?' => {
                    self.add_token(self.pos, 1, TokenType::QuestionMark);
                    self.consume(1);
                }
                b',' => {
                    self.add_token(self.pos, 1, TokenType::Comma);
                    self.consume(1);
                }
                b'+' => {
                    if self.peek_and_is(1, b'+') {
                        self.add_token(self.pos, 2, TokenType::TwoPlus);
                        self.consume(2);
                    } else if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::PlusEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Plus);
                        self.consume(1);
                    }
                }
                b'-' => {
                    if self.peek_and_is(1, b'-') {
                        self.add_token(self.pos, 2, TokenType::TwoHyphen);
                        self.consume(2);
                    } else if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::HyphenEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Hyphen);
                        self.consume(1);
                    }
                }
                b'*' => {
                    if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::AsteriskEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Asterisk);
                        self.consume(1);
                    }
                }
                b'/' => {
                    if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::ForwardSlashEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::ForwardSlash);
                        self.consume(1);
                    }
                }
                b'%' => {
                    if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::PercentEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Percent);
                        self.consume(1);
                    }
                }
                b'^' => {
                    if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::CaretEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Caret);
                        self.consume(1);
                    }
                }
                b'|' => {
                    if self.peek_and_is(1, b'|') {
                        self.add_token(self.pos, 2, TokenType::TwoPipe);
                        self.consume(2);
                    } else if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::PipeEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Pipe);
                        self.consume(1);
                    }
                }
                b'&' => {
                    if self.peek_and_is(1, b'&') {
                        self.add_token(self.pos, 2, TokenType::TwoAmpersand);
                        self.consume(2);
                    } else if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::AmpersandEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Ampersand);
                        self.consume(1);
                    }
                }
                b'=' => {
                    if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::TwoEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Equal);
                        self.consume(1);
                    }
                }
                b'!' => {
                    if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::BangEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::Bang);
                        self.consume(1);
                    }
                }
                b'<' => {
                    if self.peek_and_is(1, b'<') {
                        if self.peek_and_is(2, b'=') {
                            self.add_token(self.pos, 3, TokenType::TwoLeftAngleEqual);
                            self.consume(3);
                        } else {
                            self.add_token(self.pos, 2, TokenType::TwoLeftAngle);
                            self.consume(2);
                        }
                    } else if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::LeftAngleEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::LeftAngle);
                        self.consume(1);
                    }
                }
                b'>' => {
                    if self.peek_and_is(1, b'>') {
                        if self.peek_and_is(2, b'=') {
                            self.add_token(self.pos, 3, TokenType::TwoRightAngleEqual);
                            self.consume(3);
                        } else {
                            self.add_token(self.pos, 2, TokenType::TwoRightAngle);
                            self.consume(2);
                        }
                    } else if self.peek_and_is(1, b'=') {
                        self.add_token(self.pos, 2, TokenType::RightAngleEqual);
                        self.consume(2);
                    } else {
                        self.add_token(self.pos, 1, TokenType::RightAngle);
                        self.consume(1);
                    }
                }
                // Whitespace
                c if c.is_ascii_whitespace() => {
                    self.consume(1);
                }
                _ => {
                    // Unsupported character
                    self.context.report_error_diagnostic("Invalid character".to_string(), self.pos, 1);
                    self.consume(1);
                }
            }
        }
    }
}