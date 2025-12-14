use crate::ast;

#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub fns: Vec<FnDef>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FnDef {
    pub id: String,
    pub instructions: Vec<Instruction>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Instruction {
    Unary(UnaryOp, Value, Value),
    Binary(BinaryOp, Value, Value, Value),
    Return(Value),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UnaryOp {
    Complement,
    Negate,
}

impl From<ast::UnaryOp> for UnaryOp {
    fn from(value: ast::UnaryOp) -> Self {
        match value {
            ast::UnaryOp::Complement => UnaryOp::Complement,
            ast::UnaryOp::Negate => UnaryOp::Negate,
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
    And,
    Or,
    Xor,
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
            ast::BinaryOp::And => BinaryOp::And,
            ast::BinaryOp::Or => BinaryOp::Or,
            ast::BinaryOp::Xor => BinaryOp::Xor,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Value {
    Constant(i32),
    Var(String),
}
