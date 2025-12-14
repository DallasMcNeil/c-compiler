use crate::ast;
use crate::context::Context;
use crate::error::{CompilerError, CompilerResult};
use crate::tokens::{Token, TokenType};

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

    fn expect_eof(&mut self) -> CompilerResult<()> {
        if let Some(t) = self.take_token() {
            return Err(CompilerError::new_diagnostic(
                format!("Expected EOF but found '{}'", t.token_type),
                t,
            ));
        }
        Ok(())
    }

    fn parse_program(&mut self) -> ast::Program {
        let mut fns: Vec<ast::FnDef> = vec![];

        match self.parse_fn_def() {
            Ok(f) => fns.push(f),
            Err(e) => self.context.report_error(e),
        };

        if let Err(e) = self.expect_eof() {
            self.context.report_error(e);
        }

        ast::Program { fns }
    }

    fn parse_fn_def(&mut self) -> CompilerResult<ast::FnDef> {
        self.expect_token(TokenType::Int)?;
        let id = self.expect_token(TokenType::Id)?;
        self.expect_token(TokenType::LeftParen)?;
        self.expect_token(TokenType::Void)?;
        self.expect_token(TokenType::RightParen)?;
        self.expect_token(TokenType::LeftBrace)?;
        // TODO: This might be where we go to EOL or semicolon and try parsing the next statement
        let body = self.parse_stmt()?;
        self.expect_token(TokenType::RightBrace)?;
        Ok(ast::FnDef { id, body })
    }

    fn parse_stmt(&mut self) -> CompilerResult<ast::Stmt> {
        self.expect_token(TokenType::Return)?;
        let expr = self.parse_expr(0)?;
        self.expect_token(TokenType::SemiColon)?;
        Ok(ast::Stmt::Return(expr))
    }

    fn parse_expr(&mut self, min_prec: u32) -> CompilerResult<Box<ast::Expr>> {
        let mut left = self.parse_factor()?;

        let mut token = self.peek_token(0).ok_or_else(|| {
            CompilerError::new_message("Expected expression but found EOF".to_string())
        })?;

        while token.token_type.precedence() >= min_prec {
            match token.token_type {
                TokenType::Plus => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::Add, left, right));
                }
                TokenType::Hyphen => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::Subtract, left, right));
                }
                TokenType::Asterisk => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::Multiply, left, right));
                }
                TokenType::ForwardSlash => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::Divide, left, right));
                }
                TokenType::Percent => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::Remainder, left, right));
                }
                TokenType::TwoLeftAngle => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::ShiftLeft, left, right));
                }
                TokenType::TwoRightAngle => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::ShiftRight, left, right));
                }
                TokenType::Caret => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::Xor, left, right));
                }
                TokenType::Pipe => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::Or, left, right));
                }
                TokenType::Ampersand => {
                    self.take_token();
                    let right = self.parse_expr(token.token_type.precedence() + 1)?;
                    left = Box::new(ast::Expr::Binary(ast::BinaryOp::And, left, right));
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
            TokenType::LeftParen => {
                let expr = self.parse_expr(0)?;
                self.expect_token(TokenType::RightParen)?;
                Ok(expr)
            }
            TokenType::Tilde => {
                let expr = self.parse_factor()?;
                Ok(Box::new(ast::Expr::Unary(ast::UnaryOp::Complement, expr)))
            }
            TokenType::Hyphen => {
                let expr = self.parse_factor()?;
                Ok(Box::new(ast::Expr::Unary(ast::UnaryOp::Negate, expr)))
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
