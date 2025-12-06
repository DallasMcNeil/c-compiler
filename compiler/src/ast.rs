use crate::lexer::Token;

#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub fns: Vec<FnDef>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FnDef {
    pub id: Token,
    pub body: Stmt,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stmt {
    Return(Expr)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Expr {
    Constant(i32)
}