use std::collections::HashMap;

use crate::assembly::{Instruction, Operand, Reg};
use crate::semantic_analysis::type_checking;
use crate::{assembly, context::Context, tacky};

pub fn generate(context: &Context, tacky: tacky::Program) -> assembly::Program {
    let mut state = AssemblyGeneratorState { context };
    state.generate(tacky)
}

struct AssemblyGeneratorState<'a> {
    context: &'a Context,
}

impl<'a> AssemblyGeneratorState<'a> {
    const ARG_REGISTERS: [Reg; 6] = [Reg::DI, Reg::SI, Reg::DX, Reg::CX, Reg::R8, Reg::R9];

    fn generate(&mut self, tacky: tacky::Program) -> assembly::Program {
        let mut program = self.generate_program(tacky);
        self.replace_pseudoregisters(&mut program);
        self.fix_instructions(&mut program);
        program
    }

    fn is_function_global(&self, name: &String) -> bool {
        if let type_checking::SymbolAttr::Fn { defined:_, global } = self.context.symbols.get(name).unwrap().attr {
            global
        } else {
            false
        }
    }

    fn generate_program(&self, tacky: tacky::Program) -> assembly::Program {
        let fns = tacky.fns.into_iter().map(|f| self.generate_fn(f)).collect();
        let vars = tacky.vars.into_iter().map(|v|
            assembly::StackVar {
                name: v.id,
                global: v.global,
                init: v.init         
            }
        ).collect();
        assembly::Program { fns, vars }
    }

    fn generate_fn(&self, ast: tacky::FnDef) -> assembly::FnDef {
        let mut instructions = vec![];
        let (reg_params, stack_params) = ast
            .params
            .split_at_checked(Self::ARG_REGISTERS.len())
            .unwrap_or((ast.params.as_slice(), &[]));
        for r in reg_params.iter().enumerate() {
            instructions.push(Instruction::Mov(
                Operand::Reg(Self::ARG_REGISTERS[r.0]),
                Operand::Pseudo(r.1.clone()),
            ));
        }
        for s in stack_params.iter().enumerate() {
            instructions.push(Instruction::Mov(
                Operand::Stack(((s.0 + 2) as i32) * 8),
                Operand::Pseudo(s.1.clone()),
            ));
        }
        for i in ast.instructions {
            match i {
                tacky::Instruction::Unary(op, dst, src) => {
                    match op {
                        tacky::UnaryOp::Complement => {
                            instructions.push(Instruction::Mov(src.into(), dst.clone().into()));
                            instructions
                                .push(Instruction::Unary(assembly::UnaryOp::Not, dst.into()));
                        }
                        tacky::UnaryOp::Negate => {
                            instructions.push(Instruction::Mov(src.into(), dst.clone().into()));
                            instructions
                                .push(Instruction::Unary(assembly::UnaryOp::Neg, dst.into()));
                        }
                        tacky::UnaryOp::Not => {
                            instructions.push(Instruction::Cmp(Operand::Imm(0), src.into()));
                            instructions
                                .push(Instruction::Mov(Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::E, dst.into()));
                        }
                    };
                }
                tacky::Instruction::Return(src) => {
                    instructions.push(Instruction::Mov(src.into(), Operand::Reg(Reg::AX)));
                    instructions.push(Instruction::Ret);
                }
                tacky::Instruction::Binary(op, dst, left, right) => {
                    match op {
                        tacky::BinaryOp::Add => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Add,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Subtract => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Sub,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Multiply => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Mul,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::BitAnd => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::And,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::BitOr => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Or,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Xor => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Xor,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::ShiftLeft => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Sal,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::ShiftRight => {
                            instructions.push(Instruction::Mov(left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Sar,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Divide => {
                            instructions.push(Instruction::Mov(left.into(), Operand::Reg(Reg::AX)));
                            instructions.push(Instruction::Cdq);
                            instructions.push(Instruction::Idiv(right.into()));
                            instructions.push(Instruction::Mov(Operand::Reg(Reg::AX), dst.into()));
                        }
                        tacky::BinaryOp::Remainder => {
                            instructions.push(Instruction::Mov(left.into(), Operand::Reg(Reg::AX)));
                            instructions.push(Instruction::Cdq);
                            instructions.push(Instruction::Idiv(right.into()));
                            instructions.push(Instruction::Mov(Operand::Reg(Reg::DX), dst.into()));
                        }
                        tacky::BinaryOp::Equal => {
                            instructions.push(Instruction::Cmp(right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::E, dst.into()));
                        }
                        tacky::BinaryOp::NotEqual => {
                            instructions.push(Instruction::Cmp(right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::NE, dst.into()));
                        }
                        tacky::BinaryOp::LessThan => {
                            instructions.push(Instruction::Cmp(right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::L, dst.into()));
                        }
                        tacky::BinaryOp::LessOrEqual => {
                            instructions.push(Instruction::Cmp(right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::LE, dst.into()));
                        }
                        tacky::BinaryOp::MoreThan => {
                            instructions.push(Instruction::Cmp(right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::G, dst.into()));
                        }
                        tacky::BinaryOp::MoreOrEqual => {
                            instructions.push(Instruction::Cmp(right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::GE, dst.into()));
                        }
                    };
                }
                tacky::Instruction::Jump(label) => instructions.push(Instruction::Jmp(label)),
                tacky::Instruction::JumpIfZero(value, label) => {
                    instructions.push(Instruction::Cmp(Operand::Imm(0), value.into()));
                    instructions.push(Instruction::JmpCc(assembly::ConditionCode::E, label));
                }
                tacky::Instruction::JumpIfNotZero(value, label) => {
                    instructions.push(Instruction::Cmp(Operand::Imm(0), value.into()));
                    instructions.push(Instruction::JmpCc(assembly::ConditionCode::NE, label));
                }
                tacky::Instruction::Copy(src, dst) => {
                    instructions.push(Instruction::Mov(src.into(), dst.into()));
                }
                tacky::Instruction::Label(label) => {
                    instructions.push(Instruction::Label(label));
                }
                tacky::Instruction::FnCall(name, args, result) => {
                    let (reg_args, stack_args) = args
                        .split_at_checked(Self::ARG_REGISTERS.len())
                        .unwrap_or((args.as_slice(), &[]));
                    // Calculate required stack padding
                    let stack_padding = (stack_args.len() % 2) * 8;
                    if stack_padding > 0 {
                        instructions.push(Instruction::AllocateStack(stack_padding as i32));
                    }

                    for r in reg_args.iter().enumerate() {
                        instructions.push(Instruction::Mov(
                            r.1.clone().into(),
                            Operand::Reg(Self::ARG_REGISTERS[r.0]),
                        ));
                    }
                    for r in stack_args.iter().rev() {
                        match r.clone().into() {
                            o if matches!(o, Operand::Imm(_) | Operand::Reg(_)) => {
                                instructions.push(Instruction::Push(o))
                            }
                            o => {
                                instructions.push(Instruction::Mov(o, Operand::Reg(Reg::AX)));
                                instructions.push(Instruction::Push(Operand::Reg(Reg::AX)));
                            }
                        }
                    }

                    if self.is_function_global(&name) {
                        instructions.push(Instruction::Call(name));
                    } else {
                        instructions.push(Instruction::Call(format!("{}@PLT", name)));
                    }

                    let bytes_to_remove = 8 * stack_args.len() + stack_padding;
                    if bytes_to_remove > 0 {
                        instructions.push(Instruction::DeallocateStack(bytes_to_remove as i32));
                    }

                    instructions.push(Instruction::Mov(Operand::Reg(Reg::AX), result.into()));
                }
            }
        }

        let global = self.is_function_global(&ast.id); 
        assembly::FnDef {
            name: ast.id,
            stack_size: ast.params.len() as i32 * 8,
            instructions,
            global,
        }
    }

    fn replace_pseudoregisters(&mut self, program: &mut assembly::Program) {
        for f in program.fns.iter_mut() {
            let mut allocations = HashMap::<String, i32>::new();
            let mut replace = |operand: &mut Operand| {
                if let Operand::Pseudo(n) = operand {
                    if let Some(s) = self.context.symbols.get(n) {
                        if let type_checking::SymbolAttr::VarStatic { initial_value:_, global:_ } = s.attr {
                            *operand = Operand::Data(n.clone());
                            return;
                        }
                    }
                    match allocations.get(n) {
                        None => {
                            f.stack_size += 4;
                            allocations.insert(n.clone(), -f.stack_size);
                            *operand = Operand::Stack(-f.stack_size)
                        }
                        Some(v) => *operand = Operand::Stack(*v),
                    }
                }
            };
            for i in f.instructions.iter_mut() {
                match i {
                    Instruction::AllocateStack(_) => {}
                    Instruction::Cdq => {}
                    Instruction::Ret => {}
                    Instruction::Jmp(_) => {}
                    Instruction::JmpCc(_, _) => {}
                    Instruction::Label(_) => {}
                    Instruction::Mov(src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::Unary(_, src) => {
                        replace(src);
                    }
                    Instruction::Binary(_, src1, src2) => {
                        replace(src1);
                        replace(src2);
                    }
                    Instruction::Idiv(src) => {
                        replace(src);
                    }
                    Instruction::Cmp(src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::SetCc(_, src) => {
                        replace(src);
                    }
                    Instruction::Push(src) => {
                        replace(src);
                    }
                    Instruction::DeallocateStack(_) => {}
                    Instruction::Call(_) => {}
                }
            }
        }
    }

    fn fix_instructions(&mut self, program: &mut assembly::Program) {
        for f in program.fns.iter_mut() {
            // I hate this whole thing, must be a far better way to iter through and change contents
            let mut instructions = vec![];
            std::mem::swap(&mut instructions, &mut f.instructions);
            // Round up to nearest 16
            f.instructions
                .push(Instruction::AllocateStack((f.stack_size + 15) & !15));
            let is_mem = |o:&Operand| matches!(o, Operand::Stack(_) | Operand::Data(_));
            for i in instructions.into_iter() {
                match i {
                    // Mov can't be between stack addresses
                    Instruction::Mov(src, dst) if is_mem(&src) && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Mov(Operand::Reg(Reg::R10), dst));
                    }
                    // Cmp can't be between stack addresses
                    Instruction::Cmp(src, dst)
                        if is_mem(&src) && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Cmp(Operand::Reg(Reg::R10), dst));
                    }
                    // Divides can't use immediate values as src
                    Instruction::Idiv(src) if matches!(src, Operand::Imm(_)) => {
                        f.instructions
                            .push(Instruction::Mov(src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Idiv(Operand::Reg(Reg::R10)));
                    }
                    // Cmp can't use immediate as second src
                    Instruction::Cmp(src1, src2) if matches!(src2, Operand::Imm(_)) => {
                        f.instructions
                            .push(Instruction::Mov(src2, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Cmp(src1, Operand::Reg(Reg::R10)));
                    }
                    // Add, Sub, Or, And, Xor, operands can't both be on stack
                    Instruction::Binary(op, src, dst)
                        if (op == assembly::BinaryOp::Add
                            || op == assembly::BinaryOp::Sub
                            || op == assembly::BinaryOp::And
                            || op == assembly::BinaryOp::Or
                            || op == assembly::BinaryOp::Xor)
                            && is_mem(&src)
                            && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Binary(op, Operand::Reg(Reg::R10), dst));
                    }
                    // Sal, Sar must use CL for src if not a immediate
                    Instruction::Binary(op, src, dst)
                        if (op == assembly::BinaryOp::Sal || op == assembly::BinaryOp::Sar)
                            && !matches!(src, assembly::Operand::Imm(_)) =>
                    {
                        // TODO: What if immediate is over 255?
                        // What if value in memory/register is more than 255?
                        // I think this may break
                        f.instructions
                            .push(Instruction::Mov(src, Operand::Reg(Reg::CX)));
                        f.instructions
                            .push(Instruction::Binary(op, Operand::Reg(Reg::CX), dst));
                    }
                    // Mul must use register for destination
                    Instruction::Binary(op, src, dst)
                        if op == assembly::BinaryOp::Mul && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(src, Operand::Reg(Reg::R11)));
                        f.instructions.push(Instruction::Binary(
                            op,
                            dst.clone(),
                            Operand::Reg(Reg::R11),
                        ));
                        f.instructions
                            .push(Instruction::Mov(Operand::Reg(Reg::R11), dst));
                    }
                    i => f.instructions.push(i),
                }
            }
        }
    }
}
