use crate::lexer::{Source, Token, TokenType};
use crate::error::CompilerResult;
use crate::error::CompilerError;
use crate::ast;

pub struct Parser<'a> {
    source: &'a Source,
    current_token: usize,
}

impl<'a> Parser<'a> {
    pub fn parse(source:&Source) -> CompilerResult<ast::Program> {
        let mut parser = Parser {
            source,
            current_token: 0,
        };
        parser.parse_program()
    }

    fn take_token(&mut self) -> Option<Token> {
        if self.current_token >= self.source.tokens.len() {
            return None;
        }
        let token = self.source.tokens[self.current_token];
        self.current_token+=1;
        Some(token)
    }

    fn expect_token(&mut self, token_type: TokenType) -> CompilerResult<Token> {
        let actual = self.take_token().ok_or_else(|| {
            self.source.general_error(
                format!("Expected '{}' but found EOF", token_type)
            )
        })?;
        if actual.token_type != token_type {
            return Err(self.source.parse_error(
                actual, 
                format!("Expected '{}' but found '{}'", token_type, actual.token_type)
            ));
        }
        Ok(actual)
    }

    fn expect_eof(&mut self) -> CompilerResult<()> {
        if let Some(t) = self.take_token() {
            return Err(self.source.parse_error(
                t, 
                format!("Expected EOF but found '{}'", t.token_type)
            ));
        }
        Ok(())
    }

    fn parse_program(&mut self) -> CompilerResult<ast::Program> {
        let fn_definition = self.parse_fn_def()?;
        self.expect_eof()?;
        Ok(ast::Program {
            fns: vec![fn_definition]
        })
    }
    
    fn parse_fn_def(&mut self) -> CompilerResult<ast::FnDef> {
        self.expect_token(TokenType::Int)?;
        let id = self.expect_token(TokenType::Id)?;
        self.expect_token(TokenType::LeftParen)?;
        self.expect_token(TokenType::Void)?;
        self.expect_token(TokenType::RightParen)?;
        self.expect_token(TokenType::LeftBrace)?;
        let body = self.parse_stmt()?;
        self.expect_token(TokenType::RightBrace)?;
        Ok(ast::FnDef {
            id,
            body,
        })
    }

    fn parse_stmt(&mut self) -> CompilerResult<ast::Stmt> {
        self.expect_token(TokenType::Return)?;
        let expr = self.parse_expr()?;
        self.expect_token(TokenType::SemiColon)?;
        Ok(ast::Stmt::Return(expr))
    }

    fn parse_expr(&mut self) -> CompilerResult<ast::Expr> {
        let int_constant = self.expect_token(TokenType::IntConstant)?;
        let int_str = self.source.token_string(int_constant);
        let int = int_str.parse().map_err(|e| {
            self.source.parse_error(int_constant, format!("Invalid int, {}", e))
        })?;
        Ok(ast::Expr::Constant(int))
    }
}
