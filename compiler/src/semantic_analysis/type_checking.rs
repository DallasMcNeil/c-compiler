
use std::collections::HashMap;
use super::types;

use crate::ast;
use crate::context::Context;

pub fn validate(context: &mut Context, mut ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        symbols: HashMap::new(),
    };

    generator.validate(&mut ast);

    context.symbols = generator.symbols;

    ast
}

struct AnalysisState<'a> {
    context: &'a Context,
    symbols: HashMap<String, SymbolEntry>,
}

#[derive(Debug)]
pub struct SymbolEntry {
    pub symbol_type: types::Type,
    pub defined: bool,
}

impl<'a> AnalysisState<'a> {
    fn validate(&mut self, ast: &mut ast::Program) {
        for f in ast.fns.iter_mut() {
            self.resolve_fn_declaration(f);
        }
    }

    fn resolve_declaration(&mut self, declaration: &mut ast::Declaration) {
        match declaration {
            ast::Declaration::Var(d) => self.resolve_var_declaration(d),
            ast::Declaration::Fn(d) => self.resolve_fn_declaration(d),
        }
    }

    fn resolve_var_declaration(&mut self, declaration: &mut ast::VariableDeclaration) {
        self.symbols.insert(
            declaration.name.clone(),
            SymbolEntry {
                symbol_type: types::Type::Int,
                defined: true,
            } 
        );
        if let Some(e) = declaration.expr.as_mut() {
            self.resolve_expr(e);
        }
    }

    fn resolve_fn_declaration(&mut self, declaration: &mut ast::FnDeclaration) {
        let fn_type = types::Type::Fn { param_count: declaration.params.len() };
        if let Some(e) = self.symbols.get(&declaration.id) {
            if e.symbol_type != fn_type {
                self.context.report_error_message(format!(
                    "Incompatible function declaration for '{}'",
                    &declaration.id
                ));
                return;
            }
            if declaration.body.is_some() && e.defined {
                self.context.report_error_message(format!(
                    "Function {} is already defined",
                    &declaration.id
                ));
                return;
            }
        } else {
            self.symbols.insert(
                declaration.id.clone(),
                SymbolEntry {
                    symbol_type:fn_type, 
                    defined: declaration.body.is_some(),
                } 
            );
        }
        if let Some(body) = declaration.body.as_mut() {
            for p in declaration.params.iter() {
                self.symbols.insert(
                    p.clone(),
                    SymbolEntry {
                        symbol_type:types::Type::Int, 
                        defined: true,
                    } 
                );
            }
            self.resolve_block(body);
        }
    }

    fn resolve_block(&mut self, block: &mut ast::Block) {
        for b in block.items.iter_mut() {
            match b {
                ast::BlockItem::Declaration(d) => {
                    self.resolve_declaration(d);
                }
                ast::BlockItem::Stmt(s) => {
                    self.resolve_stmt(s);
                }
            }
        }
    }

    fn resolve_stmt(&mut self, stmt: &mut ast::Stmt) {
        match stmt {
            ast::Stmt::Expr(e) => {
                self.resolve_expr(e);
            }
            ast::Stmt::Return(e) => {
                self.resolve_expr(e);
            }
            ast::Stmt::If(c, t, e) => {
                self.resolve_expr(c);
                self.resolve_stmt(t);
                if let Some(e) = e {
                    self.resolve_stmt(e);
                }
            }
            ast::Stmt::Compound(b) => {
                self.resolve_block(b);
            }
            ast::Stmt::Null => {}
            ast::Stmt::Break(_) => {}
            ast::Stmt::Continue(_) => {}
            ast::Stmt::While(cond, body, _) => {
                self.resolve_expr(cond);
                self.resolve_stmt(body);
            }
            ast::Stmt::DoWhile(body, cond, _) => {
                self.resolve_stmt(body);
                self.resolve_expr(cond);
            }
            ast::Stmt::For(init, cond, post, body, _) => {
                match init {
                    ast::ForInit::Declaration(d) => {
                        self.resolve_var_declaration(d);
                    }
                    ast::ForInit::Expression(e) => {
                        if let Some(e) = e {
                            self.resolve_expr(e);
                        }
                    }
                }
                if let Some(e) = cond {
                    self.resolve_expr(e);
                }
                if let Some(e) = post {
                    self.resolve_expr(e);
                }
                self.resolve_stmt(body);
            }
            ast::Stmt::Goto(_) => {}
            ast::Stmt::Label(_, stmt) => {
                self.resolve_stmt(stmt);
            }
            ast::Stmt::DefaultLabel(_, stmt) => {
                self.resolve_stmt(stmt);
            }
            ast::Stmt::CaseLabel(_, _, stmt) => {
                self.resolve_stmt(stmt);
            }
            ast::Stmt::Switch(expr, stmt, _, _) => {
                self.resolve_expr(expr);
                self.resolve_stmt(stmt);
            }
        }
    }

    fn resolve_expr(&mut self, expr: &mut ast::Expr) {
        match expr {
            ast::Expr::Assignment(_, left, right) => {
                self.resolve_expr(left);
                self.resolve_expr(right);
            }
            ast::Expr::Binary(_, left, right) => {
                self.resolve_expr(left);
                self.resolve_expr(right);
            }
            ast::Expr::Unary(_, src) => {
                self.resolve_expr(src);
            }
            ast::Expr::Var(var) => {
                if self.symbols.get(var).unwrap().symbol_type != types::Type::Int {
                    self.context.report_error_message(format!(
                        "Function used as a variable '{}'",
                        var
                    ));
                }
            },
            ast::Expr::Conditional(c, t, e) => {
                self.resolve_expr(c);
                self.resolve_expr(t);
                self.resolve_expr(e);
            }
            ast::Expr::FunctionCall(f, args) => {
                let symbol = self.symbols.get(f).unwrap();
                match symbol.symbol_type {
                    types::Type::Fn { param_count } => {
                        if param_count != args.len() {
                            self.context.report_error_message(format!(
                                "Function '{}' called with the wrong number of arguments, {} expected, {} used",
                                f,
                                param_count,
                                args.len(),
                            ));
                        }
                    }
                    _ => {
                        self.context.report_error_message(format!(
                            "Variable used as a function '{}'",
                            f
                        ));
                    }
                }
                // match self.identifier_maps.last().unwrap().get(f) {
                //     None => {
                //         self.context
                //             .report_error_message(format!("Function '{}' is not defined yet", &f));
                //     }
                //     Some(v) => {
                //         for a in args.iter_mut() {
                //             self.resolve_expr(a);
                //         }
                //     }
                // }
            }
            ast::Expr::Constant(_) => {}
        }
    }
}
