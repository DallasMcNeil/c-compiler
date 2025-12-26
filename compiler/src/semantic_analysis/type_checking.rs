use super::types;
use std::collections::HashMap;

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
    pub attr: SymbolAttr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolAttr {
    Fn{defined:bool, global:bool},
    VarStatic{initial_value: InitialValue, global:bool},
    VarLocal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialValue {
    Tentative,
    Init(i32),
    None,
}

impl<'a> AnalysisState<'a> {
    fn validate(&mut self, ast: &mut ast::Program) {
        for d in ast.decls.iter_mut() {
            match d {
                ast::Declaration::Fn(f) => {
                    self.resolve_fn_declaration(f);
                }
                ast::Declaration::Var(v) => {
                    self.resolve_file_var_declaration(v);
                }
            }
        }
    }

    fn resolve_declaration(&mut self, declaration: &mut ast::Declaration) {
        match declaration {
            ast::Declaration::Var(d) => self.resolve_local_var_declaration(d),
            ast::Declaration::Fn(d) => self.resolve_fn_declaration(d),
        }
    }

    fn resolve_file_var_declaration(&mut self, declaration: &mut ast::VariableDeclaration) {
        let mut init = match &declaration.expr {
            Some(e) => {
                match e.as_ref() {
                    ast::Expr::Constant(v) => {
                        InitialValue::Init(*v)
                    }
                    _ => {
                        self.context.report_error_message(format!(
                            "Non-constant initializer for file variable '{}'",
                            &declaration.name
                        ));
                        return;
                    } 
                }
            }
            None => {
                if declaration.storage.is_some_and(|s| matches!(s, ast::StorageClass::Extern)) {
                    InitialValue::None
                } else {
                    InitialValue::Tentative
                }
            },
        };

        let mut is_global = !declaration.storage.is_some_and(|s| matches!(s, ast::StorageClass::Static));

        if let Some(e) = self.symbols.get_mut(&declaration.name) {
            if e.symbol_type != types::Type::Int {
                self.context.report_error_message(format!(
                    "Redeclaration of variable '{}' is not the same type",
                    &declaration.name
                ));
                return;
            }
            if let SymbolAttr::VarStatic { initial_value, global } = &mut e.attr {
                if declaration.storage.is_some_and(|s| matches!(s, ast::StorageClass::Extern)) {
                    is_global = *global;
                } else if is_global != *global {
                    self.context.report_error_message(format!(
                        "Conflicting variable linkage for '{}'",
                        &declaration.name
                    ));
                    return
                }
                if matches!(initial_value, InitialValue::Init(_)) {
                    if matches!(init, InitialValue::Init(_)) {
                        self.context.report_error_message(format!(
                            "Conflicting initializers for file scope variable '{}'",
                            &declaration.name
                        ));
                        return
                    } else {
                        init = initial_value.clone();
                    }
                } else if !matches!(init, InitialValue::Init(_)) && matches!(initial_value, InitialValue::Tentative) {
                    init = InitialValue::Tentative;
                }
            }
        }
        self.symbols.insert(
            declaration.name.clone(),
            SymbolEntry {
                symbol_type: types::Type::Int,
                attr: SymbolAttr::VarStatic { initial_value: init, global: is_global } 
            },
        );
    }

    fn resolve_local_var_declaration(&mut self, declaration: &mut ast::VariableDeclaration) {
        match declaration.storage {
            Some(ast::StorageClass::Extern) => {
                if declaration.expr.is_some() {
                    self.context.report_error_message(format!(
                        "Initializers not allowed on local extern variable '{}'",
                        &declaration.name
                    ));
                    return
                }
                if let Some(e) = self.symbols.get_mut(&declaration.name) {
                    if e.symbol_type != types::Type::Int {
                        self.context.report_error_message(format!(
                            "Mismatched types for variable '{}'",
                            &declaration.name
                        ));
                    }
                } else {
                    self.symbols.insert(
                        declaration.name.clone(),
                        SymbolEntry {
                            symbol_type: types::Type::Int,
                            attr: SymbolAttr::VarStatic { initial_value: InitialValue::None, global: true }
                        },
                    );
                }
            }
            Some(ast::StorageClass::Static) => {
                let init = match &declaration.expr {
                    Some(e) => {
                        match e.as_ref() {
                            ast::Expr::Constant(v) => {
                                InitialValue::Init(*v)
                            }
                            _ => {
                                self.context.report_error_message(format!(
                                    "Non-constant initializer on local static variable '{}'",
                                    &declaration.name
                                ));
                                return;
                            } 
                        }
                    }
                    None => {
                        InitialValue::Init(0)
                    },
                };
                self.symbols.insert(
                    declaration.name.clone(),
                    SymbolEntry {
                        symbol_type: types::Type::Int,
                        attr: SymbolAttr::VarStatic { initial_value: init, global: false }
                    },
                );
            }
            None => {
                self.symbols.insert(
                    declaration.name.clone(),
                    SymbolEntry {
                        symbol_type: types::Type::Int,
                        attr: SymbolAttr::VarLocal
                    },
                );
                if let Some(e) = declaration.expr.as_mut() {
                    self.resolve_expr(e);
                }
            }
        } 
    }

    fn resolve_fn_declaration(&mut self, declaration: &mut ast::FnDeclaration) {
        let fn_type = types::Type::Fn {
            param_count: declaration.params.len(),
        };
        let mut is_global = !declaration.storage.is_some_and(|s| matches!(s, ast::StorageClass::Static));
        if let Some(e) = self.symbols.get_mut(&declaration.id) {
            if e.symbol_type != fn_type {
                self.context.report_error_message(format!(
                    "Incompatible function declaration for '{}'",
                    &declaration.id
                ));
                return;
            }
            if let SymbolAttr::Fn { defined, global } = &mut e.attr {
                if declaration.body.is_some() {
                    if *defined {
                        self.context.report_error_message(format!(
                            "Function {} is already defined",
                            &declaration.id
                        ));
                        return;
                    }
                    *defined = true;
                }
                if *global && !is_global {
                    self.context.report_error_message(format!(
                        "Static definition of function '{}' after non-static definition",
                        &declaration.id
                    ));
                    return;
                }
                is_global = *global;
            } else {
                unreachable!()
            }
            if let Some(body) = declaration.body.as_mut() {
                for p in declaration.params.iter() {
                    self.symbols.insert(
                        p.clone(),
                        SymbolEntry {
                            symbol_type: types::Type::Int,
                            attr: SymbolAttr::Fn { defined: true, global: is_global }
                        },
                    );
                }
                self.resolve_block(body);
            }
        } else {
            self.symbols.insert(
                declaration.id.clone(),
                SymbolEntry {
                    symbol_type: fn_type,
                    attr: SymbolAttr::Fn { defined: declaration.body.is_some(), global: is_global }
                },
            );
            if let Some(body) = declaration.body.as_mut() {
                self.resolve_block(body);
            }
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
                        if d.storage.is_some() {
                            self.context.report_error_message(format!(
                                "For init declaration '{}' cannot have static or extern specifiers",
                                &d.name
                            ));
                            return;
                        }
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
                if self.symbols.get(var).is_some_and(|s| s.symbol_type != types::Type::Int) {
                    self.context
                        .report_error_message(format!("Function used as a variable '{}'", var));
                }
            }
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
                        self.context
                            .report_error_message(format!("Variable used as a function '{}'", f));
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
