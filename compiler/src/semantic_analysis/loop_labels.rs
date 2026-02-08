use crate::parser::ast;
use crate::context::Context;

pub fn validate(context: &Context, mut ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        break_labels: vec![],
        continue_labels: vec![],
    };

    generator.validate(&mut ast);

    ast
}

struct AnalysisState<'a> {
    context: &'a Context,
    break_labels: Vec<String>,
    continue_labels: Vec<String>,
}

impl<'a> AnalysisState<'a> {
    fn push_loop_label(&mut self, id: &str) {
        let label = self.make_label(id);
        self.break_labels.push(label.clone());
        self.continue_labels.push(label);
    }

    fn pop_loop_label(&mut self) {
        self.break_labels.pop();
        self.continue_labels.pop();
    }

    fn push_switch_label(&mut self, label: String) {
        self.break_labels.push(label);
    }

    fn pop_switch_label(&mut self) {
        self.break_labels.pop();
    }

    fn get_break_label(&mut self) -> String {
        match self.break_labels.last() {
            None => {
                self.context
                    .report_error_message("Cannot break, no loop/switch".to_string());
                "UNASSIGNED".to_string()
            }
            Some(l) => l.clone(),
        }
    }

    fn get_continue_label(&mut self) -> String {
        match self.continue_labels.last() {
            None => {
                self.context
                    .report_error_message("Cannot continue, no loop".to_string());
                "UNASSIGNED".to_string()
            }
            Some(l) => l.clone(),
        }
    }

    fn validate(&mut self, ast: &mut ast::Program) {
        for f in ast.decls.iter_mut() {
            if let ast::Declaration::Fn(f) = f
                && let Some(body) = f.body.as_mut()
            {
                self.resolve_block(body);
            }
        }
    }

    fn resolve_block(&mut self, block: &mut ast::Block) {
        for b in block.items.iter_mut() {
            match b {
                ast::BlockItem::Declaration(_) => {}
                ast::BlockItem::Stmt(s) => {
                    self.resolve_stmt(s);
                }
            }
        }
    }

    fn resolve_stmt(&mut self, stmt: &mut ast::Stmt) {
        match stmt {
            ast::Stmt::Expr(_) => {}
            ast::Stmt::Return(_) => {}
            ast::Stmt::If(_, t, e) => {
                self.resolve_stmt(t);
                if let Some(e) = e {
                    self.resolve_stmt(e);
                }
            }
            ast::Stmt::Compound(b) => {
                self.resolve_block(b);
            }
            ast::Stmt::Null => {}
            ast::Stmt::Break(label) => {
                *label = self.get_break_label();
            }
            ast::Stmt::Continue(label) => {
                *label = self.get_continue_label();
            }
            ast::Stmt::While(_, body, label) => {
                self.push_loop_label("WHILE");
                *label = self.get_continue_label();
                self.resolve_stmt(body);
                self.pop_loop_label();
            }
            ast::Stmt::DoWhile(body, _, label) => {
                self.push_loop_label("DOWHILE");
                *label = self.get_continue_label();
                self.resolve_stmt(body);
                self.pop_loop_label();
            }
            ast::Stmt::For(_, _, _, body, label) => {
                self.push_loop_label("FOR");
                *label = self.get_continue_label();
                self.resolve_stmt(body);
                self.pop_loop_label();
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
            ast::Stmt::Switch(_, stmt, label, _) => {
                self.push_switch_label(label.clone());
                self.resolve_stmt(stmt);
                self.pop_switch_label();
            }
        }
    }

    fn make_label(&self, id: &str) -> String {
        format!("{}.{}", id, self.context.unique_number())
    }
}
