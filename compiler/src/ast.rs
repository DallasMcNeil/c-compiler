use std::collections::HashMap;

use crate::tokens;

#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub fns: Vec<FnDef>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FnDef {
    pub id: String,
    pub body: Block,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub items: Vec<BlockItem>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BlockItem {
    Stmt(Stmt),
    Declaration(Declaration),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stmt {
    Compound(Block),
    Return(Box<Expr>),
    Expr(Box<Expr>),
    If(Box<Expr>, Box<Stmt>, Option<Box<Stmt>>),
    Break(String),
    Continue(String),
    While(Box<Expr>, Box<Stmt>, String),
    DoWhile(Box<Stmt>, Box<Expr>, String),
    For(
        ForInit,
        Option<Box<Expr>>,
        Option<Box<Expr>>,
        Box<Stmt>,
        String,
    ),
    LabelledStmt(String, Box<Stmt>),
    Goto(String),
    Switch(Box<Expr>, Box<Stmt>, String, HashMap<Option<i32>, String>),
    CaseLabel(String, i32, Box<Stmt>), 
    DefaultLabel(String, Box<Stmt>), 
    Null,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ForInit {
    Declaration(Declaration),
    Expression(Option<Box<Expr>>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    pub expr: Option<Box<Expr>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Expr {
    Constant(i32),
    Var(String),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    Assignment(AssignmentOp, Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UnaryOp {
    IncrementPre,
    IncrementPost,
    DecrementPre,
    DecrementPost,
    Complement,
    Negate,
    Not,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    BitAnd,
    BitOr,
    Xor,
    ShiftLeft,
    ShiftRight,
    Equal,
    NotEqual,
    LessThan,
    MoreThan,
    LessOrEqual,
    MoreOrEqual,
    And,
    Or,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum AssignmentOp {
    Copy,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    BitAnd,
    BitOr,
    Xor,
    ShiftLeft,
    ShiftRight,
}
