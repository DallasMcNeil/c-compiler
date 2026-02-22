use crate::parser::ast;
use crate::semantic_analysis::symbols;
use crate::semantic_analysis::types::Type;

#[derive(Debug, PartialEq)]
pub struct Program {
    pub fns: Vec<FnDef>,
    pub vars: Vec<StaticVariable>,
}

#[derive(Debug, PartialEq)]
pub struct StaticVariable {
    pub id: String,
    pub global: bool,
    pub ty: Type,
    pub init: symbols::StaticInit,   
}

#[derive(Debug, PartialEq)]
pub struct FnDef {
    pub id: String,
    pub global: bool,
    pub params: Vec<String>,
    pub instructions: Vec<Instruction>,
}


#[derive(Debug, PartialEq)]
pub enum Instruction {
    Unary(UnaryOp, Value, Value),
    Binary(BinaryOp, Value, Value, Value),
    Return(Value),
    Copy(Value, Value),
    Jump(String),
    JumpIfZero(Value, String),
    JumpIfNotZero(Value, String),
    Label(String),
    FnCall(String, Vec<Value>, Value),
    SignExtend(Value, Value),
    Truncate(Value, Value),
    ZeroExtend(Value, Value),
    DoubleToInt(Value, Value),
    DoubleToUInt(Value, Value),
    IntToDouble(Value, Value),
    UIntToDouble(Value, Value),
    Load(Value, Value),
    Store(Value, Value),
    GetAddress(Value, Value),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UnaryOp {
    Complement,
    Negate,
    Not,
}

impl From<ast::UnaryOp> for UnaryOp {
    fn from(value: ast::UnaryOp) -> Self {
        match value {
            ast::UnaryOp::Complement => UnaryOp::Complement,
            ast::UnaryOp::Negate => UnaryOp::Negate,
            ast::UnaryOp::Not => UnaryOp::Not,
            v => panic!("'{v:?}' is not a TACKY unary op"),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    ShiftLeft,
    ShiftRight,
    BitAnd,
    BitOr,
    Xor,
    Equal,
    NotEqual,
    LessThan,
    MoreThan,
    LessOrEqual,
    MoreOrEqual,
}

impl From<ast::AssignmentOp> for BinaryOp {
    fn from(value: ast::AssignmentOp) -> Self {
        match value {
            ast::AssignmentOp::Add => BinaryOp::Add,
            ast::AssignmentOp::Subtract => BinaryOp::Subtract,
            ast::AssignmentOp::Divide => BinaryOp::Divide,
            ast::AssignmentOp::Multiply => BinaryOp::Multiply,
            ast::AssignmentOp::Remainder => BinaryOp::Remainder,
            ast::AssignmentOp::ShiftLeft => BinaryOp::ShiftLeft,
            ast::AssignmentOp::ShiftRight => BinaryOp::ShiftRight,
            ast::AssignmentOp::BitAnd => BinaryOp::BitAnd,
            ast::AssignmentOp::BitOr => BinaryOp::BitOr,
            ast::AssignmentOp::Xor => BinaryOp::Xor,
            a => panic!("{a:?} is not a TACKY binary op"),
        }
    }
}

impl From<ast::BinaryOp> for BinaryOp {
    fn from(value: ast::BinaryOp) -> Self {
        match value {
            ast::BinaryOp::Add => BinaryOp::Add,
            ast::BinaryOp::Subtract => BinaryOp::Subtract,
            ast::BinaryOp::Divide => BinaryOp::Divide,
            ast::BinaryOp::Multiply => BinaryOp::Multiply,
            ast::BinaryOp::Remainder => BinaryOp::Remainder,
            ast::BinaryOp::ShiftLeft => BinaryOp::ShiftLeft,
            ast::BinaryOp::ShiftRight => BinaryOp::ShiftRight,
            ast::BinaryOp::BitAnd => BinaryOp::BitAnd,
            ast::BinaryOp::BitOr => BinaryOp::BitOr,
            ast::BinaryOp::Xor => BinaryOp::Xor,
            ast::BinaryOp::Equal => BinaryOp::Equal,
            ast::BinaryOp::NotEqual => BinaryOp::NotEqual,
            ast::BinaryOp::LessThan => BinaryOp::LessThan,
            ast::BinaryOp::MoreThan => BinaryOp::MoreThan,
            ast::BinaryOp::LessOrEqual => BinaryOp::LessOrEqual,
            ast::BinaryOp::MoreOrEqual => BinaryOp::MoreOrEqual,
            a => panic!("{a:?} is not a TACKY binary op"),
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
pub enum Value {
    Constant(ast::Const),
    Var(String),
}
