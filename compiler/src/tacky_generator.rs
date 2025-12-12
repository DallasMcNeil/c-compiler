use crate::tacky;
use crate::{ast, context::Context};

pub fn generate(context: &Context, ast: &ast::Program) -> tacky::Program {
    let mut generator = TackyGeneratorState {
        context,
        current_instructions: vec![],
        temporary_counter: 0,
    };
    generator.generate_program(ast)
}

struct TackyGeneratorState<'a> {
    context: &'a Context,
    current_instructions: Vec<tacky::Instruction>,
    temporary_counter: usize,
}

impl<'a> TackyGeneratorState<'a> {
    fn emit_instruction(&mut self, instruction: tacky::Instruction) {
        self.current_instructions.push(instruction);
    }

    fn make_temporary(&mut self) -> tacky::Value {
        let name = format!("temp.{}", self.temporary_counter);
        self.temporary_counter += 1;
        tacky::Value::Var(name)
    }

    fn generate_program(&mut self, ast: &ast::Program) -> tacky::Program {
        let fns = ast.fns.iter().map(|f| self.generate_fn(f)).collect();
        tacky::Program { fns }
    }

    fn generate_fn(&mut self, ast: &ast::FnDef) -> tacky::FnDef {
        let id = self.context.token_string(ast.id).to_string();
        self.generate_stmt(&ast.body);
        let mut instructions = vec![];
        std::mem::swap(&mut self.current_instructions, &mut instructions);
        tacky::FnDef { id, instructions }
    }

    fn generate_stmt(&mut self, ast: &ast::Stmt) {
        match ast {
            ast::Stmt::Return(v) => {
                let value = self.generate_expr(v);
                self.emit_instruction(tacky::Instruction::Return(value));
            }
        }
    }

    fn generate_expr(&mut self, ast: &ast::Expr) -> tacky::Value {
        match ast {
            ast::Expr::Constant(value) => tacky::Value::Constant(*value),
            ast::Expr::Unary(op, expr) => {
                let src = self.generate_expr(expr);
                let dst = self.make_temporary();
                let op = (*op).into();
                self.emit_instruction(tacky::Instruction::Unary(op, dst.clone(), src));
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
        }
    }
}
