use core::str;
use std::{cell::Cell, path::PathBuf};
use crate::error::{CompilerResult, CompilerError};
 
/// Source file information
#[derive(Debug)]
pub struct Source {
    /// Input file path
    pub file_path: PathBuf,
    /// Source file string
    pub source:String,
    /// Starting byte location of each line
    pub line_starts:Vec<u32>,
    /// Tokens comprising source file
    pub tokens: Vec<Token>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenType {
    Id,
    IntConstant,
    // Keywords
    Int,
    Return,
    Void,
    // Symbols
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    SemiColon,
}

impl std::fmt::Display for TokenType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string = match self {
            TokenType::Id => "<identifier>",
            TokenType::IntConstant => "<int>",
            TokenType::Int => "int",
            TokenType::Return => "return",
            TokenType::Void => "void",
            TokenType::LeftParen => "(",
            TokenType::RightParen => ")",
            TokenType::LeftBrace => "{",
            TokenType::RightBrace => "}",
            TokenType::SemiColon => ";",
        };
        write!(f, "{}", string)
    }
}

/// A token in the source file
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// The type of the token
    pub token_type: TokenType,
    /// The length in bytes of the token
    pub len: u16,
    /// The byte location of the token in the source file
    pub position: u32,
}

impl Source {
    /// Process the input source file, tokenizing it
    pub fn tokenize(file_path: PathBuf) -> CompilerResult<Source> {
        let source = std::fs::read_to_string(&file_path).unwrap();
        
        // TODO: Preallocated sizes are just guesses, could be optimized
        let tokens:Vec<Token> = Vec::with_capacity(source.len() / 8);
        let mut line_starts:Vec<u32> = Vec::with_capacity(source.len() / 20);
        line_starts.push(0);

        let mut source = Source {
            file_path,
            source,
            tokens,
            line_starts,
        };

        let chars = source.source.as_bytes();
        let pos: Cell<usize> = Cell::new(0);
        let consume = || {
            pos.set(pos.get() + 1)
        };
        let peek = |offset: usize| -> Option<u8> { chars.get(pos.get() + offset).cloned() };

        let mut add_token = |pos: usize, len: usize, token_type: TokenType| {
            let token = Token {
                token_type,
                len: len as u16,
                position: pos as u32,
            };
            source.tokens.push(token);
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
                        "void" => {
                            add_token(start, end - start, TokenType::Void);
                        }
                        "return" => {
                            add_token(start, end - start, TokenType::Return);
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
                    // Check for alphanumeric after, which would make this an invalid identifier
                    if peek(0).is_some_and(|c| c.is_ascii_alphabetic()) {
                        let mut len:usize = 1;
                        while peek(len).is_some_and(|c| c.is_ascii_alphanumeric()) {
                            len+=1;
                        }
                        return Err(
                            source.lexer_error(start, (pos.get() - start) + len, "Invalid identifier".to_string())
                        );
                    }
                    let end = pos.get();
                    add_token(start, end - start, TokenType::IntConstant)
                }
                // Newline
                b'\n' => {
                    consume();
                    // Record line start position
                    source.line_starts.push(pos.get() as u32);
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
                _ => {
                    // Unsupported character
                    return Err(
                        source.lexer_error(pos.get(), 1, "Invalid character".to_string())
                    );
                }
            }
        }

        Ok(source)
    }

    /// Report a lexing error in the source file
    pub fn lexer_error(&self, start:usize, len:usize, reason: String) -> CompilerError {
        let (start_line, start_col) = self.line_col_for_pos(start);

        let message = format!("ERROR: {}", reason);
        let location = format!("{}:{}:{}", self.file_path.display(), start_line + 1, start_col + 1);
        let line_str = self.line_str(start_line);
        let underline_gap = " ".repeat(start_col); 
        let underline = "~".repeat(len);

        let diagnostic = format!("\n{}\n{}\n{}\n{}{}\n", message, location, line_str, underline_gap, underline);
        CompilerError {
            diagnostic,
        }
    }

    pub fn parse_error(&self, token: Token, reason: String) -> CompilerError {
        let (start_line, start_col) = self.line_col_for_pos(token.position as usize);

        let message = format!("ERROR: {}", reason);
        let location = format!("{}:{}:{}", self.file_path.display(), start_line + 1, start_col + 1);
        let line_str = self.line_str(start_line);
        let underline_gap = " ".repeat(start_col); 
        let underline = "~".repeat(token.len as usize);

        let diagnostic = format!("\n{}\n{}\n{}\n{}{}\n", message, location, line_str, underline_gap, underline);
        CompilerError {
            diagnostic,
        }
    }

    pub fn general_error(&self, reason: String) -> CompilerError {
        let diagnostic = format!("ERROR: {}", reason);
        CompilerError {
            diagnostic,
        }
    }

    /// Get the corresponding line and column for a position
    fn line_col_for_pos(&self, pos:usize)-> (usize, usize) {
        // NOTE: This could be a binary search 
        let mut line:usize = 0;
        for l in self.line_starts.iter().enumerate().rev() {
            if (*l.1 as usize) <= pos {
                line = l.0;
                break;
            }
        }
        (line, pos-self.line_starts[line] as usize)
    }

    /// Get the corresponding string for a line
    fn line_str(&self, line:usize) -> &str {
        let start = self.line_starts[line] as usize;
        let end = if self.line_starts.len() <= line {
            self.line_starts[line + 1] as usize
        } else {
            // Find end of line or end of file
            match self.source[start..].find('\n') {
                Some(p) => start + p,
                None => self.source.len() 
            }
        };
        
        // Source is utf-8
        // Line starts do not cross utf-8 character boundaries
        unsafe {
            str::from_utf8_unchecked(&self.source.as_bytes()[start..end])
        }
    }

    pub fn token_string(&self, token: Token) -> &str {
        let start = token.position as usize;
        let end = (token.position + (token.len as u32)) as usize;
        // Source is utf-8
        // We are assuming the token has not been altered since generated by the lexer
        unsafe {
            str::from_utf8_unchecked(&self.source.as_bytes()[start..end])
        }
    }

}

