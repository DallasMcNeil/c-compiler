use crate::parser::ast;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenType {
    Id,
    IntConstant,
    UnsignedIntConstant,
    LongConstant,
    UnsignedLongConstant,
    DoubleConstant,
    // Keywords
    Int,
    Long,
    Signed,
    Unsigned,
    Double,
    Return,
    Void,
    If,
    Else,
    While,
    For,
    Do,
    Break,
    Continue,
    Goto,
    Case,
    Switch,
    Default,
    Static,
    Extern,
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
    Bang,
    Equal,
    TwoEqual,
    BangEqual,
    LeftAngleEqual,
    RightAngleEqual,
    TwoPlus,
    PlusEqual,
    HyphenEqual,
    AsteriskEqual,
    ForwardSlashEqual,
    PercentEqual,
    AmpersandEqual,
    PipeEqual,
    CaretEqual,
    TwoLeftAngleEqual,
    TwoRightAngleEqual,
    Colon,
    QuestionMark,
    Comma,
}

// Precedence of ++ and -- is different depending on prefix or postfix
// We want to manually specify PREFIX values here
pub const PREFIX_INCREMENT_PRECEDENCE: u32 = 55;
pub const PREFIX_DECREMENT_PRECEDENCE: u32 = 55;
pub const UNARY_PRECEDENCE: u32 = 55;

impl TokenType {
    /// Precedence of a token type, used in parsing
    pub fn precedence(&self) -> u32 {
        // https://en.cppreference.com/w/c/language/operator_precedence.html
        match self {
            TokenType::LeftParen => 65,
            TokenType::TwoPlus => 60,   // Postfix
            TokenType::TwoHyphen => 60, // Postfix
            TokenType::Asterisk => 50,
            TokenType::ForwardSlash => 50,
            TokenType::Percent => 50,
            TokenType::Plus => 45,
            TokenType::Hyphen => 45,
            TokenType::TwoLeftAngle => 40,
            TokenType::TwoRightAngle => 40,
            TokenType::LeftAngle => 35,
            TokenType::RightAngle => 35,
            TokenType::LeftAngleEqual => 35,
            TokenType::RightAngleEqual => 35,
            TokenType::TwoEqual => 30,
            TokenType::BangEqual => 30,
            TokenType::Ampersand => 25,
            TokenType::Caret => 20,
            TokenType::Pipe => 15,
            TokenType::TwoAmpersand => 10,
            TokenType::TwoPipe => 5,
            TokenType::QuestionMark => 3,
            TokenType::Colon => 3,
            TokenType::Equal => 1,
            TokenType::PlusEqual => 1,
            TokenType::HyphenEqual => 1,
            TokenType::AsteriskEqual => 1,
            TokenType::ForwardSlashEqual => 1,
            TokenType::PercentEqual => 1,
            TokenType::AmpersandEqual => 1,
            TokenType::PipeEqual => 1,
            TokenType::CaretEqual => 1,
            TokenType::TwoLeftAngleEqual => 1,
            TokenType::TwoRightAngleEqual => 1,
            _ => 0,
        }
    }

    pub fn ast_binary_op(&self) -> Option<ast::BinaryOp> {
        Some(match self {
            TokenType::Asterisk => ast::BinaryOp::Multiply,
            TokenType::ForwardSlash => ast::BinaryOp::Divide,
            TokenType::Percent => ast::BinaryOp::Remainder,
            TokenType::Plus => ast::BinaryOp::Add,
            TokenType::Hyphen => ast::BinaryOp::Subtract,
            TokenType::TwoLeftAngle => ast::BinaryOp::ShiftLeft,
            TokenType::TwoRightAngle => ast::BinaryOp::ShiftRight,
            TokenType::LeftAngle => ast::BinaryOp::LessThan,
            TokenType::RightAngle => ast::BinaryOp::MoreThan,
            TokenType::LeftAngleEqual => ast::BinaryOp::LessOrEqual,
            TokenType::RightAngleEqual => ast::BinaryOp::MoreOrEqual,
            TokenType::TwoEqual => ast::BinaryOp::Equal,
            TokenType::BangEqual => ast::BinaryOp::NotEqual,
            TokenType::Ampersand => ast::BinaryOp::BitAnd,
            TokenType::Caret => ast::BinaryOp::Xor,
            TokenType::Pipe => ast::BinaryOp::BitOr,
            TokenType::TwoAmpersand => ast::BinaryOp::And,
            TokenType::TwoPipe => ast::BinaryOp::Or,
            _ => return None,
        })
    }

    pub fn ast_unary_op(&self) -> Option<ast::UnaryOp> {
        Some(match self {
            TokenType::TwoHyphen => ast::UnaryOp::DecrementPre,
            TokenType::TwoPlus => ast::UnaryOp::IncrementPre,
            TokenType::Hyphen => ast::UnaryOp::Negate,
            TokenType::Tilde => ast::UnaryOp::Complement,
            TokenType::Bang => ast::UnaryOp::Not,
            _ => return None,
        })
    }

    pub fn ast_assignment_op(&self) -> Option<ast::AssignmentOp> {
        Some(match self {
            TokenType::Equal => ast::AssignmentOp::Copy,
            TokenType::PlusEqual => ast::AssignmentOp::Add,
            TokenType::HyphenEqual => ast::AssignmentOp::Subtract,
            TokenType::AsteriskEqual => ast::AssignmentOp::Multiply,
            TokenType::ForwardSlashEqual => ast::AssignmentOp::Divide,
            TokenType::PercentEqual => ast::AssignmentOp::Remainder,
            TokenType::AmpersandEqual => ast::AssignmentOp::BitAnd,
            TokenType::PipeEqual => ast::AssignmentOp::BitOr,
            TokenType::CaretEqual => ast::AssignmentOp::Xor,
            TokenType::TwoLeftAngleEqual => ast::AssignmentOp::ShiftLeft,
            TokenType::TwoRightAngleEqual => ast::AssignmentOp::ShiftRight,
            _ => return None,
        })
    }
}

impl std::fmt::Display for TokenType {
    /// Display a token type as a string for diagnostics
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string = match self {
            TokenType::Id => "<identifier>",
            TokenType::IntConstant => "<int>",
            TokenType::LongConstant => "<long>",
            TokenType::UnsignedIntConstant => "<unsigned int>",
            TokenType::UnsignedLongConstant => "<unsigned long>",
            TokenType::DoubleConstant => "<double>",
            TokenType::Int => "int",
            TokenType::Long => "long",
            TokenType::Signed => "unsigned",
            TokenType::Unsigned => "signed",
            TokenType::Double => "double",
            TokenType::Return => "return",
            TokenType::Void => "void",
            TokenType::If => "if",
            TokenType::Else => "else",
            TokenType::While => "while",
            TokenType::For => "for",
            TokenType::Do => "do",
            TokenType::Continue => "continue",
            TokenType::Break => "break",
            TokenType::Goto => "goto",
            TokenType::Switch => "switch",
            TokenType::Case => "case",
            TokenType::Default => "default",
            TokenType::Static => "static",
            TokenType::Extern => "extern",
            TokenType::LeftParen => "(",
            TokenType::RightParen => ")",
            TokenType::LeftBrace => "{",
            TokenType::RightBrace => "}",
            TokenType::SemiColon => ";",
            TokenType::Tilde => "~",
            TokenType::Hyphen => "-",
            TokenType::TwoHyphen => "--",
            TokenType::Plus => "+",
            TokenType::TwoPlus => "++",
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
            TokenType::Bang => "!",
            TokenType::Equal => "=",
            TokenType::TwoEqual => "==",
            TokenType::BangEqual => "!=",
            TokenType::LeftAngleEqual => "<=",
            TokenType::RightAngleEqual => ">=",
            TokenType::PlusEqual => "+=",
            TokenType::HyphenEqual => "-=",
            TokenType::AsteriskEqual => "*=",
            TokenType::ForwardSlashEqual => "/=",
            TokenType::PercentEqual => "%=",
            TokenType::AmpersandEqual => "&=",
            TokenType::PipeEqual => "|=",
            TokenType::CaretEqual => "^=",
            TokenType::TwoLeftAngleEqual => "<<=",
            TokenType::TwoRightAngleEqual => ">>=",
            TokenType::Colon => ":",
            TokenType::QuestionMark => "?",
            TokenType::Comma => ",",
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
