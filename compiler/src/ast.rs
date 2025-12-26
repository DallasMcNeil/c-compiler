use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub decls: Vec<Declaration>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FnDeclaration {
    pub id: String,
    pub params: Vec<String>,
    pub body: Option<Block>,
    pub storage: Option<StorageClass>,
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
    Label(String, Box<Stmt>),
    Goto(String),
    Switch(Box<Expr>, Box<Stmt>, String, HashMap<Option<i32>, String>),
    CaseLabel(String, i32, Box<Stmt>),
    DefaultLabel(String, Box<Stmt>),
    Null,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ForInit {
    Declaration(VariableDeclaration),
    Expression(Option<Box<Expr>>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Declaration {
    Fn(FnDeclaration),
    Var(VariableDeclaration),
}

#[derive(Debug, PartialEq, Eq)]
pub struct VariableDeclaration {
    pub name: String,
    pub expr: Option<Box<Expr>>,
    pub storage: Option<StorageClass>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Expr {
    Constant(i32),
    Var(String),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    Assignment(AssignmentOp, Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    FunctionCall(String, Vec<Box<Expr>>),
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

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum StorageClass {
    Static,
    Extern,
}
