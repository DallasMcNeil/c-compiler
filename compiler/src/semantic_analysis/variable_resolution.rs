use std::collections::HashMap;

use crate::ast;
use crate::context::Context;

pub fn validate(context: &Context, mut ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        variable_maps: vec![],
    };

    generator.validate(&mut ast);

    ast
}

struct AnalysisState<'a> {
    context: &'a Context,
    variable_maps: Vec<HashMap<String, VariableMapEntry>>,
}

#[derive(Debug, Clone)]
struct VariableMapEntry {
    name: String,
    declared_in_current_block: bool,
}

impl<'a> AnalysisState<'a> {
    fn push_scope(&mut self) {
        match self.variable_maps.last() {
            None => {
                self.variable_maps.push(HashMap::new());
            }
            Some(m) => {
                let mut new_map = m.clone();
                for e in new_map.iter_mut() {
                    e.1.declared_in_current_block = false;
                }
                self.variable_maps.push(new_map);
            }
        }
    }

    fn pop_scope(&mut self) {
        self.variable_maps.pop();
    }

    fn validate(&mut self, ast: &mut ast::Program) {
        for f in ast.fns.iter_mut() {
            // Clear variable map for each function
            self.resolve_block(&mut f.body);
        }
    }

    fn resolve_block(&mut self, block: &mut ast::Block) {
        self.push_scope();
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
        self.pop_scope();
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
                self.push_scope();
                match init {
                    ast::ForInit::Declaration(d) => {
                        self.resolve_declaration(d);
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
                self.pop_scope();
            }
            ast::Stmt::Goto(_) => {}
            ast::Stmt::LabelledStmt(_, stmt) => {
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

    fn resolve_declaration(&mut self, declaration: &mut ast::Declaration) {
        let map = self.variable_maps.last_mut().unwrap();
        if let Some(e) = map.get(&declaration.name)
            && e.declared_in_current_block
        {
            self.context.report_error_message(format!(
                "Variable '{}' is already declared in scope",
                &declaration.name
            ));
            return;
        }

        let temporary = self.make_temporary(&declaration.name);
        let map = self.variable_maps.last_mut().unwrap();
        map.insert(
            declaration.name.clone(),
            VariableMapEntry {
                name: temporary.clone(),
                declared_in_current_block: true,
            },
        );
        if let Some(e) = declaration.expr.as_mut() {
            self.resolve_expr(e);
        }
        declaration.name = temporary;
    }

    fn resolve_expr(&mut self, expr: &mut ast::Expr) {
        match expr {
            ast::Expr::Assignment(_, left, right) => {
                if !matches!(left.as_ref(), ast::Expr::Var(_)) {
                    // TODO: Would greatly benefit for span for each expression here
                    self.context
                        .report_error_message("Cannot assign to expression".to_string());
                }
                self.resolve_expr(left);
                self.resolve_expr(right);
            }
            ast::Expr::Binary(_, left, right) => {
                self.resolve_expr(left);
                self.resolve_expr(right);
            }
            ast::Expr::Unary(op, src) => {
                if matches!(
                    op,
                    ast::UnaryOp::IncrementPre
                        | ast::UnaryOp::IncrementPost
                        | ast::UnaryOp::DecrementPre
                        | ast::UnaryOp::DecrementPost
                ) && !matches!(src.as_ref(), ast::Expr::Var(_))
                {
                    // TODO: Would greatly benefit for span for each expression here
                    self.context
                        .report_error_message("Cannot assign to expression".to_string());
                }
                self.resolve_expr(src);
            }
            ast::Expr::Var(var) => match self.variable_maps.last().unwrap().get(var) {
                None => {
                    self.context
                        .report_error_message(format!("Variable '{}' is not defined yet", &var));
                }
                Some(v) => {
                    *var = v.name.clone();
                }
            },
            ast::Expr::Conditional(c, t, e) => {
                self.resolve_expr(c);
                self.resolve_expr(t);
                self.resolve_expr(e);
            }
            ast::Expr::Constant(_) => {}
        }
    }

    fn make_temporary(&self, id: &str) -> String {
        format!("{}.{}", id, self.context.unique_number())
    }
}
