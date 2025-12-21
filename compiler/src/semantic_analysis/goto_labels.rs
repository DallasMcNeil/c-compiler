use std::collections::HashMap;

use crate::ast;
use crate::context::Context;

pub fn validate(context: &Context, mut ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        id_to_label: HashMap::new(),
    };

    generator.validate(&mut ast);

    ast
}

struct LabelEntry {
    name: String,
    label_defined: bool,
}

struct AnalysisState<'a> {
    context: &'a Context,
    id_to_label: HashMap<String, LabelEntry>,
}

impl<'a> AnalysisState<'a> {
    fn make_label(&self) -> String {
        format!("GOTO.{}", self.context.unique_number())
    }

    fn register_goto(&mut self, id: &str) -> String {
        if let Some(e) = self.id_to_label.get_mut(id) {
            return e.name.clone();
        } else {
            let label = self.make_label();
            let entry = LabelEntry {
                name: label.clone(),
                label_defined: false,
            };
            self.id_to_label.insert(id.to_string(), entry);
            return label;
        }
    }

    fn register_label(&mut self, id: &str) -> String {
        if let Some(e) = self.id_to_label.get_mut(id) {
            if e.label_defined {
                self.context
                    .report_error_message(format!("Label '{}' defined more than once", e.name));
            }
            e.label_defined = true;
            return e.name.clone();
        } else {
            let label = self.make_label();
            let entry = LabelEntry {
                name: label.clone(),
                label_defined: true,
            };
            self.id_to_label.insert(id.to_string(), entry);
            return label;
        }
    }

    fn validate(&mut self, ast: &mut ast::Program) {
        for f in ast.fns.iter_mut() {
            self.id_to_label.clear();
            self.resolve_block(&mut f.body);
            for l in self.id_to_label.iter() {
                if !l.1.label_defined {
                    self.context
                        .report_error_message(format!("Label '{}' is not defined", l.1.name));
                }
            }
        }
    }

    fn resolve_block(&mut self, block: &mut ast::Block) {
        for b in block.items.iter_mut() {
            match b {
                ast::BlockItem::Declaration(d) => {}
                ast::BlockItem::Stmt(s) => {
                    self.resolve_stmt(s);
                }
            }
        }
    }

    fn resolve_stmt(&mut self, stmt: &mut ast::Stmt) {
        match stmt {
            ast::Stmt::Expr(e) => {}
            ast::Stmt::Return(e) => {}
            ast::Stmt::If(c, t, e) => {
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
            ast::Stmt::While(cond, body, label) => {
                self.resolve_stmt(body);
            }
            ast::Stmt::DoWhile(body, cond, label) => {
                self.resolve_stmt(body);
            }
            ast::Stmt::For(init, cond, post, body, label) => {
                self.resolve_stmt(body);
            }
            ast::Stmt::Goto(label) => {
                *label = self.register_goto(&label);
            }
            ast::Stmt::LabelledStmt(label, stmt) => {
                *label = self.register_label(&label);
                self.resolve_stmt(stmt);
            }
            ast::Stmt::DefaultLabel(_, stmt) => {
                self.resolve_stmt(stmt);
            }
            ast::Stmt::CaseLabel(_, _, stmt) => {
                self.resolve_stmt(stmt);
            }
            ast::Stmt::Switch(_, stmt, _, _) => {
                self.resolve_stmt(stmt);
            }
        }
    }
}
