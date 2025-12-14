use crate::ast;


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
    Tilde,
    Hyphen,
    TwoHyphen,
    Plus,
    Asterisk,
    ForwardSlash,
    Percent,
    Caret,
    Ampersand,
    TwoAmpersand,
    Pipe,
    TwoPipe,
    LeftAngle,
    TwoLeftAngle,
    RightAngle,
    TwoRightAngle,
}

impl TokenType {
    /// Precedence of a token type, used in parsing
    pub fn precedence(&self) -> u32 {
        // https://en.cppreference.com/w/c/language/operator_precedence.html
        match self {
            TokenType::Asterisk => 50,
            TokenType::ForwardSlash => 50,
            TokenType::Percent => 50,
            TokenType::Plus => 45,
            TokenType::Hyphen => 45,
            TokenType::TwoLeftAngle => 40,
            TokenType::TwoRightAngle => 40,
            TokenType::Ampersand => 30,
            TokenType::Caret => 25,
            TokenType::Pipe => 20,
            _ => 0,
        }
    }
}

impl std::fmt::Display for TokenType {
    /// Display a token type as a string for diagnostics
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
            TokenType::Tilde => "~",
            TokenType::Hyphen => "-",
            TokenType::TwoHyphen => "--",
            TokenType::Plus => "+",
            TokenType::Asterisk => "*",
            TokenType::ForwardSlash => "/",
            TokenType::Percent => "%",
            TokenType::Caret => "^",
            TokenType::LeftAngle => "<",
            TokenType::TwoLeftAngle => "<<",
            TokenType::RightAngle => ">",
            TokenType::TwoRightAngle => ">>",
            TokenType::Ampersand => "&",
            TokenType::TwoAmpersand => "&&",
            TokenType::Pipe => "|",
            TokenType::TwoPipe => "||",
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
