use std::collections::HashMap;

use crate::parser::ast;
use crate::context::Context;
use super::symbols;
use super::symbols::{StaticInit, InitialValue, SymbolAttr, SymbolEntry};
use super::types::{Type, FnType};

pub fn validate(context: &mut Context, ast: ast::Program) -> ast::Program {
    let mut generator = AnalysisState {
        context,
        symbols: HashMap::new(),
        current_fn: None,
    };

    let ast = generator.validate(ast);

    context.symbols = generator.symbols;

    ast
}

struct AnalysisState<'a> {
    context: &'a Context,
    symbols: HashMap<String, symbols::SymbolEntry>,
    current_fn: Option<String>,
}


impl<'a> AnalysisState<'a> {
    fn validate(&mut self, ast: ast::Program) -> ast::Program {
        let decls:Vec<ast::Declaration> = ast.decls.into_iter().map(|d| {
            match d {
                ast::Declaration::Fn(f) => {
                    ast::Declaration::Fn(self.resolve_fn_declaration(f))
                }
                ast::Declaration::Var(v) => {
                    ast::Declaration::Var(self.resolve_file_var_declaration(v))
                }
            }
        }).collect();
        ast::Program {decls}
    }

    pub fn common_ptr_type(&self, expr1: &ast::Expr, expr2: &ast::Expr) -> Type {
        let ty1 = expr1.ty.as_ref().unwrap();
        let ty2 = expr2.ty.as_ref().unwrap();
        if ty1 == ty2 {
            ty1.clone()
        } else if expr1.is_null_ptr_const() {
            ty2.clone()
        } else if expr2.is_null_ptr_const() {
            ty1.clone()
        } else {
            self.context.report_error_message("Expression has incompatible types".to_string());
            ty1.clone()
        }
    }


    fn resolve_declaration(&mut self, declaration: ast::Declaration) -> ast::Declaration {
        match declaration {
            ast::Declaration::Var(d) => {
                ast::Declaration::Var(self.resolve_local_var_declaration(d))
            }
            ast::Declaration::Fn(d) => {
                ast::Declaration::Fn(self.resolve_fn_declaration(d))
            }
        }
    }
    
    fn resolve_file_var_declaration(&mut self, declaration: ast::VariableDeclaration) -> ast::VariableDeclaration {
        let mut init = match &declaration.expr {
            Some(e) => {
                // TODO: Handle
                match &e.expr {
                    ast::ExprNode::Constant(v) => {
                        if declaration.ty.is_pointer() && !v.is_zero() {
                            self.context.report_error_message(format!(
                                "File variable '{}' of pointer type can only be set to 0",
                                &declaration.name
                            ));
                        }
                        InitialValue::Init(symbols::const_to_static_init(declaration.ty.clone(), v))
                    }
                    _ => {
                        self.context.report_error_message(format!(
                            "Non-constant initializer for file variable '{}'",
                            &declaration.name
                        ));
                        InitialValue::None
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
            if e.symbol_type != declaration.ty {
                self.context.report_error_message(format!(
                    "Redeclaration of variable '{}' is not the same type",
                    &declaration.name
                ));
            } else if let SymbolAttr::VarStatic { initial_value, global } = &mut e.attr {
                if declaration.storage.is_some_and(|s| matches!(s, ast::StorageClass::Extern)) {
                    is_global = *global;
                } else if is_global != *global {
                    self.context.report_error_message(format!(
                        "Conflicting variable linkage for '{}'",
                        &declaration.name
                    ));
                    return declaration;
                }
                if matches!(initial_value, InitialValue::Init(_)) {
                    if matches!(init, InitialValue::Init(_)) {
                        self.context.report_error_message(format!(
                            "Conflicting initializers for file scope variable '{}'",
                            &declaration.name
                        ));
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
                symbol_type: declaration.ty.clone(),
                attr: SymbolAttr::VarStatic { initial_value: init, global: is_global } 
            },
        );
        declaration 
    }

    fn resolve_local_var_declaration(&mut self, mut declaration: ast::VariableDeclaration) -> ast::VariableDeclaration {
        match declaration.storage {
            Some(ast::StorageClass::Extern) => {
                if declaration.expr.is_some() {
                    self.context.report_error_message(format!(
                        "Initializers not allowed on local extern variable '{}'",
                        &declaration.name
                    ));
                } else if let Some(e) = self.symbols.get_mut(&declaration.name) {
                    if e.symbol_type != declaration.ty {
                        self.context.report_error_message(format!(
                            "Mismatched types for variable '{}'",
                            &declaration.name
                        ));
                    }
                } else {
                    self.symbols.insert(
                        declaration.name.clone(),
                        SymbolEntry {
                            symbol_type: declaration.ty.clone(),
                            attr: SymbolAttr::VarStatic { initial_value: InitialValue::None, global: true }
                        },
                    );
                }
                declaration
            }
            Some(ast::StorageClass::Static) => {
                let init = match &declaration.expr {
                    Some(e) => {
                        match &e.expr {
                            ast::ExprNode::Constant(v) => {
                                InitialValue::Init(symbols::const_to_static_init(declaration.ty.clone(), v))
                            }
                            _ => {
                                self.context.report_error_message(format!(
                                    "Non-constant initializer on local static variable '{}'",
                                    &declaration.name
                                ));
                                return declaration;
                            } 
                        }
                    }
                    None => {
                        // TODO??
                        InitialValue::Init(StaticInit::Int(0))
                    },
                };
                self.symbols.insert(
                    declaration.name.clone(),
                    SymbolEntry {
                        symbol_type: declaration.ty.clone(),
                        attr: SymbolAttr::VarStatic { initial_value: init, global: false }
                    },
                );
                declaration
            }
            None => {
                self.symbols.insert(
                    declaration.name.clone(),
                    SymbolEntry {
                        symbol_type: declaration.ty.clone(),
                        attr: SymbolAttr::VarLocal
                    },
                );
                
                declaration.expr = declaration.expr.map(|e| {
                    let e = self.resolve_expr(e);
                    self.convert_by_assignment(e, declaration.ty.clone())
                });
                declaration
            }
        } 
    }

    fn resolve_fn_declaration(&mut self, mut declaration: ast::FnDeclaration) -> ast::FnDeclaration {
        let fn_type = Type::Fn(Box::new(declaration.ty.clone()));

        let mut is_global = !declaration.storage.is_some_and(|s| matches!(s, ast::StorageClass::Static));
        if let Some(e) = self.symbols.get_mut(&declaration.id) {
            if e.symbol_type != fn_type {
                self.context.report_error_message(format!(
                    "Incompatible function declaration for '{}'",
                    &declaration.id
                ));
                return declaration;
            }
            if let SymbolAttr::Fn { defined, global } = &mut e.attr {
                if declaration.body.is_some() {
                    if *defined {
                        self.context.report_error_message(format!(
                            "Function {} is already defined",
                            &declaration.id
                        ));
                        return declaration;
                    }
                    *defined = true;
                }
                if *global && !is_global {
                    self.context.report_error_message(format!(
                        "Static definition of function '{}' after non-static definition",
                        &declaration.id
                    ));
                    return declaration;
                }
                is_global = *global;
            } else {
                unreachable!()
            }
            if let Some(body) = declaration.body {
                for p in declaration.params.iter().enumerate() {
                    self.symbols.insert(
                        p.1.clone(),
                        SymbolEntry {
                            symbol_type: declaration.ty.params[p.0].clone(),
                            attr: SymbolAttr::VarLocal
                        },
                    );
                }
                self.current_fn = Some(declaration.id.clone());
                declaration.body = Some(self.resolve_block(body));
                self.current_fn = None;
            }
            declaration
        } else {
            self.symbols.insert(
                declaration.id.clone(),
                SymbolEntry {
                    symbol_type: fn_type,
                    attr: SymbolAttr::Fn { defined: declaration.body.is_some(), global: is_global }
                },
            );
            for p in declaration.params.iter().enumerate() {
                self.symbols.insert(
                    p.1.clone(),
                    SymbolEntry {
                        symbol_type: declaration.ty.params[p.0].clone(),
                        attr: SymbolAttr::VarLocal
                    },
                );
            }
            if let Some(body) = declaration.body {
                self.current_fn = Some(declaration.id.clone());
                declaration.body = Some(self.resolve_block(body));
                self.current_fn = None;
            }
            declaration
        }
    }

    fn resolve_block(&mut self, mut block: ast::Block) -> ast::Block {
        block.items = block.items.into_iter().map(|b| {
            match b {
                ast::BlockItem::Declaration(d) => {
                    ast::BlockItem::Declaration(self.resolve_declaration(d))
                }
                ast::BlockItem::Stmt(s) => {
                    ast::BlockItem::Stmt(self.resolve_stmt(s))
                }
            }
        }).collect();
        block
    }

    fn resolve_stmt(&mut self, stmt: ast::Stmt) -> ast::Stmt {
        match stmt {
            ast::Stmt::Expr(e) => {
                ast::Stmt::Expr(self.resolve_expr(e))
            }
            ast::Stmt::Return(e) => {
                let ty = self.symbols.get(self.current_fn.as_ref().unwrap()).unwrap().symbol_type.clone();
                let ty = if let Type::Fn(f) = ty {
                    f.ret
                } else {
                    unreachable!()
                };
                let ret = self.resolve_expr(e);
                ast::Stmt::Return(self.convert_by_assignment(ret, ty))
            }
            ast::Stmt::If(c, t, e) => {
                let c = self.resolve_expr(c);
                let t = self.resolve_stmt(*t);
                let e = e.map(|e| {
                    Box::new(self.resolve_stmt(*e))
                });
                ast::Stmt::If(c, Box::new(t), e)
            }
            ast::Stmt::Compound(b) => {
                ast::Stmt::Compound(self.resolve_block(b))
            }
            ast::Stmt::Null => {stmt}
            ast::Stmt::Break(_) => {stmt}
            ast::Stmt::Continue(_) => {stmt}
            ast::Stmt::While(cond, body, label) => {
                let cond = self.resolve_expr(cond);
                let body = self.resolve_stmt(*body);
                ast::Stmt::While(cond, Box::new(body), label)
            }
            ast::Stmt::DoWhile(body, cond, label) => {
                let body = self.resolve_stmt(*body);
                let cond = self.resolve_expr(cond);
                ast::Stmt::DoWhile(Box::new(body), cond, label)
            }
            ast::Stmt::For(init, cond, post, body, label) => {
                let init = match init {
                    ast::ForInit::Declaration(d) => {
                        if d.storage.is_some() {
                            self.context.report_error_message(format!(
                                "For init declaration '{}' cannot have static or extern specifiers",
                                &d.name
                            ));
                        }
                        ast::ForInit::Declaration(self.resolve_local_var_declaration(d))
                    }
                    ast::ForInit::Expression(e) => {
                        if let Some(e) = e {
                            ast::ForInit::Expression(Some(self.resolve_expr(e)))
                        } else {
                            ast::ForInit::Expression(None)
                        }
                    }
                };

                let cond = cond.map(|e| self.resolve_expr(e));
                let post = post.map(|e| self.resolve_expr(e));
                let body = self.resolve_stmt(*body);
                ast::Stmt::For(init, cond, post, Box::new(body), label)
            }
            ast::Stmt::Goto(_) => {stmt}
            ast::Stmt::Label(label, stmt) => {
                let stmt = self.resolve_stmt(*stmt);
                ast::Stmt::Label(label, Box::new(stmt))
            }
            ast::Stmt::DefaultLabel(label, stmt) => {
                let stmt = self.resolve_stmt(*stmt);
                ast::Stmt::DefaultLabel(label, Box::new(stmt))
            }
            ast::Stmt::CaseLabel(label, expr, stmt) => {
                let stmt = self.resolve_stmt(*stmt);
                ast::Stmt::CaseLabel(label, expr, Box::new(stmt))
            }
            ast::Stmt::Switch(expr, stmt, label, map) => {
                let expr = self.resolve_expr(expr);
                let stmt = self.resolve_stmt(*stmt);
                ast::Stmt::Switch(expr, Box::new(stmt), label, map)
            }
        }
    }

    fn convert_to(expr: ast::Expr, ty: Type) -> ast::Expr {
        if expr.ty.as_ref().unwrap() == &ty {
            return expr; 
        }
        ast::Expr::new_ty(ast::ExprNode::Cast(ty.clone(), Box::new(expr)), ty)
    }

    // fn convert_to_implicit(&self, expr: ast::Expr, ty: Type) -> ast::Expr {
    //     let expr_ty = expr.ty.as_ref().unwrap();
    //     if expr_ty == &ty {
    //         return expr; 
    //     }
    //     if expr_ty.is_pointer() ^ ty.is_pointer() {
    //         self.context.report_error_message("Cannot implictly convert between pointer and int".to_string());   
    //     }
    //     ast::Expr::new_ty(ast::ExprNode::Cast(ty.clone(), Box::new(expr)), ty)
    // }

    pub fn convert_by_assignment(&self, expr: ast::Expr, target_ty: Type) -> ast::Expr {
        let ety = expr.ty.as_ref().unwrap();
        if ety == &target_ty {
            expr
        } else if ety.is_arithmetic() && target_ty.is_arithmetic() {
            Self::convert_to(expr, target_ty)
        } else if expr.is_null_ptr_const() && target_ty.is_pointer() {
            Self::convert_to(expr, target_ty)
        } else {
            self.context.report_error_message("Cannot convert type for assignment".to_string());
            expr
        }
    }

    fn resolve_expr(&mut self, expr: ast::Expr) -> ast::Expr {
        match expr.expr {
            ast::ExprNode::Constant(v) => {
                let ty = match v {
                    ast::Const::Int(_) => Type::Int,
                    ast::Const::Long(_) => Type::Long,
                    ast::Const::UInt(_) => Type::UInt,
                    ast::Const::ULong(_) => Type::ULong,
                    ast::Const::Double(_) => Type::Double,
                };
                ast::Expr::new_ty(ast::ExprNode::Constant(v), ty)
            }
            ast::ExprNode::Var(var) => {
                let sym = self.symbols.get(&var).unwrap();
                if matches!(sym.symbol_type, Type::Fn(_)) {
                    self.context.report_error_message(format!("Function used as a variable '{}'", var));
                }
                ast::Expr::new_ty(ast::ExprNode::Var(var), sym.symbol_type.clone())
            }
            ast::ExprNode::Assignment(op, left, right) => {
                let left = self.resolve_expr(*left);
                let right = self.resolve_expr(*right);

                if !left.is_lvalue() {
                    self.context.report_error_message(
                        "Cannot assignment to non-lvalue".to_string(),
                    );
                }

                if matches!(op, ast::AssignmentOp::Remainder | ast::AssignmentOp::BitAnd | ast::AssignmentOp::BitOr | ast::AssignmentOp::ShiftLeft | ast::AssignmentOp::ShiftRight | ast::AssignmentOp::Xor) && (left.ty.as_ref().unwrap().is_double() | right.ty.as_ref().unwrap().is_double()) {
                    self.context.report_error_message(
                        "Cannot use assignment operator with double values".to_string(),
                    );
                }
                if matches!(op, ast::AssignmentOp::Multiply | ast::AssignmentOp::Divide | ast::AssignmentOp::Remainder | ast::AssignmentOp::BitAnd | ast::AssignmentOp::BitOr | ast::AssignmentOp::ShiftLeft | ast::AssignmentOp::ShiftRight | ast::AssignmentOp::Xor) && (left.ty.as_ref().unwrap().is_pointer() || right.ty.as_ref().unwrap().is_pointer()) {
                    self.context.report_error_message(
                        "Cannot use assignment operator with pointer values".to_string(),
                    );
                }
                let ty = left.ty.clone().unwrap();
                if left.ty == right.ty {
                    ast::Expr::new_ty(ast::ExprNode::Assignment(op, Box::new(left), Box::new(right)), ty)
                } else if op == ast::AssignmentOp::Copy {
                    let right = self.convert_by_assignment(right, ty.clone());
                    ast::Expr::new_ty(ast::ExprNode::Assignment(ast::AssignmentOp::Copy, Box::new(left), Box::new(right)), ty)
                } else {
                    // Can't do type conversion here as we would duplicate the left expression twice
                    // Will do in tacky generation 
                    ast::Expr::new_ty(ast::ExprNode::Assignment(op, Box::new(left), Box::new(right)), ty)
                }
            }
            ast::ExprNode::Binary(op @ (ast::BinaryOp::Equal | ast::BinaryOp::NotEqual), left, right) => {
                let left = self.resolve_expr(*left);
                let right = self.resolve_expr(*right);

                let left_ty = left.ty.as_ref().unwrap();
                let right_ty = right.ty.as_ref().unwrap();
                let common_ty = if left_ty.is_pointer() || right_ty.is_pointer() {
                    self.common_ptr_type(&left, &right)
                } else {
                    left_ty.common_type(right_ty)
                };
                
                let left = Self::convert_to(left, common_ty.clone());
                let right = Self::convert_to(right, common_ty.clone());
                ast::Expr::new_ty(ast::ExprNode::Binary(op, Box::new(left), Box::new(right)), Type::Int)
            }
            ast::ExprNode::Binary(op, left, right) => {
                // TODO: Shift types and others may be different
                let left = self.resolve_expr(*left);
                let right = self.resolve_expr(*right);

                if matches!(op, ast::BinaryOp::Remainder | ast::BinaryOp::BitAnd | ast::BinaryOp::BitOr | ast::BinaryOp::ShiftLeft | ast::BinaryOp::ShiftRight | ast::BinaryOp::Xor) && (left.ty.as_ref().unwrap() == &Type::Double || right.ty.as_ref().unwrap() == &Type::Double) {
                    self.context.report_error_message(
                        "Cannot use operator with double values".to_string(),
                    );
                }
                if matches!(op, ast::BinaryOp::Remainder | ast::BinaryOp::Multiply | ast::BinaryOp::Divide | ast::BinaryOp::ShiftLeft | ast::BinaryOp::ShiftRight | ast::BinaryOp::Xor | ast::BinaryOp::BitOr | ast::BinaryOp::BitAnd) && (left.ty.as_ref().unwrap().is_pointer() || right.ty.as_ref().unwrap().is_pointer()) {
                    self.context.report_error_message(
                        "Cannot use operator on pointer values".to_string(),
                    );
                }

                if matches!(op, ast::BinaryOp::And | ast::BinaryOp::Or) {
                    return ast::Expr::new_ty(ast::ExprNode::Binary(op, Box::new(left), Box::new(right)), Type::Int);
                } else if matches!(op, ast::BinaryOp::ShiftLeft | ast::BinaryOp::ShiftRight) {
                    let ty = left.ty.clone().unwrap(); 
                    return ast::Expr::new_ty(ast::ExprNode::Binary(op, Box::new(left), Box::new(right)), ty);
                }

                let left_ty = left.ty.as_ref().unwrap();
                let right_ty = right.ty.as_ref().unwrap();
                let common_ty = left_ty.common_type(right_ty);
                
                let left = Self::convert_to(left, common_ty.clone());
                let right = Self::convert_to(right, common_ty.clone());
                let ty = if matches!(op, ast::BinaryOp::Add | ast::BinaryOp::Subtract | ast::BinaryOp::Divide | ast::BinaryOp::Multiply | ast::BinaryOp::Remainder | ast::BinaryOp::BitAnd | ast::BinaryOp::BitOr | ast::BinaryOp::Xor) {
                    common_ty
                } else {
                    Type::Int
                };
                ast::Expr::new_ty(ast::ExprNode::Binary(op, Box::new(left), Box::new(right)), ty)
            }
            ast::ExprNode::Unary(op @ (ast::UnaryOp::IncrementPre | ast::UnaryOp::IncrementPost | ast::UnaryOp::DecrementPre | ast::UnaryOp::DecrementPost), src) => {
                let src = self.resolve_expr(*src);
                if !src.is_lvalue() {
                    self.context.report_error_message(
                        "Cannot use increment/decrement operator on non-lvalue".to_string(),
                    );
                }
                let ty = src.ty.clone().unwrap();
                ast::Expr::new_ty(ast::ExprNode::Unary(op, Box::new(src)), ty)
            }
            ast::ExprNode::Unary(op, src) => {
                let src = self.resolve_expr(*src);
                if op == ast::UnaryOp::Complement && src.ty.as_ref().unwrap().is_double() {
                    self.context.report_error_message(
                        "Cannot use complement operator on double value".to_string(),
                    );
                }
                if matches!(op, ast::UnaryOp::Complement | ast::UnaryOp::Negate) && src.ty.as_ref().unwrap().is_pointer() {
                    self.context.report_error_message(
                        "Cannot use operator on pointer".to_string(),
                    );
                }
                let ty = match op {
                    ast::UnaryOp::Not => Type::Int,
                    _ => src.ty.clone().unwrap()
                };
                ast::Expr::new_ty(ast::ExprNode::Unary(op, Box::new(src)), ty)
            }
            ast::ExprNode::Conditional(c, t, e) => {
                let c = self.resolve_expr(*c);
                let t = self.resolve_expr(*t);
                let e = self.resolve_expr(*e);

                let t_ty = t.ty.as_ref().unwrap();
                let e_ty = e.ty.as_ref().unwrap();
                let common_ty = if t_ty.is_pointer() || e_ty.is_pointer() {
                    self.common_ptr_type(&t, &e)
                } else {
                    t_ty.common_type(e_ty)
                };
                
                let t = Self::convert_to(t, common_ty.clone());
                let e = Self::convert_to(e, common_ty.clone());
                ast::Expr::new_ty(ast::ExprNode::Conditional(Box::new(c), Box::new(t), Box::new(e)), common_ty)
            }
            ast::ExprNode::FunctionCall(f, args) => {
                let symbol_type = self.symbols.get(&f).unwrap().symbol_type.clone();
                match symbol_type {
                    Type::Fn(fn_ty) => {
                        if fn_ty.params.len() != args.len() {
                            self.context.report_error_message(format!(
                                "Function '{}' called with the wrong number of arguments, {} expected, {} used",
                                f,
                                fn_ty.params.len(),
                                args.len(),
                            ));
                        }
                        let mut new_args = vec![];
                        for a in args.into_iter().enumerate() {
                            let arg = self.resolve_expr(a.1);
                            let arg = self.convert_by_assignment(arg, fn_ty.params[a.0].clone());
                            new_args.push(arg);
                        }
                        ast::Expr::new_ty(ast::ExprNode::FunctionCall(f, new_args), fn_ty.ret)
                    }
                    _ => {
                        self.context
                            .report_error_message(format!("Variable used as a function '{}'", f));
                        // TODO: May cause more error...
                        ast::Expr::new_ty(ast::ExprNode::FunctionCall(f, args), Type::Int)
                    }
                }
            }
            ast::ExprNode::Cast(t, e) => {
                let e = self.resolve_expr(*e);
                if (t.is_double() && e.ty.as_ref().unwrap().is_pointer()) || (e.ty.as_ref().unwrap().is_double() && t.is_pointer()) {
                    self.context
                        .report_error_message("Cannot cast between double and pointer".to_string());
                }
                ast::Expr::new_ty(ast::ExprNode::Cast(t.clone(), Box::new(e)), t)
            }
            ast::ExprNode::Dereference(e) => {
                let e = self.resolve_expr(*e);
                let inner_ty = if let Type::Pointer(p) = e.ty.clone().unwrap() {
                    *p
                } else {
                    self.context
                        .report_error_message("Cannot dereference non-pointer type".to_string());
                    e.ty.clone().unwrap()
                };
                ast::Expr::new_ty(ast::ExprNode::Dereference(Box::new(e)), inner_ty)
            }
            ast::ExprNode::AddrOf(e) => {
                if !e.is_lvalue() {
                    self.context
                        .report_error_message("Cannot take address of non-lvalue".to_string());
                }
                let e = self.resolve_expr(*e);
                let ty = Type::Pointer(Box::new(e.ty.clone().unwrap()));
                ast::Expr::new_ty(ast::ExprNode::AddrOf(Box::new(e)), ty)
            }
        }
    }
}
