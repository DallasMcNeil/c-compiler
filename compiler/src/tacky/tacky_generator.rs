use crate::semantic_analysis::symbols;
use super::tacky;
use crate::semantic_analysis::types::Type;
use crate::parser::ast;
use crate::context::Context;

pub fn generate(context: &mut Context, ast: &ast::Program) -> tacky::Program {
    let mut generator = TackyGeneratorState {
        context,
        current_instructions: vec![],
    };
    generator.generate_program(ast)
}

struct TackyGeneratorState<'a> {
    context: &'a mut Context,
    current_instructions: Vec<tacky::Instruction>,
}

#[derive(Clone)]
enum ExprResult {
    Plain(tacky::Value),
    Dereferenced(tacky::Value),
}

impl<'a> TackyGeneratorState<'a> {
    fn emit_instruction(&mut self, instruction: tacky::Instruction) {
        self.current_instructions.push(instruction);
    }

    fn make_temporary(&mut self, ty: Type) -> tacky::Value {
        let id = self.context.unique_number();
        let name = format!("temp.{}", id);
        self.context.symbols.insert(name.clone(), symbols::SymbolEntry { 
            symbol_type: ty, 
            attr: symbols::SymbolAttr::VarLocal 
        });
        tacky::Value::Var(name)
    }

    fn make_label(&mut self, debug_name: &str) -> String {
        let id = self.context.unique_number();
        let name = format!("{}.{}", id, debug_name);
        name
    }

    fn one_const(ty: &Type) -> tacky::Value {
        tacky::Value::Constant(match ty {
            Type::Int => ast::Const::Int(1),
            Type::Long => ast::Const::Long(1),
            Type::UInt => ast::Const::UInt(1),
            Type::ULong => ast::Const::ULong(1),
            Type::Double => ast::Const::Double(1.0),
            Type::Fn(_) | Type::Pointer(_) => unreachable!()
        })
    }

    fn generate_program(&mut self, ast: &ast::Program) -> tacky::Program {
        let fns = ast
            .decls
            .iter()
            .flat_map(|f| match f {
                ast::Declaration::Fn(f) => self.generate_fn_declaration(f),
                ast::Declaration::Var(_) => None
            })
            .collect();
        let vars = self.context.symbols.iter().flat_map(|v| {
            if let symbols::SymbolAttr::VarStatic { initial_value, global } = &v.1.attr {
                match initial_value {
                    symbols::InitialValue::Init(i) => {
                        Some(tacky::StaticVariable {
                            id: v.0.clone(),
                            global: *global,
                            ty: v.1.symbol_type.clone(),
                            init: i.clone()
                        })
                    }
                    symbols::InitialValue::Tentative => {
                        let init = match v.1.symbol_type {
                            Type::Int => symbols::StaticInit::Int(0),
                            Type::Long => symbols::StaticInit::Long(0),
                            Type::UInt => symbols::StaticInit::UInt(0),
                            Type::ULong => symbols::StaticInit::ULong(0),
                            Type::Double => symbols::StaticInit::Double(0.0),
                            Type::Pointer(_) => symbols::StaticInit::ULong(0), // TODO May be incorrect
                            Type::Fn(_) => unreachable!()
                        };
                        Some(tacky::StaticVariable {
                            id: v.0.clone(),
                            global: *global,
                            ty: v.1.symbol_type.clone(),
                            init
                        })
                    }
                    symbols::InitialValue::None => {
                        None
                    }
                }
            } else {
                None
            }
        }).collect();
        tacky::Program { fns, vars }
    }

    fn generate_fn_declaration(&mut self, ast: &ast::FnDeclaration) -> Option<tacky::FnDef> {
        if let Some(body) = ast.body.as_ref() {
            self.generate_block(body);
            self.emit_instruction(tacky::Instruction::Return(tacky::Value::Constant(ast::Const::Int(0))));
            let mut instructions = vec![];
            std::mem::swap(&mut self.current_instructions, &mut instructions);
            let global = if let symbols::SymbolAttr::Fn { defined:_, global } = self.context.symbols.get(&ast.id).unwrap().attr {
                global
            } else {
                unreachable!()
            };
            Some(tacky::FnDef {
                id: ast.id.clone(),
                params: ast.params.clone(),
                instructions,
                global,
            })
        } else {
            None
        }
    }

    fn generate_block(&mut self, ast: &ast::Block) {
        for b in ast.items.iter() {
            self.generate_block_item(b);
        }
    }

    fn generate_block_item(&mut self, ast: &ast::BlockItem) {
        match ast {
            ast::BlockItem::Declaration(d) => {
                if let ast::Declaration::Var(v) = d {
                    self.generate_var_declaration(v);
                }
            }
            ast::BlockItem::Stmt(s) => {
                self.generate_stmt(s);
            }
        }
    }

    fn generate_var_declaration(&mut self, ast: &ast::VariableDeclaration) {
        if ast.storage.is_none() && let Some(e) = ast.expr.as_ref() {
            let right = self.generate_expr_and_convert(e);
            self.emit_instruction(tacky::Instruction::Copy(
                right,
                tacky::Value::Var(ast.name.clone()),
            ));
        }
    }

    fn generate_stmt(&mut self, ast: &ast::Stmt) {
        match ast {
            ast::Stmt::Expr(e) => {
                self.generate_expr(e);
            }
            ast::Stmt::Return(v) => {
                let value = self.generate_expr_and_convert(v);
                self.emit_instruction(tacky::Instruction::Return(value));
            }
            ast::Stmt::If(c, t, e) => {
                let base_label = self.make_label("IF");
                let else_label = format!("{base_label}.else");
                let end_label = format!("{base_label}.end");
                if let Some(e) = e {
                    let cond = self.generate_expr_and_convert(c);
                    self.emit_instruction(tacky::Instruction::JumpIfZero(cond, else_label.clone()));
                    self.generate_stmt(t);
                    self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                    self.emit_instruction(tacky::Instruction::Label(else_label));
                    self.generate_stmt(e);
                    self.emit_instruction(tacky::Instruction::Label(end_label));
                } else {
                    let cond = self.generate_expr_and_convert(c);
                    self.emit_instruction(tacky::Instruction::JumpIfZero(cond, end_label.clone()));
                    self.generate_stmt(t);
                    self.emit_instruction(tacky::Instruction::Label(end_label));
                }
            }
            ast::Stmt::Compound(b) => {
                self.generate_block(b);
            }
            ast::Stmt::While(cond, body, label) => {
                let continue_label = format!("{}.continue", &label);
                let break_label = format!("{}.break", &label);
                self.emit_instruction(tacky::Instruction::Label(continue_label.clone()));
                let result = self.generate_expr_and_convert(cond);
                self.emit_instruction(tacky::Instruction::JumpIfZero(result, break_label.clone()));
                self.generate_stmt(body);
                self.emit_instruction(tacky::Instruction::Jump(continue_label));
                self.emit_instruction(tacky::Instruction::Label(break_label));
            }
            ast::Stmt::DoWhile(body, cond, label) => {
                let start_label = format!("{}.start", &label);
                let continue_label = format!("{}.continue", &label);
                let break_label = format!("{}.break", &label);
                self.emit_instruction(tacky::Instruction::Label(start_label.clone()));
                self.generate_stmt(body);
                self.emit_instruction(tacky::Instruction::Label(continue_label));
                let result = self.generate_expr_and_convert(cond);
                self.emit_instruction(tacky::Instruction::JumpIfNotZero(result, start_label));
                self.emit_instruction(tacky::Instruction::Label(break_label));
            }
            ast::Stmt::For(init, cond, post, body, label) => {
                let start_label = format!("{}.start", &label);
                let continue_label = format!("{}.continue", &label);
                let break_label = format!("{}.break", &label);
                match init {
                    ast::ForInit::Declaration(d) => {
                        self.generate_var_declaration(d);
                    }
                    ast::ForInit::Expression(e) => {
                        if let Some(e) = e {
                            self.generate_expr(e);
                        }
                    }
                }
                self.emit_instruction(tacky::Instruction::Label(start_label.clone()));
                if let Some(e) = cond {
                    let result = self.generate_expr_and_convert(e);
                    self.emit_instruction(tacky::Instruction::JumpIfZero(
                        result,
                        break_label.clone(),
                    ));
                }
                self.generate_stmt(body);
                self.emit_instruction(tacky::Instruction::Label(continue_label));
                if let Some(e) = post {
                    self.generate_expr(e);
                }
                self.emit_instruction(tacky::Instruction::Jump(start_label));
                self.emit_instruction(tacky::Instruction::Label(break_label));
            }
            ast::Stmt::Break(label) => {
                let label = format!("{}.break", label);
                self.emit_instruction(tacky::Instruction::Jump(label));
            }
            ast::Stmt::Continue(label) => {
                let label = format!("{}.continue", label);
                self.emit_instruction(tacky::Instruction::Jump(label));
            }
            ast::Stmt::Goto(label) => {
                self.emit_instruction(tacky::Instruction::Jump(label.clone()));
            }
            ast::Stmt::Label(label, stmt) => {
                self.emit_instruction(tacky::Instruction::Label(label.clone()));
                self.generate_stmt(stmt);
            }
            ast::Stmt::CaseLabel(label, _, stmt) => {
                self.emit_instruction(tacky::Instruction::Label(label.clone()));
                self.generate_stmt(stmt);
            }
            ast::Stmt::DefaultLabel(label, stmt) => {
                self.emit_instruction(tacky::Instruction::Label(label.clone()));
                self.generate_stmt(stmt);
            }
            ast::Stmt::Switch(cond, body, label, cases) => {
                // Eval cond
                let result = self.generate_expr_and_convert(cond);
                let break_label = format!("{}.break", label);
                for c in cases {
                    if let Some(v) = c.0 {
                        let dst = self.make_temporary(Type::Int);
                        self.emit_instruction(tacky::Instruction::Binary(
                            tacky::BinaryOp::Equal,
                            dst.clone(),
                            result.clone(),
                            tacky::Value::Constant(v.clone().into()),
                        ));
                        self.emit_instruction(tacky::Instruction::JumpIfNotZero(dst, c.1.clone()));
                    }
                }
                if let Some(v) = cases.get(&None) {
                    self.emit_instruction(tacky::Instruction::Jump(v.clone()));
                } else {
                    self.emit_instruction(tacky::Instruction::Jump(break_label.clone()));
                }
                self.generate_stmt(body);
                self.emit_instruction(tacky::Instruction::Label(break_label));
            }
            ast::Stmt::Null => {}
        }
    }

    fn generate_expr_and_convert(&mut self, ast: &ast::Expr) -> tacky::Value {
        let ty = ast.ty.clone().unwrap();
        let result = self.generate_expr(ast);
        match result {
            ExprResult::Plain(val) => val,
            ExprResult::Dereferenced(val) => {
                let dst = self.make_temporary(ty);
                self.emit_instruction(tacky::Instruction::Load(val, dst.clone()));
                dst
            }
        }
    }

    fn generate_expr_cast(&mut self, value: tacky::Value, from_ty: &Type, to_ty: &Type) -> tacky::Value {
        if from_ty == to_ty {
            return value; 
        }
        let dst = self.make_temporary(to_ty.clone());
        if to_ty == &Type::Double && from_ty.is_unsigned_int() {
            self.emit_instruction(tacky::Instruction::UIntToDouble(value, dst.clone()));
        } else if to_ty == &Type::Double && from_ty.is_signed_int() {
            self.emit_instruction(tacky::Instruction::IntToDouble(value, dst.clone()));
        } else if from_ty == &Type::Double && to_ty.is_unsigned_int() {
            self.emit_instruction(tacky::Instruction::DoubleToUInt(value, dst.clone()));
        } else if from_ty == &Type::Double && to_ty.is_signed_int() {
            self.emit_instruction(tacky::Instruction::DoubleToInt(value, dst.clone()));
        } else if to_ty.size() == from_ty.size() {
            self.emit_instruction(tacky::Instruction::Copy(value, dst.clone()));
        } else if to_ty.size() < from_ty.size() {
            self.emit_instruction(tacky::Instruction::Truncate(value, dst.clone()));
        } else if from_ty.is_signed() {
            self.emit_instruction(tacky::Instruction::SignExtend(value, dst.clone()));
        } else {
            self.emit_instruction(tacky::Instruction::ZeroExtend(value, dst.clone()));
        }
        dst 
    }

    fn generate_expr(&mut self, ast: &ast::Expr) -> ExprResult {
        match &ast.expr {
            ast::ExprNode::Constant(value) => ExprResult::Plain(tacky::Value::Constant(value.clone())),
            ast::ExprNode::Unary(op @ (ast::UnaryOp::IncrementPre | ast::UnaryOp::IncrementPost | ast::UnaryOp::DecrementPre | ast::UnaryOp::DecrementPost), expr) =>
            {
                // TODO Something wrong here!
                let tacky_op = if matches!(op, ast::UnaryOp::IncrementPost | ast::UnaryOp::IncrementPre) {tacky::BinaryOp::Add} else {tacky::BinaryOp::Subtract};
                let var = self.generate_expr(expr);
                match var {
                    ExprResult::Plain(var) => {
                        match op {
                            ast::UnaryOp::IncrementPre | ast::UnaryOp::DecrementPre => {
                                self.emit_instruction(tacky::Instruction::Binary(
                                    tacky_op,
                                    var.clone(),
                                    var.clone(),
                                    Self::one_const(expr.ty.as_ref().unwrap()),
                                ));
                                ExprResult::Plain(var)
                            }
                            ast::UnaryOp::IncrementPost | ast::UnaryOp::DecrementPost => {
                                let temp = self.make_temporary(expr.ty.clone().unwrap());
                                self.emit_instruction(tacky::Instruction::Copy(
                                    var.clone(),
                                    temp.clone(),
                                ));
                                self.emit_instruction(tacky::Instruction::Binary(
                                    tacky_op,
                                    var.clone(),
                                    var.clone(),
                                    Self::one_const(expr.ty.as_ref().unwrap()),
                                ));
                                ExprResult::Plain(temp)
                            }
                            _ => unreachable!()
                        }
                    }
                    ExprResult::Dereferenced(ptr) => {
                        match op {
                            ast::UnaryOp::IncrementPre | ast::UnaryOp::DecrementPre => {
                                let temp = self.make_temporary(expr.ty.clone().unwrap());
                                self.emit_instruction(tacky::Instruction::Load(ptr.clone(), temp.clone()));
                                self.emit_instruction(tacky::Instruction::Binary(
                                    tacky_op,
                                    temp.clone(),
                                    temp.clone(),
                                    Self::one_const(expr.ty.as_ref().unwrap()),
                                ));
                                self.emit_instruction(tacky::Instruction::Store(temp.clone(), ptr.clone()));
                                ExprResult::Dereferenced(ptr)
                            }
                            ast::UnaryOp::IncrementPost | ast::UnaryOp::DecrementPost => {
                                let val = self.make_temporary(expr.ty.clone().unwrap());
                                let temp = self.make_temporary(expr.ty.clone().unwrap());
                                self.emit_instruction(tacky::Instruction::Load(ptr.clone(), val.clone()));
                                self.emit_instruction(tacky::Instruction::Copy(val.clone(), temp.clone()));
                                self.emit_instruction(tacky::Instruction::Binary(
                                    tacky_op,
                                    val.clone(),
                                    val.clone(),
                                    Self::one_const(expr.ty.as_ref().unwrap()),
                                ));
                                self.emit_instruction(tacky::Instruction::Store(val.clone(), ptr.clone()));
                                ExprResult::Plain(temp)
                            }
                            _ => unreachable!()
                        }
                    }
                }
            }
            ast::ExprNode::Unary(op, expr) => {
                let src = self.generate_expr_and_convert(expr);
                let ty = if *op == ast::UnaryOp::Not {
                    Type::Int
                } else {
                    expr.ty.clone().unwrap()
                };
                let dst = self.make_temporary(ty);
                let op = (*op).into();
                self.emit_instruction(tacky::Instruction::Unary(op, dst.clone(), src));
                ExprResult::Plain(dst)
            }
            ast::ExprNode::Binary(ast::BinaryOp::And, left, right) => {
                // Shortcut AND
                let dst = self.make_temporary(Type::Int);
                let base_label = self.make_label("AND");
                let false_label = format!("{base_label}.false");
                let end_label = format!("{base_label}.end");

                let left = self.generate_expr_and_convert(left);
                self.emit_instruction(tacky::Instruction::JumpIfZero(left, false_label.clone()));
                let right = self.generate_expr_and_convert(right);
                self.emit_instruction(tacky::Instruction::JumpIfZero(right, false_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(ast::Const::Int(1)),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                self.emit_instruction(tacky::Instruction::Label(false_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(ast::Const::Int(0)),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Label(end_label.clone()));
                ExprResult::Plain(dst)
            }
            ast::ExprNode::Binary(ast::BinaryOp::Or, left, right) => {
                // Shortcut OR
                let dst = self.make_temporary(Type::Int);
                let base_label = self.make_label("OR");
                let true_label = format!("{base_label}.true");
                let end_label = format!("{base_label}.end");

                let left = self.generate_expr_and_convert(left);
                self.emit_instruction(tacky::Instruction::JumpIfNotZero(left, true_label.clone()));
                let right = self.generate_expr_and_convert(right);
                self.emit_instruction(tacky::Instruction::JumpIfNotZero(right, true_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(ast::Const::Int(0)),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                self.emit_instruction(tacky::Instruction::Label(true_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(ast::Const::Int(1)),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Label(end_label.clone()));
                ExprResult::Plain(dst)
            }
            ast::ExprNode::Binary(op, left, right) => {
                let left = self.generate_expr_and_convert(left);
                let right = self.generate_expr_and_convert(right);
                let dst = self.make_temporary(ast.ty.clone().unwrap());
                let op = (*op).into();
                self.emit_instruction(tacky::Instruction::Binary(op, dst.clone(), left, right));
                ExprResult::Plain(dst)
            }
            ast::ExprNode::Assignment(op, left, right) => {
                let lty = left.ty.as_ref().unwrap();
                let rty = right.ty.as_ref().unwrap();
                let mut common_ty = lty.common_type(rty); 
                if *op == ast::AssignmentOp::ShiftLeft || *op == ast::AssignmentOp::ShiftRight {
                    // If shift, left type is the assignee
                    common_ty = lty.clone();
                } 

                let lval = self.generate_expr(left);
                let rval = self.generate_expr_and_convert(right);
                match lval.clone() {
                    ExprResult::Plain(v) => {
                        if *op == ast::AssignmentOp::Copy {
                            self.emit_instruction(tacky::Instruction::Copy(
                                rval,
                                v,
                            ));
                        } else {
                            let lval_conv = self.generate_expr_cast(v.clone(), lty, &common_ty);
                            let rval_conv = self.generate_expr_cast(rval.clone(), rty, &common_ty);
                            let op = (*op).into();
                            self.emit_instruction(tacky::Instruction::Binary(
                                op,
                                lval_conv.clone(),
                                lval_conv.clone(),
                                rval_conv,
                            ));
                            let val = self.generate_expr_cast(lval_conv, &common_ty, lty);
                            self.emit_instruction(tacky::Instruction::Copy(val, v));
                        }
                        lval
                    }
                    ExprResult::Dereferenced(ptr) => {
                        if *op == ast::AssignmentOp::Copy {
                            self.emit_instruction(tacky::Instruction::Store(rval.clone(), ptr));
                        } else {
                            let tmp = self.make_temporary(lty.clone());
                            self.emit_instruction(tacky::Instruction::Load(ptr.clone(), tmp.clone())); 

                            let lval_conv = self.generate_expr_cast(tmp, lty, &common_ty);
                            let rval_conv = self.generate_expr_cast(rval.clone(), rty, &common_ty);
                            let op = (*op).into();
                            self.emit_instruction(tacky::Instruction::Binary(
                                op,
                                lval_conv.clone(),
                                lval_conv.clone(),
                                rval_conv,
                            ));
                            let val = self.generate_expr_cast(lval_conv, &common_ty, lty);
                            self.emit_instruction(tacky::Instruction::Store(val, ptr));
                        }
                        lval
                    }
                }
            }
            ast::ExprNode::Var(v) => ExprResult::Plain(tacky::Value::Var(v.clone())),
            ast::ExprNode::Conditional(c, t, e) => {
                let base_label = self.make_label("COND");
                let false_label = format!("{base_label}.false");
                let end_label = format!("{base_label}.end");
                let result = self.make_temporary(t.ty.clone().unwrap());

                let cond = self.generate_expr_and_convert(c);
                self.emit_instruction(tacky::Instruction::JumpIfZero(cond, false_label.clone()));
                let true_result = self.generate_expr_and_convert(t);
                self.emit_instruction(tacky::Instruction::Copy(true_result, result.clone()));
                self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                self.emit_instruction(tacky::Instruction::Label(false_label));
                let false_result = self.generate_expr_and_convert(e);
                self.emit_instruction(tacky::Instruction::Copy(false_result, result.clone()));
                self.emit_instruction(tacky::Instruction::Label(end_label));
                ExprResult::Plain(result)
            }
            ast::ExprNode::FunctionCall(name, args) => {
                let mut args_tacky = vec![];
                for a in args.iter() {
                    args_tacky.push(self.generate_expr_and_convert(a));
                }
                let result = self.make_temporary(ast.ty.clone().unwrap());
                self.emit_instruction(tacky::Instruction::FnCall(
                    name.clone(),
                    args_tacky,
                    result.clone(),
                ));
                ExprResult::Plain(result)
            }
            ast::ExprNode::Cast(ty, expr) => {
                let from_ty = expr.ty.as_ref().unwrap();
                let value = self.generate_expr_and_convert(expr);
                ExprResult::Plain(self.generate_expr_cast(value, from_ty, ty))
            }
            ast::ExprNode::AddrOf(expr) => {
                let ty = expr.ty.clone().unwrap();
                let result = self.generate_expr(expr);
                match result {
                    ExprResult::Plain(v) => {
                        let dst = self.make_temporary(Type::Pointer(Box::new(ty)));
                        self.emit_instruction(tacky::Instruction::GetAddress(v, dst.clone()));
                        ExprResult::Plain(dst)
                    }
                    ExprResult::Dereferenced(ptr) => {
                        ExprResult::Plain(ptr)
                    }
                }
            }
            ast::ExprNode::Dereference(expr) => {
                let result = self.generate_expr_and_convert(expr);
                ExprResult::Dereferenced(result)
            }
        }
    }
}
