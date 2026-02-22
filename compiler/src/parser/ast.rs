use std::collections::HashMap;

use crate::semantic_analysis::types::{FnType, Type};

#[derive(Debug, PartialEq)]
pub struct Program {
    pub decls: Vec<Declaration>,
}

#[derive(Debug, PartialEq)]
pub struct Block {
    pub items: Vec<BlockItem>,
}

#[derive(Debug, PartialEq)]
pub enum BlockItem {
    Stmt(Stmt),
    Declaration(Declaration),
}

#[derive(Debug, PartialEq)]
pub enum Stmt {
    Compound(Block),
    Return(Expr),
    Expr(Expr),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    Break(String),
    Continue(String),
    While(Expr, Box<Stmt>, String),
    DoWhile(Box<Stmt>, Expr, String),
    For(
        ForInit,
        Option<Expr>,
        Option<Expr>,
        Box<Stmt>,
        String,
    ),
    Label(String, Box<Stmt>),
    Goto(String),
    Switch(Expr, Box<Stmt>, String, HashMap<Option<SwitchConst>, String>),
    CaseLabel(String, Expr, Box<Stmt>),
    DefaultLabel(String, Box<Stmt>),
    Null,
}

#[derive(Debug, PartialEq)]
pub enum ForInit {
    Declaration(VariableDeclaration),
    Expression(Option<Expr>),
}

#[derive(Debug, PartialEq)]
pub enum Declaration {
    Fn(FnDeclaration),
    Var(VariableDeclaration),
}

#[derive(Debug, PartialEq)]
pub struct FnDeclaration {
    pub id: String,
    pub params: Vec<String>,
    pub body: Option<Block>,
    pub storage: Option<StorageClass>,
    pub ty: FnType,
}

#[derive(Debug, PartialEq)]
pub struct VariableDeclaration {
    pub name: String,
    pub expr: Option<Expr>,
    pub ty: Type,
    pub storage: Option<StorageClass>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct Expr {
    pub expr: ExprNode,
    pub ty: Option<Type>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum ExprNode {
    Constant(Const),
    Var(String),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    Assignment(AssignmentOp, Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    FunctionCall(String, Vec<Expr>),
    Cast(Type, Box<Expr>),
    Dereference(Box<Expr>),
    AddrOf(Box<Expr>),
}

impl Expr {
    pub fn new_ty(node:ExprNode, ty: Type) -> Expr {
        Expr { expr: node, ty: Some(ty) }
    }

    pub fn new(node:ExprNode) -> Expr {
        Expr { expr: node, ty: None }
    }

    pub fn is_lvalue(&self) -> bool {
        matches!(self.expr, ExprNode::Dereference(_) | ExprNode::Var(_))
    }

    pub fn is_null_ptr_const(&self) -> bool {
        if let ExprNode::Constant(c) = &self.expr {
            matches!(c, Const::Int(0) | Const::UInt(0) | Const::Long(0) | Const::ULong(0))
        } else {
            false
        }
    }


}

/// Constant value
#[derive(Debug, PartialEq, Clone)]
pub enum Const {
    Int(i32),
    UInt(u32),
    Long(i64),
    ULong(u64),
    Double(f64),
}

impl Const {
    pub fn is_zero(&self) -> bool {
        matches!(self, Self::Int(0) | Self::UInt(0) | Self::Long(0) | Self::ULong(0))
    }
}

/// Constant used for switch statement case
///
/// Required as some Const values (like Double)
/// are invalid labels and f64 can't be hashed
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
pub enum SwitchConst {
    Int(i32),
    UInt(u32),
    Long(i64),
    ULong(u64),
}

impl From<Const> for SwitchConst {
    fn from(value: Const) -> Self {
        match value {
            Const::Int(v) => Self::Int(v),
            Const::UInt(v) => Self::UInt(v),
            Const::Long(v) => Self::Long(v),
            Const::ULong(v) => Self::ULong(v),
            Const::Double(_) => unreachable!("Double can't be used for switch const")
        }
    }
}

impl From<SwitchConst> for Const {
    fn from(value: SwitchConst) -> Self {
        match value {
            SwitchConst::Int(v) => Self::Int(v),
            SwitchConst::UInt(v) => Self::UInt(v),
            SwitchConst::Long(v) => Self::Long(v),
            SwitchConst::ULong(v) => Self::ULong(v),
        }
    }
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

impl From<AssignmentOp> for BinaryOp {
    fn from(value: AssignmentOp) -> Self {
        match value {
            AssignmentOp::Copy => unreachable!("No binary op for copy assignment"),
            AssignmentOp::Add => BinaryOp::Add,
            AssignmentOp::Subtract => BinaryOp::Subtract,
            AssignmentOp::Multiply => BinaryOp::Multiply,
            AssignmentOp::Divide => BinaryOp::Divide,
            AssignmentOp::Remainder => BinaryOp::Remainder,
            AssignmentOp::BitAnd => BinaryOp::BitAnd,
            AssignmentOp::BitOr => BinaryOp::BitOr,
            AssignmentOp::Xor => BinaryOp::Xor,
            AssignmentOp::ShiftLeft => BinaryOp::ShiftLeft,
            AssignmentOp::ShiftRight => BinaryOp::ShiftRight,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum StorageClass {
    Static,
    Extern,
}