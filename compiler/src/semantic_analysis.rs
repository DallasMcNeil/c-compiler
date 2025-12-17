
use std::collections::HashMap;

use crate::context::Context;
use crate::ast;

pub fn validate(context: &Context, mut ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        variable_map: HashMap::new(),
    };

    generator.validate(&mut ast);

    ast
}

struct AnalysisState<'a> {
    context: &'a Context,
    variable_map: HashMap<String, String>,
}

impl<'a> AnalysisState<'a> {
    fn validate(&mut self, ast:&mut ast::Program) {
        for f in ast.fns.iter_mut() {
            // Clear variable map for each function
            self.variable_map = HashMap::new();
            for i in f.body.iter_mut() {
                match i {
                    ast::BlockItem::Declaration(d) => {
                        self.resolve_declaration(d);
                    }
                    ast::BlockItem::Stmt(s) => {
                        match s {
                            ast::Stmt::Expr(e) => {
                                self.resolve_expr(e);
                            }
                            ast::Stmt::Return(e) => {
                                self.resolve_expr(e);
                            }
                            ast::Stmt::Null => {}
                        }
                    }
                }
            }
        }
    }

    fn resolve_declaration(&mut self, declaration:&mut ast::Declaration) {
        if self.variable_map.contains_key(&declaration.name) {
            self.context.report_error_message(format!("Variable '{}' is already declared", &declaration.name));
            return;
        }
        let temporary = self.make_temporary(&declaration.name);
        self.variable_map.insert(declaration.name.clone(), temporary.clone());
        if let Some(e) = declaration.expr.as_mut() {
            self.resolve_expr(e);
        }
        declaration.name = temporary;
    }

    fn resolve_expr(&mut self, expr: &mut ast::Expr) {
        match expr {
            ast::Expr::Assignment(left, right) => {
                if !matches!(left.as_ref(), ast::Expr::Var(_)) {
                    // TODO: Would greatly benefit for span for each expression here
                    self.context.report_error_message("Cannot assign to expression".to_string());
                }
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
                match self.variable_map.get(var) {
                    None => {
                        self.context.report_error_message(format!("Variable '{}' is not defined yet", &var));
                    } 
                    Some(v) => {
                        *var = v.clone();
                    }
                }
            }
            ast::Expr::Constant(_) => {}
        }
    }

    fn make_temporary(&mut self, id:&str) -> String {
        format!("{}.{}", id, self.context.unique_number())
    }

}