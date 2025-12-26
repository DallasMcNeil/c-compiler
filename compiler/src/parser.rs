use std::collections::HashMap;

use crate::ast;
use crate::context::Context;
use crate::error::{CompilerError, CompilerResult};
use crate::semantic_analysis::types;
use crate::tokens::{
    PREFIX_DECREMENT_PRECEDENCE, PREFIX_INCREMENT_PRECEDENCE, Token, TokenType, UNARY_PRECEDENCE,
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

    fn parse_declaration(&mut self) -> CompilerResult<Option<ast::Declaration>> {
        let (ty, storage) = match self.parse_type_and_storage()? {
            Some(t) => t,
            None => return Ok(None),
        };

        let id = self.expect_token(TokenType::Id)?;
        if self.check_token(0, TokenType::LeftParen) {
            self.take_token();
            let mut params = vec![];
            if self.check_token(0, TokenType::Void) {
                self.take_token();
            } else {
                loop {
                    self.expect_token(TokenType::Int)?;
                    let id = self.expect_token(TokenType::Id)?;
                    params.push(self.context.token_string(id).to_string());
                    if self.check_token(0, TokenType::Comma) {
                        self.take_token();
                    } else {
                        break;
                    }
                }
            }
            self.expect_token(TokenType::RightParen)?;
            let mut body = None;
            if self.check_token(0, TokenType::LeftBrace) {
                body = Some(self.parse_block()?);
            } else {
                self.expect_token(TokenType::SemiColon)?;
            }
            Ok(Some(ast::Declaration::Fn(ast::FnDeclaration {
                id: self.context.token_string(id).to_string(),
                params,
                body,
                storage,
            })))
        } else if self.check_token(0, TokenType::Equal) {
            self.take_token();
            let expr = self.parse_expr(0)?;
            self.expect_token(TokenType::SemiColon)?;
            Ok(Some(ast::Declaration::Var(ast::VariableDeclaration {
                name: self.context.token_string(id).to_string(),
                expr: Some(expr),
                storage,
            })))
        } else {
            self.expect_token(TokenType::SemiColon)?;
            Ok(Some(ast::Declaration::Var(ast::VariableDeclaration {
                name: self.context.token_string(id).to_string(),
                expr: None,
                storage,
            })))
        }
    }

    fn parse_type_and_storage(
        &mut self,
    ) -> CompilerResult<Option<(types::Type, Option<ast::StorageClass>)>> {
        let mut types = vec![];
        let mut storage = vec![];
        loop {
            let token = self.peek_any(0)?;
            match token.token_type {
                TokenType::Int => types.push(token),
                TokenType::Static => storage.push(token),
                TokenType::Extern => storage.push(token),
                _ => break,
            }
            self.take_token();
        }

        if types.is_empty() && storage.is_empty() {
            return Ok(None);
        }

        if types.len() != 1 && types[0].token_type != TokenType::Int {
            return Err(CompilerError::new_message(
                "Invalid type for declaration".to_string(),
            ));
        }
        let ty = types::Type::Int;

        if storage.is_empty() {
            Ok(Some((ty, None)))
        } else if storage.len() > 1 {
            Err(CompilerError::new_message(
                "Cannot have more than one storage specifier".to_string(),
            ))
        } else {
            let st = match storage[0].token_type {
                TokenType::Extern => ast::StorageClass::Extern,
                TokenType::Static => ast::StorageClass::Static,
                _ => unreachable!(),
            };
            Ok(Some((ty, Some(st))))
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
                let constant = self.expect_token(TokenType::IntConstant)?;
                let int_str = self.context.token_string(constant);
                let int = int_str.parse().map_err(|e| {
                    CompilerError::new_diagnostic(format!("Invalid int, {}", e), token)
                })?;
                self.expect_token(TokenType::Colon)?;
                let body = self.parse_stmt()?;
                Ok(ast::Stmt::CaseLabel(
                    "UNASSIGNED".to_string(),
                    int,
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

    fn parse_expr(&mut self, min_prec: u32) -> CompilerResult<Box<ast::Expr>> {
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
                    left = Box::new(ast::Expr::Binary(op, left, right));
                }
                TokenType::TwoPlus => {
                    // Postfix always has highest binding power, just alters current left
                    self.take_token();
                    left = Box::new(ast::Expr::Unary(ast::UnaryOp::IncrementPost, left));
                }
                TokenType::TwoHyphen => {
                    // Postfix always has highest binding power, just alters current left
                    self.take_token();
                    left = Box::new(ast::Expr::Unary(ast::UnaryOp::DecrementPost, left));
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
                    left = Box::new(ast::Expr::Assignment(op, left, right));
                }
                TokenType::QuestionMark => {
                    self.take_token();
                    let then = self.parse_expr(0)?; // Parse until :
                    self.expect_token(TokenType::Colon)?;
                    let else_expr = self.parse_expr(token.token_type.precedence())?;
                    left = Box::new(ast::Expr::Conditional(left, then, else_expr))
                }
                TokenType::LeftParen => {
                    let paren = self.take_token().unwrap();
                    let id = if let ast::Expr::Var(v) = left.as_ref() {
                        v.clone()
                    } else {
                        dbg!(left);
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
                    left = Box::new(ast::Expr::FunctionCall(id, args))
                }
                _ => break,
            }

            token = self.peek_token(0).ok_or_else(|| {
                CompilerError::new_message("Expected expression but found EOF".to_string())
            })?;
        }

        Ok(left)
    }

    fn parse_factor(&mut self) -> CompilerResult<Box<ast::Expr>> {
        let token = self.take_token().ok_or_else(|| {
            CompilerError::new_message("Expected expression but found EOF".to_string())
        })?;

        match token.token_type {
            t if matches!(t, TokenType::Tilde | TokenType::Hyphen | TokenType::Bang) => {
                let expr = self.parse_expr(UNARY_PRECEDENCE)?;
                let op = t.ast_unary_op().expect("Token is not a unary op");
                Ok(Box::new(ast::Expr::Unary(op, expr)))
            }
            TokenType::TwoPlus => {
                let expr = self.parse_expr(PREFIX_INCREMENT_PRECEDENCE)?;
                Ok(Box::new(ast::Expr::Unary(ast::UnaryOp::IncrementPre, expr)))
            }
            TokenType::TwoHyphen => {
                let expr = self.parse_expr(PREFIX_DECREMENT_PRECEDENCE)?;
                Ok(Box::new(ast::Expr::Unary(ast::UnaryOp::DecrementPre, expr)))
            }
            TokenType::LeftParen => {
                let expr = self.parse_expr(0)?;
                self.expect_token(TokenType::RightParen)?;
                Ok(expr)
            }
            TokenType::Id => {
                let id = self.context.token_string(token).to_string();
                Ok(Box::new(ast::Expr::Var(id)))
            }
            TokenType::IntConstant => {
                let int_str = self.context.token_string(token);
                let int = int_str.parse().map_err(|e| {
                    CompilerError::new_diagnostic(format!("Invalid int, {}", e), token)
                })?;
                Ok(Box::new(ast::Expr::Constant(int)))
            }
            _ => Err(CompilerError::new_diagnostic(
                "Unexpected token, does not form a valid expression".to_string(),
                token,
            )),
        }
    }
}
