use crate::semantic_analysis::type_checking;
use crate::tacky;
use crate::{ast, context::Context};

pub fn generate(context: &Context, ast: &ast::Program) -> tacky::Program {
    let mut generator = TackyGeneratorState {
        context,
        current_instructions: vec![],
    };
    generator.generate_program(ast)
}

struct TackyGeneratorState<'a> {
    context: &'a Context,
    current_instructions: Vec<tacky::Instruction>,
}

impl<'a> TackyGeneratorState<'a> {
    fn emit_instruction(&mut self, instruction: tacky::Instruction) {
        self.current_instructions.push(instruction);
    }

    fn make_temporary(&mut self) -> tacky::Value {
        let id = self.context.unique_number();
        let name = format!("temp.{}", id);
        tacky::Value::Var(name)
    }

    fn make_label(&mut self, debug_name: &str) -> String {
        let id = self.context.unique_number();
        let name = format!("{}.{}", id, debug_name);
        name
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
            if let type_checking::SymbolAttr::VarStatic { initial_value, global } = &v.1.attr {
                match initial_value {
                    type_checking::InitialValue::Init(i) => {
                        Some(tacky::StaticVariable {
                            id: v.0.clone(),
                            global: *global,
                            init: *i
                        })
                    }
                    type_checking::InitialValue::Tentative => {
                        Some(tacky::StaticVariable {
                            id: v.0.clone(),
                            global: *global,
                            init: 0
                        })
                    }
                    type_checking::InitialValue::None => {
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
            self.emit_instruction(tacky::Instruction::Return(tacky::Value::Constant(0)));
            let mut instructions = vec![];
            std::mem::swap(&mut self.current_instructions, &mut instructions);
            let global = if let type_checking::SymbolAttr::Fn { defined:_, global } = self.context.symbols.get(&ast.id).unwrap().attr {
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
        if ast.storage.is_none() {
            if let Some(e) = ast.expr.as_ref() {
                let right = self.generate_expr(e);
                self.emit_instruction(tacky::Instruction::Copy(
                    right,
                    tacky::Value::Var(ast.name.clone()),
                ));
            }
        }
    }

    fn generate_stmt(&mut self, ast: &ast::Stmt) {
        match ast {
            ast::Stmt::Expr(e) => {
                self.generate_expr(e);
            }
            ast::Stmt::Return(v) => {
                let value = self.generate_expr(v);
                self.emit_instruction(tacky::Instruction::Return(value));
            }
            ast::Stmt::If(c, t, e) => {
                let base_label = self.make_label("IF");
                let else_label = format!("{base_label}.else");
                let end_label = format!("{base_label}.end");
                if let Some(e) = e {
                    let cond = self.generate_expr(c);
                    self.emit_instruction(tacky::Instruction::JumpIfZero(cond, else_label.clone()));
                    self.generate_stmt(t);
                    self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                    self.emit_instruction(tacky::Instruction::Label(else_label));
                    self.generate_stmt(e);
                    self.emit_instruction(tacky::Instruction::Label(end_label));
                } else {
                    let cond = self.generate_expr(c);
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
                let result = self.generate_expr(cond);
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
                let result = self.generate_expr(cond);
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
                    let result = self.generate_expr(e);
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
                let result = self.generate_expr(cond);
                let break_label = format!("{}.break", label);
                for c in cases {
                    if let Some(v) = c.0 {
                        let dst = self.make_temporary();
                        self.emit_instruction(tacky::Instruction::Binary(
                            tacky::BinaryOp::Equal,
                            dst.clone(),
                            result.clone(),
                            tacky::Value::Constant(*v),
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

    fn generate_expr(&mut self, ast: &ast::Expr) -> tacky::Value {
        match ast {
            ast::Expr::Constant(value) => tacky::Value::Constant(*value),
            ast::Expr::Unary(op, expr)
                if matches!(
                    op,
                    ast::UnaryOp::IncrementPre
                        | ast::UnaryOp::DecrementPre
                        | ast::UnaryOp::IncrementPost
                        | ast::UnaryOp::DecrementPost
                ) =>
            {
                if let ast::Expr::Var(v) = expr.as_ref() {
                    match op {
                        ast::UnaryOp::IncrementPre => {
                            self.emit_instruction(tacky::Instruction::Binary(
                                tacky::BinaryOp::Add,
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Constant(1),
                            ));
                            tacky::Value::Var(v.clone())
                        }
                        ast::UnaryOp::DecrementPre => {
                            self.emit_instruction(tacky::Instruction::Binary(
                                tacky::BinaryOp::Subtract,
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Constant(1),
                            ));
                            tacky::Value::Var(v.clone())
                        }
                        ast::UnaryOp::IncrementPost => {
                            let temp = self.make_temporary();
                            self.emit_instruction(tacky::Instruction::Copy(
                                tacky::Value::Var(v.clone()),
                                temp.clone(),
                            ));
                            self.emit_instruction(tacky::Instruction::Binary(
                                tacky::BinaryOp::Add,
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Constant(1),
                            ));
                            temp
                        }
                        ast::UnaryOp::DecrementPost => {
                            let temp = self.make_temporary();
                            self.emit_instruction(tacky::Instruction::Copy(
                                tacky::Value::Var(v.clone()),
                                temp.clone(),
                            ));
                            self.emit_instruction(tacky::Instruction::Binary(
                                tacky::BinaryOp::Subtract,
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Var(v.clone()),
                                tacky::Value::Constant(1),
                            ));
                            temp
                        }
                        _ => panic!(),
                    }
                } else {
                    panic!("Can only exprincrement/decrement a variable");
                }
            }
            ast::Expr::Unary(op, expr) => {
                let src = self.generate_expr(expr);
                let dst = self.make_temporary();
                let op = (*op).into();
                self.emit_instruction(tacky::Instruction::Unary(op, dst.clone(), src));
                dst
            }
            ast::Expr::Binary(ast::BinaryOp::And, left, right) => {
                // Shortcut AND
                let dst = self.make_temporary();
                let base_label = self.make_label("AND");
                let false_label = format!("{base_label}.false");
                let end_label = format!("{base_label}.end");

                let left = self.generate_expr(left);
                self.emit_instruction(tacky::Instruction::JumpIfZero(left, false_label.clone()));
                let right = self.generate_expr(right);
                self.emit_instruction(tacky::Instruction::JumpIfZero(right, false_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(1),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                self.emit_instruction(tacky::Instruction::Label(false_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(0),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Label(end_label.clone()));
                dst
            }
            ast::Expr::Binary(ast::BinaryOp::Or, left, right) => {
                // Shortcut OR
                let dst = self.make_temporary();
                let base_label = self.make_label("OR");
                let true_label = format!("{base_label}.true");
                let end_label = format!("{base_label}.end");

                let left = self.generate_expr(left);
                self.emit_instruction(tacky::Instruction::JumpIfNotZero(left, true_label.clone()));
                let right = self.generate_expr(right);
                self.emit_instruction(tacky::Instruction::JumpIfNotZero(right, true_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(0),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                self.emit_instruction(tacky::Instruction::Label(true_label.clone()));
                self.emit_instruction(tacky::Instruction::Copy(
                    tacky::Value::Constant(1),
                    dst.clone(),
                ));
                self.emit_instruction(tacky::Instruction::Label(end_label.clone()));
                dst
            }
            ast::Expr::Binary(op, left, right) => {
                let left = self.generate_expr(left);
                let right = self.generate_expr(right);
                let dst = self.make_temporary();
                let op = (*op).into();
                self.emit_instruction(tacky::Instruction::Binary(op, dst.clone(), left, right));
                dst
            }
            ast::Expr::Assignment(op, left, right) => {
                if let ast::Expr::Var(v) = left.as_ref() {
                    let right = self.generate_expr(right);
                    if *op == ast::AssignmentOp::Copy {
                        self.emit_instruction(tacky::Instruction::Copy(
                            right,
                            tacky::Value::Var(v.clone()),
                        ));
                    } else {
                        let op = (*op).into();
                        self.emit_instruction(tacky::Instruction::Binary(
                            op,
                            tacky::Value::Var(v.clone()),
                            tacky::Value::Var(v.clone()),
                            right,
                        ));
                    }
                    tacky::Value::Var(v.clone())
                } else {
                    panic!("Can't assign to expression that isn't a variable!");
                }
            }
            ast::Expr::Var(v) => tacky::Value::Var(v.clone()),
            ast::Expr::Conditional(c, t, e) => {
                let base_label = self.make_label("COND");
                let false_label = format!("{base_label}.false");
                let end_label = format!("{base_label}.end");
                let result = self.make_temporary();

                let cond = self.generate_expr(c);
                self.emit_instruction(tacky::Instruction::JumpIfZero(cond, false_label.clone()));
                let true_result = self.generate_expr(t);
                self.emit_instruction(tacky::Instruction::Copy(true_result, result.clone()));
                self.emit_instruction(tacky::Instruction::Jump(end_label.clone()));
                self.emit_instruction(tacky::Instruction::Label(false_label));
                let false_result = self.generate_expr(e);
                self.emit_instruction(tacky::Instruction::Copy(false_result, result.clone()));
                self.emit_instruction(tacky::Instruction::Label(end_label));
                result
            }
            ast::Expr::FunctionCall(name, args) => {
                let mut args_tacky = vec![];
                for a in args.iter() {
                    args_tacky.push(self.generate_expr(a));
                }
                let result = self.make_temporary();
                self.emit_instruction(tacky::Instruction::FnCall(
                    name.clone(),
                    args_tacky,
                    result.clone(),
                ));
                result
            }
        }
    }
}
