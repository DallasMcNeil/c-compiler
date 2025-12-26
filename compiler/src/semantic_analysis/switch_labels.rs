use std::collections::HashMap;

use crate::ast;
use crate::context::Context;

pub fn validate(context: &Context, mut ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        switches: vec![],
    };

    generator.validate(&mut ast);

    ast
}

struct SwitchEntry {
    label: String,
    cases: HashMap<Option<i32>, String>,
}

struct AnalysisState<'a> {
    context: &'a Context,
    switches: Vec<SwitchEntry>,
}

impl<'a> AnalysisState<'a> {
    fn push_switch(&mut self) {
        let label = self.make_label("SWITCH");
        let switch = SwitchEntry {
            label,
            cases: HashMap::new(),
        };
        self.switches.push(switch);
    }

    fn pop_switch(&mut self) -> SwitchEntry {
        self.switches.pop().unwrap()
    }

    fn add_switch_entry(&mut self, case: Option<i32>) -> String {
        if let Some(e) = self.switches.last_mut() {
            let case_label = match case {
                Some(i) => format!("{}.{}", e.label, i),
                None => format!("{}.default", e.label),
            };
            if e.cases.insert(case, case_label.clone()).is_some() {
                self.context
                    .report_error_message("Case already exists for switch statement".to_string());
            }
            case_label
        } else {
            self.context
                .report_error_message("Case label not in switch statement".to_string());
            "NOTINSWITCH".to_string()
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
            ast::Stmt::Break(_) => {}
            ast::Stmt::Continue(_) => {}
            ast::Stmt::While(_, body, _) => {
                self.resolve_stmt(body);
            }
            ast::Stmt::DoWhile(body, _, _) => {
                self.resolve_stmt(body);
            }
            ast::Stmt::For(_, _, _, body, _) => {
                self.resolve_stmt(body);
            }
            ast::Stmt::Goto(_) => {}
            ast::Stmt::Label(_, stmt) => {
                self.resolve_stmt(stmt);
            }
            ast::Stmt::DefaultLabel(label, stmt) => {
                *label = self.add_switch_entry(None);
                self.resolve_stmt(stmt);
            }
            ast::Stmt::CaseLabel(label, i, stmt) => {
                *label = self.add_switch_entry(Some(*i));
                self.resolve_stmt(stmt);
            }
            ast::Stmt::Switch(_, stmt, label, cases) => {
                self.push_switch();
                self.resolve_stmt(stmt);
                let entry = self.pop_switch();
                *label = entry.label;
                *cases = entry.cases;
            }
        }
    }

    fn make_label(&self, id: &str) -> String {
        format!("{}.{}", id, self.context.unique_number())
    }
}
