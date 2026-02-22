use std::collections::HashMap;

use super::ast;
use crate::context::Context;
use crate::error::{CompilerError, CompilerResult};
use crate::semantic_analysis::types;
use crate::tokenizer::tokens::{
    Token, TokenType, UNARY_PRECEDENCE,
};

pub fn parse(context: &Context, tokens: &[Token]) -> ast::Program {
    let mut state = ParserState {
        context,
        tokens,
        current_token: 0,
    };
    state.parse_program()
}

struct ParserState<'a> {
    context: &'a Context,
    tokens: &'a [Token],
    current_token: usize,
}

enum AbstractDeclarator {
    Base,
    Pointer(Box<AbstractDeclarator>)
}


enum Declarator {
    Ident(String),
    PointerDeclarator(Box<Declarator>),
    FnDeclarator(Vec<Param>, Box<Declarator>),
}

struct Param {
    ty: types::Type,
    declarator: Declarator,
}

impl<'a> ParserState<'a> {
    fn peek_token(&self, offset: usize) -> Option<Token> {
        if (self.current_token + offset) >= self.tokens.len() {
            return None;
        }
        let token = self.tokens[self.current_token + offset];
        Some(token)
    }

    fn check_token(&self, offset: usize, token_type: TokenType) -> bool {
        if (self.current_token + offset) >= self.tokens.len() {
            return false;
        }
        let token = self.tokens[self.current_token + offset];
        token.token_type == token_type
    }

    fn take_token(&mut self) -> Option<Token> {
        if self.current_token >= self.tokens.len() {
            return None;
        }
        let token = self.tokens[self.current_token];
        self.current_token += 1;
        Some(token)
    }

    fn expect_token(&mut self, token_type: TokenType) -> CompilerResult<Token> {
        let actual = self.take_token().ok_or_else(|| {
            CompilerError::new_message(format!("Expected '{}' but found EOF", token_type))
        })?;
        if actual.token_type != token_type {
            return Err(CompilerError::new_diagnostic(
                format!(
                    "Expected '{}' but found '{}'",
                    token_type, actual.token_type
                ),
                actual,
            ));
        }
        Ok(actual)
    }

    fn peek_any(&mut self, offset: usize) -> CompilerResult<Token> {
        self.peek_token(offset)
            .ok_or_else(|| CompilerError::new_message("Unexpected EOF".to_string()))
    }

    // Each function expects to be able to parse it's string of tokens
    // e.g if parse_stmt is called, a stmt should be there ready to parse
    // the calling function must check that it can be parsed and call the
    // right function.

    fn parse_program(&mut self) -> ast::Program {
        let mut decls: Vec<ast::Declaration> = vec![];
        while self.peek_token(0).is_some() {
            match self.parse_declaration() {
                Ok(Some(d)) => decls.push(d),
                Ok(None) => {
                    self.context.report_error_message(
                        "Only declarations allowed at file scope".to_string(),
                    );
                    break;
                }
                Err(e) => self.context.report_error(e),
            };
        }

        ast::Program { decls }
    }

    fn parse_declarator(&mut self) -> CompilerResult<Declarator> {
        if self.check_token(0, TokenType::Asterisk) {
            self.take_token();
            let decl = self.parse_declarator()?;
            Ok(Declarator::PointerDeclarator(Box::new(decl)))
        } else {
            self.parse_direct_declarator()
        }
    }

    fn parse_simple_declarator(&mut self) -> CompilerResult<Declarator>{
        if self.check_token(0, TokenType::LeftParen) {
            self.take_token();
            let decl = self.parse_declarator()?;
            self.expect_token(TokenType::RightParen)?;
            Ok(decl)
        } else if self.check_token(0, TokenType::Id) {
            Ok(Declarator::Ident(self.context.token_string(self.take_token().unwrap()).to_string()))
        } else {
            // Unexpected?
            todo!()
        }
    }

    fn parse_direct_declarator(&mut self) -> CompilerResult<Declarator> {
        let decl = self.parse_simple_declarator()?;
        if self.check_token(0,TokenType::LeftParen) {
            let params = self.parse_param_list()?;
            Ok(Declarator::FnDeclarator(params, Box::new(decl)))
        } else {
            Ok(decl)
        }
    }

    fn parse_param_list(&mut self) -> CompilerResult<Vec<Param>> {
        self.expect_token(TokenType::LeftParen)?;
        let mut params:Vec<Param> = vec![];
        if self.check_token(0, TokenType::Void) {
            self.take_token();
        } else {
            loop {
                let ty = self.parse_type_and_storage(false)?;
                if ty.is_none() {
                    return Err(CompilerError::new_message(
                        "Expected type for parameter".to_string(),
                    ));
                }
                let declarator = self.parse_declarator()?;
                params.push(Param {
                    ty: ty.unwrap().0,
                    declarator,
                });
                if self.check_token(0, TokenType::Comma) {
                    self.take_token();
                } else {
                    break;
                }
            }
        }
        self.expect_token(TokenType::RightParen)?;
        Ok(params)
    }

    fn process_declarator(&mut self, declarator:Declarator, base_type: types::Type) -> CompilerResult<(String, types::Type, Vec<String>)> {
        match declarator {
            Declarator::Ident(i) => Ok((i, base_type, vec![])),
            Declarator::PointerDeclarator(d) => {
                let derived_type = types::Type::Pointer(Box::new(base_type));
                self.process_declarator(*d, derived_type)
            }
            Declarator::FnDeclarator(params, d) => {
                if let Declarator::Ident(name) = *d {
                    let mut param_names = vec![];
                    let mut param_ty = vec![];
                    for p in params {
                        let p = self.process_declarator(p.declarator, p.ty)?;
                        if matches!(p.1, types::Type::Fn(_)) {
                            return Err(CompilerError::new_message("Function pointers as parameters are not supported".to_string()));
                        }
                        param_names.push(p.0);
                        param_ty.push(p.1);
                    }
                    let derived_type = types::Type::Fn(Box::new(types::FnType {
                        params: param_ty,
                        ret: base_type,    
                    }));
                    return Ok((name, derived_type, param_names));
                } else {
                    return Err(CompilerError::new_message("Can't apply additional type derivations to a function type".to_string()));
                }
            }
        }
    }

    fn parse_declaration(&mut self) -> CompilerResult<Option<ast::Declaration>> {
        let (ty, storage) = match self.parse_type_and_storage(true)? {
            Some(t) => t,
            None => return Ok(None),
        };
        let declarator = self.parse_declarator()?;
        let (name, decl, params) = self.process_declarator(declarator, ty)?;
        if let types::Type::Fn(f) = decl {
            // Function declaration
            let mut body = None;
            if self.check_token(0, TokenType::LeftBrace) {
                body = Some(self.parse_block()?);
            } else {
                self.expect_token(TokenType::SemiColon)?;
            }
            Ok(Some(ast::Declaration::Fn(ast::FnDeclaration {
                id: name,
                params,
                body,
                storage,
                ty: *f,
            })))
         } else if self.check_token(0, TokenType::Equal) {
            self.take_token();
            let expr = self.parse_expr(0)?;
            self.expect_token(TokenType::SemiColon)?;
            Ok(Some(ast::Declaration::Var(ast::VariableDeclaration {
                name,
                expr: Some(expr),
                storage,
                ty: decl
            })))
        } else {
            self.expect_token(TokenType::SemiColon)?;
            Ok(Some(ast::Declaration::Var(ast::VariableDeclaration {
                name,
                expr: None,
                storage,
                ty: decl,
            })))
        }
    }

    fn parse_type_and_storage(
        &mut self,
        storage_allowed: bool,
    ) -> CompilerResult<Option<(types::Type, Option<ast::StorageClass>)>> {
        let mut types = vec![];
        let mut storage = vec![];
        loop {
            let token = self.peek_any(0)?;
            match token.token_type {
                TokenType::Static => {
                    self.take_token();
                    storage.push(token)
                },
                TokenType::Extern => {
                    self.take_token();
                    storage.push(token)
                },
                TokenType::Int | TokenType::Long | TokenType::Signed | TokenType::Unsigned | TokenType::Double => {
                    self.take_token();
                    types.push(token.token_type)
                }
                _ => {
                    break;
                },
            }
        }

        if types.is_empty() && storage.is_empty() {
            return Ok(None);
        }
        let ty = self.parse_type(&types)?;

        if storage.is_empty() {
            Ok(Some((ty, None)))
        } else if storage.len() > 1 {
            Err(CompilerError::new_message(
                "Cannot have more than one storage specifier".to_string(),
            ))
        } else {
            if !storage_allowed {
                return Err(CompilerError::new_message("Storage specifier not allowed".to_string()))
            }
            let st = match storage[0].token_type {
                TokenType::Extern => ast::StorageClass::Extern,
                TokenType::Static => ast::StorageClass::Static,
                _ => unreachable!(),
            };
            Ok(Some((ty, Some(st))))
        }
    }

    fn parse_type(&mut self, tokens: &[TokenType]) -> CompilerResult<types::Type> {
        if tokens == &[TokenType::Double] {
            return Ok(types::Type::Double);
        }
        let mut int = false;
        let mut long = false;
        let mut signed = false;
        let mut unsigned = false;
        for t in tokens {
            let flag = match t {
                TokenType::Int => &mut int,
                TokenType::Long => &mut long,
                TokenType::Signed => &mut signed,
                TokenType::Unsigned => &mut unsigned,
                _ => return Err(CompilerError::new_message(format!("Invalid type specifier with token '{}'", t))),
            };
            if *flag {
                return Err(CompilerError::new_message(format!("Duplicate token {} in type specifier", t)));
            }
            *flag = true;
        }

        if signed && unsigned {
            return Err(CompilerError::new_message("Type specifier cannot be signed and unsigned".to_string()));
        }
        match (int, long, unsigned, signed) {
            (_, true, false, _) => Ok(types::Type::Long), 
            (_, true, true, _) => Ok(types::Type::ULong), 
            (_, false, true, _) => Ok(types::Type::UInt), 
            (true, false, false, _) => Ok(types::Type::Int), 
            (false, false, false, true) => Ok(types::Type::Int), 
            _ => {
                Err(CompilerError::new_message(format!("Invalid type specifier with {:?}", tokens)))
            }
        }
    }

    fn parse_abstract_declarator(&mut self) -> CompilerResult<Option<AbstractDeclarator>> {
        if self.check_token(0, TokenType::Asterisk) {
            self.take_token();
            let decl = self.parse_abstract_declarator()?;
            if let Some(d) = decl {
                Ok(Some(AbstractDeclarator::Pointer(Box::new(d))))
            } else {
                Ok(Some(AbstractDeclarator::Pointer(Box::new(AbstractDeclarator::Base))))
            }
        } else if self.check_token(0, TokenType::LeftParen) {
            let decl = self.parse_direct_abstract_declarator()?;
            Ok(decl)
        } else {
            Ok(None)
        }
    }

    fn parse_direct_abstract_declarator(&mut self) -> CompilerResult<Option<AbstractDeclarator>> {
        self.expect_token(TokenType::LeftParen)?;
        let decl = self.parse_abstract_declarator()?;
        self.expect_token(TokenType::RightParen)?;
        Ok(decl)
    }

    fn process_abstract_declarator(&mut self, declarator:AbstractDeclarator, base_type: types::Type) -> CompilerResult<types::Type> {
        match declarator {
            AbstractDeclarator::Base => Ok(base_type),
            AbstractDeclarator::Pointer(d) => {
                let derived_type = types::Type::Pointer(Box::new(base_type));
                self.process_abstract_declarator(*d, derived_type)
            }
        }
    }

    fn parse_block(&mut self) -> CompilerResult<ast::Block> {
        self.expect_token(TokenType::LeftBrace)?;
        let mut items = vec![];
        while self.peek_any(0)?.token_type != TokenType::RightBrace {
            items.push(self.parse_block_item()?);
        }
        self.expect_token(TokenType::RightBrace)?;
        Ok(ast::Block { items })
    }

    fn parse_block_item(&mut self) -> CompilerResult<ast::BlockItem> {
        let declaration = self.parse_declaration()?;
        match declaration {
            None => {
                let stmt = self.parse_stmt()?;
                Ok(ast::BlockItem::Stmt(stmt))
            }
            Some(d) => Ok(ast::BlockItem::Declaration(d)),
        }
    }

    fn parse_stmt(&mut self) -> CompilerResult<ast::Stmt> {
        let token = self.peek_any(0)?;
        match token.token_type {
            TokenType::Return => {
                self.take_token();
                let expr = self.parse_expr(0)?;
                self.expect_token(TokenType::SemiColon)?;
                Ok(ast::Stmt::Return(expr))
            }
            TokenType::SemiColon => {
                self.take_token();
                Ok(ast::Stmt::Null)
            }
            TokenType::If => {
                self.take_token();
                self.expect_token(TokenType::LeftParen)?;
                let condition = self.parse_expr(0)?;
                self.expect_token(TokenType::RightParen)?;
                let then = Box::new(self.parse_stmt()?);
                let else_stmt = if self.peek_any(0)?.token_type == TokenType::Else {
                    self.take_token();
                    Some(Box::new(self.parse_stmt()?))
                } else {
                    None
                };
                Ok(ast::Stmt::If(condition, then, else_stmt))
            }
            TokenType::LeftBrace => {
                let block = self.parse_block()?;
                Ok(ast::Stmt::Compound(block))
            }
            TokenType::Break => {
                self.take_token();
                self.expect_token(TokenType::SemiColon)?;
                Ok(ast::Stmt::Break("UNASSIGNED".to_string()))
            }
            TokenType::Continue => {
                self.take_token();
                self.expect_token(TokenType::SemiColon)?;
                Ok(ast::Stmt::Continue("UNASSIGNED".to_string()))
            }
            TokenType::While => {
                self.take_token();
                self.expect_token(TokenType::LeftParen)?;
                let condition = self.parse_expr(0)?;
                self.expect_token(TokenType::RightParen)?;
                let block = Box::new(self.parse_stmt()?);
                Ok(ast::Stmt::While(condition, block, "UNASSIGNED".to_string()))
            }
            TokenType::Do => {
                self.take_token();
                let block = Box::new(self.parse_stmt()?);
                self.expect_token(TokenType::While)?;
                self.expect_token(TokenType::LeftParen)?;
                let condition = self.parse_expr(0)?;
                self.expect_token(TokenType::RightParen)?;
                self.expect_token(TokenType::SemiColon)?;
                Ok(ast::Stmt::DoWhile(
                    block,
                    condition,
                    "UNASSIGNED".to_string(),
                ))
            }
            TokenType::For => {
                self.take_token();
                self.expect_token(TokenType::LeftParen)?;
                let init = if self.peek_any(0)?.token_type == TokenType::SemiColon {
                    self.take_token();
                    ast::ForInit::Expression(None)
                } else {
                    let declaration = self.parse_declaration()?;
                    match declaration {
                        None => {
                            let expr = self.parse_expr(0)?;
                            self.expect_token(TokenType::SemiColon)?;
                            ast::ForInit::Expression(Some(expr))
                        }
                        Some(ast::Declaration::Fn(_)) => {
                            return Err(CompilerError::new_message(
                                "Cannot declare function in for loop init".to_string(),
                            ));
                        }
                        Some(ast::Declaration::Var(d)) => ast::ForInit::Declaration(d),
                    }
                };
                let condition = if self.peek_any(0)?.token_type == TokenType::SemiColon {
                    self.take_token();
                    None
                } else {
                    let expr = self.parse_expr(0)?;
                    self.expect_token(TokenType::SemiColon)?;
                    Some(expr)
                };
                let post = if self.peek_any(0)?.token_type == TokenType::RightParen {
                    None
                } else {
                    Some(self.parse_expr(0)?)
                };
                self.expect_token(TokenType::RightParen)?;
                let block = Box::new(self.parse_stmt()?);
                Ok(ast::Stmt::For(
                    init,
                    condition,
                    post,
                    block,
                    "UNASSIGNED".to_string(),
                ))
            }
            TokenType::Goto => {
                self.take_token();
                let id = self.expect_token(TokenType::Id)?;
                self.expect_token(TokenType::SemiColon)?;
                Ok(ast::Stmt::Goto(self.context.token_string(id).to_string()))
            }
            TokenType::Switch => {
                self.take_token();
                self.expect_token(TokenType::LeftParen)?;
                let expr = self.parse_expr(0)?;
                self.expect_token(TokenType::RightParen)?;
                let body = self.parse_stmt()?;
                Ok(ast::Stmt::Switch(
                    expr,
                    Box::new(body),
                    "UNASSIGNED".to_string(),
                    HashMap::new(),
                ))
            }
            TokenType::Case => {
                self.take_token();
                let expr = self.parse_expr(0)?;
                self.expect_token(TokenType::Colon)?;
                let body = self.parse_stmt()?;
                Ok(ast::Stmt::CaseLabel(
                    "UNASSIGNED".to_string(),
                    expr,
                    Box::new(body),
                ))
            }
            TokenType::Default => {
                self.take_token();
                self.expect_token(TokenType::Colon)?;
                let body = self.parse_stmt()?;
                Ok(ast::Stmt::DefaultLabel(
                    "UNASSIGNED".to_string(),
                    Box::new(body),
                ))
            }
            t if t == TokenType::Id && self.peek_any(1)?.token_type == TokenType::Colon => {
                let id = self.take_token().unwrap();
                self.take_token();
                let stmt = Box::new(self.parse_stmt()?);
                Ok(ast::Stmt::Label(
                    self.context.token_string(id).to_string(),
                    stmt,
                ))
            }
            _ => {
                let expr = self.parse_expr(0)?;
                self.expect_token(TokenType::SemiColon)?;
                Ok(ast::Stmt::Expr(expr))
            }
        }
    }

    fn parse_expr(&mut self, min_prec: u32) -> CompilerResult<ast::Expr> {
        let mut left = self.parse_factor()?;

        let mut token = self.peek_token(0).ok_or_else(|| {
            CompilerError::new_message("Expected expression but found EOF".to_string())
        })?;

        while token.token_type.precedence() >= min_prec {
            match token.token_type {
                t if matches!(
                    t,
                    TokenType::Plus
                        | TokenType::Hyphen
                        | TokenType::Asterisk
                        | TokenType::ForwardSlash
                        | TokenType::Percent
                        | TokenType::TwoLeftAngle
                        | TokenType::TwoRightAngle
                        | TokenType::Caret
                        | TokenType::Pipe
                        | TokenType::Ampersand
                        | TokenType::TwoEqual
                        | TokenType::BangEqual
                        | TokenType::LeftAngleEqual
                        | TokenType::RightAngleEqual
                        | TokenType::LeftAngle
                        | TokenType::RightAngle
                        | TokenType::TwoAmpersand
                        | TokenType::TwoPipe
                ) =>
                {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?; // Left associative
                    let op = t.ast_binary_op().expect("Token is not a binary op");
                    left = ast::Expr::new(ast::ExprNode::Binary(op, Box::new(left), Box::new(right)));
                }
                TokenType::TwoPlus => {
                    // Postfix always has highest binding power, just alters current left
                    self.take_token();
                    left = ast::Expr::new(ast::ExprNode::Unary(ast::UnaryOp::IncrementPost, Box::new(left)));
                }
                TokenType::TwoHyphen => {
                    // Postfix always has highest binding power, just alters current left
                    self.take_token();
                    left = ast::Expr::new(ast::ExprNode::Unary(ast::UnaryOp::DecrementPost, Box::new(left)));
                }
                t if matches!(
                    t,
                    TokenType::Equal
                        | TokenType::PlusEqual
                        | TokenType::HyphenEqual
                        | TokenType::AsteriskEqual
                        | TokenType::ForwardSlashEqual
                        | TokenType::PercentEqual
                        | TokenType::AmpersandEqual
                        | TokenType::PipeEqual
                        | TokenType::CaretEqual
                        | TokenType::TwoLeftAngleEqual
                        | TokenType::TwoRightAngleEqual
                ) =>
                {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence())?; // Right associative
                    let op = t.ast_assignment_op().expect("Token is not a assignment op");
                    left = ast::Expr::new(ast::ExprNode::Assignment(op, Box::new(left), Box::new(right)));
                }
                TokenType::QuestionMark => {
                    self.take_token();
                    let then = self.parse_expr(0)?; // Parse until :
                    self.expect_token(TokenType::Colon)?;
                    let else_expr = self.parse_expr(token.token_type.precedence())?;
                    left = ast::Expr::new(ast::ExprNode::Conditional(Box::new(left), Box::new(then), Box::new(else_expr)))
                }
                TokenType::LeftParen => {
                    let paren = self.take_token().unwrap();
                    let id = if let ast::ExprNode::Var(v) = left.expr {
                        v.clone()
                    } else {
                        return Err(CompilerError::new_diagnostic(
                            "Expression is not a function".to_string(),
                            paren,
                        ));
                    };

                    let mut args = vec![];
                    loop {
                        if self.check_token(0, TokenType::RightParen) {
                            self.take_token();
                            break;
                        }
                        if !args.is_empty() {
                            self.expect_token(TokenType::Comma)?;
                        }
                        let expr = self.parse_expr(0)?;
                        args.push(expr);
                    }
                    left = ast::Expr::new(ast::ExprNode::FunctionCall(id, args))
                }
                _ => break,
            }

            token = self.peek_token(0).ok_or_else(|| {
                CompilerError::new_message("Expected expression but found EOF".to_string())
            })?;
        }

        Ok(left)
    }

    fn parse_factor(&mut self) -> CompilerResult<ast::Expr> {
        let token = self.take_token().ok_or_else(|| {
            CompilerError::new_message("Expected expression but found EOF".to_string())
        })?;

        match token.token_type {
            t @ (TokenType::Tilde | TokenType::Hyphen | TokenType::Bang | TokenType::TwoHyphen | TokenType::TwoPlus) => {
                let expr = self.parse_expr(UNARY_PRECEDENCE)?;
                let op = t.ast_unary_op().expect("Token is not a unary op");
                Ok(ast::Expr::new(ast::ExprNode::Unary(op, Box::new(expr))))
            }
            TokenType::Ampersand => {
                let expr = self.parse_expr(UNARY_PRECEDENCE)?;
                Ok(ast::Expr::new(ast::ExprNode::AddrOf(Box::new(expr))))
            }
            TokenType::Asterisk => {
                let expr = self.parse_expr(UNARY_PRECEDENCE)?;
                Ok(ast::Expr::new(ast::ExprNode::Dereference(Box::new(expr))))
            }
            TokenType::LeftParen => {
                let ty = self.parse_type_and_storage(false)?;
                if let Some(ty) = ty {
                    let decl = self.parse_abstract_declarator()?;
                    let ty = if let Some(decl) = decl {
                       self.process_abstract_declarator(decl, ty.0)? 
                    } else {
                        ty.0
                    };
                    self.expect_token(TokenType::RightParen)?;
                    let right = self.parse_expr(UNARY_PRECEDENCE)?;
                    Ok(ast::Expr::new(ast::ExprNode::Cast(ty, Box::new(right))))
                } else {
                    let expr = self.parse_expr(0)?;
                    self.expect_token(TokenType::RightParen)?;
                    Ok(expr)
                }
            }
            TokenType::Id => {
                let id = self.context.token_string(token).to_string();
                Ok(ast::Expr::new(ast::ExprNode::Var(id)))
            }
            TokenType::IntConstant | TokenType::LongConstant | TokenType::UnsignedIntConstant | TokenType::UnsignedLongConstant | TokenType::DoubleConstant => {
                let val = self.parse_constant(token)?; 
                Ok(ast::Expr::new(ast::ExprNode::Constant(val)))
            }
            _ => Err(CompilerError::new_diagnostic(
                "Unexpected token, does not form a valid expression".to_string(),
                token,
            )),
        }
    }

    fn parse_constant(&mut self, token: Token) -> CompilerResult<ast::Const> {
        if token.token_type == TokenType::DoubleConstant {
            let float_str = self.context.token_string(token);
            let float:f64 = float_str.parse().map_err(|e| {
                CompilerError::new_diagnostic(format!("Invalid double, {}", e), token)
            })?;
            return Ok(ast::Const::Double(float));
        }

        let int_str = match token.token_type {
            TokenType::IntConstant => {
                self.context.token_string(token)
            }
            TokenType::LongConstant => {
                let int_str = self.context.token_string(token);
                &int_str[0..(int_str.len()-1)]
            }
            TokenType::UnsignedIntConstant => {
                let int_str = self.context.token_string(token);
                &int_str[0..(int_str.len()-1)]
            }
            TokenType::UnsignedLongConstant => {
                let int_str = self.context.token_string(token);
                &int_str[0..(int_str.len()-2)]
            }
            _ => unreachable!()
        };
        
        let int:u64 = int_str.parse().map_err(|e| {
            CompilerError::new_diagnostic(format!("Invalid int, {}", e), token)
        })?;

        if matches!(token.token_type, TokenType::IntConstant | TokenType::LongConstant) {
            if int <= i32::MAX as u64 && token.token_type == TokenType::IntConstant {
                Ok(ast::Const::Int(int as i32))
            } else {
                Ok(ast::Const::Long(int as i64))
            }
        } else {
            if int <= u32::MAX as u64 && token.token_type == TokenType::UnsignedIntConstant {
                Ok(ast::Const::UInt(int as u32))
            } else {
                Ok(ast::Const::ULong(int))
            }
        }
    }
}
