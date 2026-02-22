use std::collections::HashMap;

use crate::parser::ast;
use super::symbols;
use crate::context::Context;
use super::types::Type;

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
    ty: Type,
    cases: HashMap<Option<ast::SwitchConst>, String>,
}

struct AnalysisState<'a> {
    context: &'a Context,
    switches: Vec<SwitchEntry>,
}

impl<'a> AnalysisState<'a> {
    fn push_switch(&mut self, ty: Type) {
        if ty.is_pointer() {
            self.context
                .report_error_message("Cannot switch on pointer type".to_string());
        }
        let label = self.make_label("SWITCH");
        let switch = SwitchEntry {
            label,
            ty,
            cases: HashMap::new(),
        };
        self.switches.push(switch);
    }

    fn pop_switch(&mut self) -> SwitchEntry {
        self.switches.pop().unwrap()
    }

    fn add_switch_entry(&mut self, case: Option<ast::Const>) -> String {
        if let Some(e) = self.switches.last_mut() {
            let (case, case_label) = match case {
                Some(i) => {
                    if matches!(i, ast::Const::Double(_)) {
                        self.context
                            .report_error_message("Cannot use double as switch case label".to_string());
                    }
                    let case = symbols::const_to_other_const(&e.ty, &i);
                    let label = match case {
                        ast::Const::Int(i) => format!("{}.{}{}", e.label, if i < 0 {"n"} else {""}, i.abs()),
                        ast::Const::Long(i) => format!("{}.{}{}", e.label, if i < 0 {"n"} else {""}, i.abs()),
                        ast::Const::UInt(i) => format!("{}.{}", e.label, i),
                        ast::Const::ULong(i) => format!("{}.{}", e.label, i),
                        ast::Const::Double(_) => unreachable!(),
                    };
                    (Some(case.into()), label) 
                }
                None => {
                    (None, format!("{}.default", e.label))
                }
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
            ast::Stmt::CaseLabel(label, expr, stmt) => {
                if let ast::ExprNode::Constant(c) = &mut expr.expr {
                    *label = self.add_switch_entry(Some(c.clone()));
                    self.resolve_stmt(stmt);
                } else {
                    self.context.report_error_message("Case label must have constant".to_string());
                }
            }
            ast::Stmt::Switch(expr, stmt, label, cases) => {
                self.push_switch(expr.ty.clone().unwrap());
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
