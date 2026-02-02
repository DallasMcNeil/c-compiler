use crate::context::Context;
use crate::tokens::{Token, TokenType};
use core::str;
use std::cell::Cell;

/// Process the input source file, tokenizing it
pub fn tokenize(context: &Context) -> Vec<Token> {
    // TODO: Preallocated sizes are just guesses, could be optimized
    let mut tokens: Vec<Token> = Vec::with_capacity(context.source_code.len() / 8);

    let chars = context.source_code.as_bytes();
    let pos: Cell<usize> = Cell::new(0);
    let consume = || pos.set(pos.get() + 1);
    let consume_n = |n: usize| pos.set(pos.get() + n);
    let peek = |offset: usize| -> Option<u8> { chars.get(pos.get() + offset).cloned() };

    let mut add_token = |pos: usize, len: usize, token_type: TokenType| {
        let token = Token {
            token_type,
            len: len as u16,
            position: pos as u32,
        };
        tokens.push(token);
    };

    // Utilities
    let consume_scientific_notation = |start: usize| -> bool {
        if peek(0).is_some_and(|c| c == b'E' || c == b'e') {
            consume();
            if peek(0).is_some_and(|c| c == b'-' || c == b'+') {
                consume();
            }
            if peek(0).is_some_and(|c| c.is_ascii_digit()) {
                consume();
                while peek(0).is_some_and(|c| c.is_ascii_digit()) {
                    consume();
                }
                // Check for trailing characters
                if peek(0).is_some_and(|c| c.is_ascii_alphabetic() || c == b'.' || c == b'_') {
                    let mut len: usize = 1;
                    while peek(len).is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
                        len += 1;
                    }
                    context.report_error_diagnostic(
                        "Invalid identifier".to_string(),
                        start,
                        (pos.get() - start) + len,
                    );
                    consume_n(len);
                } else {
                    return true;
                }
            } else {
                context.report_error_diagnostic(
                    "Invalid double constant".to_string(),
                    start,
                    pos.get() - start,
                );
            }
        }
        false
    };

    while let Some(c) = peek(0) {
        match c {
            // Alpha or underscore start
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = pos.get();
                consume();
                while peek(0).is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
                    consume();
                }
                let end = pos.get();
                // Check if it is a keyword
                let string = unsafe { str::from_utf8_unchecked(&chars[start..end]) };
                match string {
                    "int" => {
                        add_token(start, end - start, TokenType::Int);
                    }
                    "long" => {
                        add_token(start, end - start, TokenType::Long);
                    }
                    "unsigned" => {
                        add_token(start, end - start, TokenType::Unsigned);
                    }
                    "signed" => {
                        add_token(start, end - start, TokenType::Signed);
                    }
                    "double" => {
                        add_token(start, end - start, TokenType::Double);
                    }
                    "void" => {
                        add_token(start, end - start, TokenType::Void);
                    }
                    "return" => {
                        add_token(start, end - start, TokenType::Return);
                    }
                    "if" => {
                        add_token(start, end - start, TokenType::If);
                    }
                    "else" => {
                        add_token(start, end - start, TokenType::Else);
                    }
                    "while" => {
                        add_token(start, end - start, TokenType::While);
                    }
                    "for" => {
                        add_token(start, end - start, TokenType::For);
                    }
                    "do" => {
                        add_token(start, end - start, TokenType::Do);
                    }
                    "continue" => {
                        add_token(start, end - start, TokenType::Continue);
                    }
                    "break" => {
                        add_token(start, end - start, TokenType::Break);
                    }
                    "goto" => {
                        add_token(start, end - start, TokenType::Goto);
                    }
                    "switch" => {
                        add_token(start, end - start, TokenType::Switch);
                    }
                    "case" => {
                        add_token(start, end - start, TokenType::Case);
                    }
                    "default" => {
                        add_token(start, end - start, TokenType::Default);
                    }
                    "extern" => {
                        add_token(start, end - start, TokenType::Extern);
                    }
                    "static" => {
                        add_token(start, end - start, TokenType::Static);
                    }
                    _ => {
                        // Identity
                        add_token(start, end - start, TokenType::Id);
                    }
                }
            }
            // Digit start
            c if c.is_ascii_digit() => {
                let start = pos.get();
                consume();
                while peek(0).is_some_and(|c| c.is_ascii_digit()) {
                    consume();
                }

                if consume_scientific_notation(start) {
                    add_token(start, pos.get() - start, TokenType::DoubleConstant);
                    continue;
                }

                if peek(0).is_some_and(|c| c == b'.') {
                    // Double
                    consume();

                    // Consume any digits
                    while peek(0).is_some_and(|c| c.is_ascii_digit()) {
                        consume();
                    }

                    consume_scientific_notation(start);
                    if peek(0).is_some_and(|c| c.is_ascii_alphabetic() || c == b'.' || c == b'_') {
                        let mut len: usize = 1;
                        while peek(len).is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
                            len += 1;
                        }
                        context.report_error_diagnostic(
                            "Invalid identifier".to_string(),
                            start,
                            (pos.get() - start) + len,
                        );
                        consume_n(len);
                    } else {
                        add_token(start, pos.get() - start, TokenType::DoubleConstant);
                    }
                } else {
                    // Integer
                    let mut is_long = false;
                    let mut is_unsigned = false;
                    loop {
                        if !is_long && peek(0).is_some_and(|c| c == b'L' || c == b'l') {
                            is_long = true;
                            consume();
                            continue
                        } else if !is_unsigned && peek(0).is_some_and(|c| c == b'U' || c == b'u') {
                            is_unsigned = true;
                            consume();
                            continue
                        }
                        break;
                    }

                    // Check for alphanumeric after, which would make this an invalid identifier
                    if peek(0).is_some_and(|c| c.is_ascii_alphabetic() || c == b'.' || c == b'_') {
                        let mut len: usize = 1;
                        while peek(len).is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
                            len += 1;
                        }
                        context.report_error_diagnostic(
                            "Invalid identifier".to_string(),
                            start,
                            (pos.get() - start) + len,
                        );
                        consume_n(len);
                    } else {
                        let end = pos.get();
                        let ty = match (is_unsigned, is_long) {
                            (false, false) => TokenType::IntConstant,
                            (true, false) => TokenType::UnsignedIntConstant,
                            (false, true) => TokenType::LongConstant,
                            (true, true) => TokenType::UnsignedLongConstant,
                        };
                        add_token(start, end - start, ty)
                    }
                }
            }
            b'.' => {
                // Double
                let start = pos.get();
                consume();

                // Consume any digits
                while peek(0).is_some_and(|c| c.is_ascii_digit()) {
                    consume();
                }
                consume_scientific_notation(start);
                add_token(start, pos.get() - start, TokenType::DoubleConstant);
            }
            // Whitespace
            c if c.is_ascii_whitespace() => {
                consume();
            }
            // Symbols
            b';' => {
                add_token(pos.get(), 1, TokenType::SemiColon);
                consume();
            }
            b'(' => {
                add_token(pos.get(), 1, TokenType::LeftParen);
                consume();
            }
            b')' => {
                add_token(pos.get(), 1, TokenType::RightParen);
                consume();
            }
            b'{' => {
                add_token(pos.get(), 1, TokenType::LeftBrace);
                consume();
            }
            b'}' => {
                add_token(pos.get(), 1, TokenType::RightBrace);
                consume();
            }
            b'~' => {
                add_token(pos.get(), 1, TokenType::Tilde);
                consume();
            }
            b':' => {
                add_token(pos.get(), 1, TokenType::Colon);
                consume();
            }
            b'?' => {
                add_token(pos.get(), 1, TokenType::QuestionMark);
                consume();
            }
            b',' => {
                add_token(pos.get(), 1, TokenType::Comma);
                consume();
            }
            b'+' => {
                if peek(1).is_some_and(|c| c == b'+') {
                    add_token(pos.get(), 2, TokenType::TwoPlus);
                    consume();
                    consume();
                } else if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::PlusEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Plus);
                    consume();
                }
            }
            b'-' => {
                if peek(1).is_some_and(|c| c == b'-') {
                    add_token(pos.get(), 2, TokenType::TwoHyphen);
                    consume();
                    consume();
                } else if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::HyphenEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Hyphen);
                    consume();
                }
            }
            b'*' => {
                if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::AsteriskEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Asterisk);
                    consume();
                }
            }
            b'/' => {
                if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::ForwardSlashEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::ForwardSlash);
                    consume();
                }
            }
            b'%' => {
                if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::PercentEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Percent);
                    consume();
                }
            }
            b'^' => {
                if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::CaretEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Caret);
                    consume();
                }
            }
            b'|' => {
                if peek(1).is_some_and(|c| c == b'|') {
                    add_token(pos.get(), 2, TokenType::TwoPipe);
                    consume();
                    consume();
                } else if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::PipeEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Pipe);
                    consume();
                }
            }
            b'&' => {
                if peek(1).is_some_and(|c| c == b'&') {
                    add_token(pos.get(), 2, TokenType::TwoAmpersand);
                    consume();
                    consume();
                } else if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::AmpersandEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Ampersand);
                    consume();
                }
            }
            b'<' => {
                if peek(1).is_some_and(|c| c == b'<') {
                    if peek(2).is_some_and(|c| c == b'=') {
                        add_token(pos.get(), 3, TokenType::TwoLeftAngleEqual);
                        consume();
                        consume();
                        consume();
                    } else {
                        add_token(pos.get(), 2, TokenType::TwoLeftAngle);
                        consume();
                        consume();
                    }
                } else if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::LeftAngleEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::LeftAngle);
                    consume();
                }
            }
            b'>' => {
                if peek(1).is_some_and(|c| c == b'>') {
                    if peek(2).is_some_and(|c| c == b'=') {
                        add_token(pos.get(), 3, TokenType::TwoRightAngleEqual);
                        consume();
                        consume();
                        consume();
                    } else {
                        add_token(pos.get(), 2, TokenType::TwoRightAngle);
                        consume();
                        consume();
                    }
                } else if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::RightAngleEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::RightAngle);
                    consume();
                }
            }
            b'=' => {
                if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::TwoEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Equal);
                    consume();
                }
            }
            b'!' => {
                if peek(1).is_some_and(|c| c == b'=') {
                    add_token(pos.get(), 2, TokenType::BangEqual);
                    consume();
                    consume();
                } else {
                    add_token(pos.get(), 1, TokenType::Bang);
                    consume();
                }
            }
            _ => {
                // Unsupported character
                context.report_error_diagnostic("Invalid character".to_string(), pos.get(), 1);
                consume();
            }
        }
    }

    tokens
}
