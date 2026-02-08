use std::collections::HashMap;

use crate::parser::ast;
use crate::context::Context;

pub fn validate(context: &Context, mut ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        identifier_maps: vec![],
    };

    generator.validate(&mut ast);

    ast
}

struct AnalysisState<'a> {
    context: &'a Context,
    identifier_maps: Vec<HashMap<String, VariableMapEntry>>,
}

#[derive(Debug, Clone)]
struct VariableMapEntry {
    new_name: String,
    from_current_scope: bool,
    has_linkage: bool,
}

impl<'a> AnalysisState<'a> {
    fn push_scope(&mut self) {
        match self.identifier_maps.last() {
            None => {
                self.identifier_maps.push(HashMap::new());
            }
            Some(m) => {
                let mut new_map = m.clone();
                for e in new_map.iter_mut() {
                    e.1.from_current_scope = false;
                }
                self.identifier_maps.push(new_map);
            }
        }
    }

    fn pop_scope(&mut self) {
        self.identifier_maps.pop();
    }

    fn validate(&mut self, ast: &mut ast::Program) {
        self.push_scope();
        for f in ast.decls.iter_mut() {
            match f {
                ast::Declaration::Fn(f) => {
                    self.resolve_fn_declaration(f, false);
                }
                ast::Declaration::Var(v) => {
                    self.resolve_file_var_declaration(v);
                }
            }
        }
        self.pop_scope();
    }

    fn resolve_declaration(&mut self, declaration: &mut ast::Declaration) {
        match declaration {
            ast::Declaration::Var(d) => self.resolve_local_var_declaration(d),
            ast::Declaration::Fn(d) => self.resolve_fn_declaration(d, true),
        }
    }

    fn resolve_local_var_declaration(&mut self, declaration: &mut ast::VariableDeclaration) {
        let map = self.identifier_maps.last_mut().unwrap();
        let is_decl_extern = declaration
            .storage
            .is_some_and(|s| matches!(s, ast::StorageClass::Extern));
        if let Some(e) = map.get(&declaration.name)
            && e.from_current_scope
            && !(e.has_linkage && is_decl_extern)
        {
            self.context.report_error_message(format!(
                "Variable '{}' is already declared in scope, or conflicts with previous declaration",
                &declaration.name
            ));
            return;
        }

        if is_decl_extern {
            let map = self.identifier_maps.last_mut().unwrap();
            map.insert(
                declaration.name.clone(),
                VariableMapEntry {
                    new_name: declaration.name.clone(), 
                    from_current_scope: true,
                    has_linkage: true,
                },
            );
        } else {
            let temporary = self.make_temporary(&declaration.name);
            let map = self.identifier_maps.last_mut().unwrap();
            map.insert(
                declaration.name.clone(),
                VariableMapEntry {
                    new_name: temporary.clone(),
                    from_current_scope: true,
                    has_linkage: false,
                },
            );
            declaration.name = temporary;
            if let Some(e) = declaration.expr.as_mut() {
                self.resolve_expr(e);
            }
        }
        
    }

    fn resolve_file_var_declaration(&mut self, declaration: &mut ast::VariableDeclaration) {
        let map = self.identifier_maps.last_mut().unwrap();
        map.insert(
            declaration.name.clone(),
            VariableMapEntry {
                new_name: declaration.name.clone(),
                from_current_scope: true,
                has_linkage: true,
            },
        );
    }

    fn resolve_fn_declaration(&mut self, declaration: &mut ast::FnDeclaration, is_local: bool) {
        let map = self.identifier_maps.last_mut().unwrap();
        if let Some(e) = map.get(&declaration.id)
            && e.from_current_scope
            && !e.has_linkage
        {
            self.context.report_error_message(format!(
                "Function '{}' already declared in scope",
                &declaration.id
            ));
            return;
        }
        if is_local && declaration.body.is_some() {
            self.context.report_error_message(format!(
                "Function '{}' cannot be defined inside another function",
                &declaration.id
            ));
        }
        if is_local && declaration.storage.is_some_and(|s| matches!(s, ast::StorageClass::Static)){
            self.context.report_error_message(format!(
                "Function '{}' cannot be static",
                &declaration.id
            ));
        }

        map.insert(
            declaration.id.clone(),
            VariableMapEntry {
                new_name: declaration.id.clone(),
                from_current_scope: true,
                has_linkage: true,
            },
        );

        self.push_scope();
        for p in declaration.params.iter_mut() {
            self.resolve_param(p);
        }
        if let Some(body) = declaration.body.as_mut() {
            self.resolve_block(body);
        }
        self.pop_scope();
    }

    fn resolve_param(&mut self, param: &mut String) {
        let map = self.identifier_maps.last_mut().unwrap();
        if let Some(e) = map.get(param)
            && e.from_current_scope
        {
            self.context
                .report_error_message(format!("Variable '{}' is already declared in scope", param));
            return;
        }

        let temporary = self.make_temporary(param);
        let map = self.identifier_maps.last_mut().unwrap();
        map.insert(
            param.clone(),
            VariableMapEntry {
                new_name: temporary.clone(),
                from_current_scope: true,
                has_linkage: false,
            },
        );
        *param = temporary;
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
                self.push_scope();
                self.resolve_block(b);
                self.pop_scope();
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
                        self.resolve_local_var_declaration(d);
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
        match &mut expr.expr {
            ast::ExprNode::Assignment(_, left, right) => {
                if !matches!(left.as_ref().expr, ast::ExprNode::Var(_)) {
                    // TODO: Would greatly benefit for span for each expression here
                    self.context
                        .report_error_message("Cannot assign to expression".to_string());
                }
                self.resolve_expr(left);
                self.resolve_expr(right);
            }
            ast::ExprNode::Binary(_, left, right) => {
                self.resolve_expr(left);
                self.resolve_expr(right);
            }
            ast::ExprNode::Unary(op, src) => {
                if matches!(
                    op,
                    ast::UnaryOp::IncrementPre
                        | ast::UnaryOp::IncrementPost
                        | ast::UnaryOp::DecrementPre
                        | ast::UnaryOp::DecrementPost
                ) && !matches!(src.as_ref().expr, ast::ExprNode::Var(_))
                {
                    // TODO: Would greatly benefit for span for each expression here
                    self.context
                        .report_error_message("Cannot increment or decrement an expression".to_string());
                }
                self.resolve_expr(src);
            }
            ast::ExprNode::Var(var) => match self.identifier_maps.last().unwrap().get(var) {
                None => {
                    self.context
                        .report_error_message(format!("Variable '{}' is not defined yet", &var));
                }
                Some(v) => {
                    *var = v.new_name.clone();
                }
            },
            ast::ExprNode::Conditional(c, t, e) => {
                self.resolve_expr(c);
                self.resolve_expr(t);
                self.resolve_expr(e);
            }
            ast::ExprNode::FunctionCall(f, args) => match self.identifier_maps.last().unwrap().get(f) {
                None => {
                    self.context
                        .report_error_message(format!("Function '{}' is not defined yet", &f));
                }
                Some(v) => {
                    *f = v.new_name.clone();
                    for a in args.iter_mut() {
                        self.resolve_expr(a);
                    }
                }
            },
            ast::ExprNode::Constant(_) => {}
            ast::ExprNode::Cast(_, e) => {
                self.resolve_expr(e);
            }
        }
    }

    fn make_temporary(&self, id: &str) -> String {
        format!("{}.{}", id, self.context.unique_number())
    }
}
