use std::collections::HashMap;
use std::os::unix::raw::off_t;

use crate::assembly::{Instruction, Operand, Reg};
use crate::semantic_analysis::type_checking;
use crate::types::Type;
use crate::{symbols, types};
use crate::{assembly, context::Context, tacky};

pub fn generate(context: &mut Context, tacky: tacky::Program) -> assembly::Program {
    let mut state = AssemblyGeneratorState { context, consts: vec![] };
    state.generate(tacky)
}

struct AssemblyGeneratorState<'a> {
    context: &'a mut Context,
    consts: Vec<assembly::StaticConst>,
}

impl<'a> AssemblyGeneratorState<'a> {
    const ARG_REGISTERS: [Reg; 6] = [Reg::DI, Reg::SI, Reg::DX, Reg::CX, Reg::R8, Reg::R9];
    const SSE_ARG_REGISTERS: [Reg; 8] = [Reg::XMM0, Reg::XMM1, Reg::XMM2, Reg::XMM3, Reg::XMM4, Reg::XMM5, Reg::XMM6, Reg::XMM7 ];

    fn generate(&mut self, tacky: tacky::Program) -> assembly::Program {
        let mut program = self.generate_program(tacky);
        self.make_assembly_symbols();
        self.replace_pseudoregisters(&mut program);
        self.fix_instructions(&mut program);
        program
    }

    fn is_function_global(&self, name: &String) -> bool {
        if let symbols::SymbolAttr::Fn { defined:_, global } = self.context.symbols.get(name).unwrap().attr {
            global
        } else {
            false
        }
    }

    fn value_type(&self, value:&tacky::Value) -> Type {
        match &value {
            tacky::Value::Var(v) => {
                self.context.symbols.get(v).unwrap().symbol_type.clone()
            }
            &tacky::Value::Constant(c) => {
                match c {
                    crate::ast::Const::Int(_) => types::Type::Int,
                    crate::ast::Const::Long(_) => types::Type::Long,
                    crate::ast::Const::UInt(_) => types::Type::UInt,
                    crate::ast::Const::ULong(_) => types::Type::ULong,
                    crate::ast::Const::Double(_) => types::Type::Double,
                }
            }
        }
    }

    fn value_assembly_type(&self, value:&tacky::Value) -> assembly::AssemblyType {
        match &value {
            tacky::Value::Var(v) => {
                self.symbol_assembly_type(v)
            }
            &tacky::Value::Constant(c) => {
                match c {
                    crate::ast::Const::Int(_) | crate::ast::Const::UInt(_) => assembly::AssemblyType::Longword,
                    crate::ast::Const::Long(_) | crate::ast::Const::ULong(_) => assembly::AssemblyType::Quadword,
                    crate::ast::Const::Double(_) => todo!()
                }
            }
        }
    }

    fn symbol_assembly_type(&self, name:&String) -> assembly::AssemblyType {
        let ty = &self.context.symbols.get(name).unwrap().symbol_type;
        self.type_assembly_type(ty) 
    }

    fn type_assembly_type(&self, ty:&Type) -> assembly::AssemblyType {
        match ty {
            types::Type::Int | types::Type::UInt => assembly::AssemblyType::Longword,
            types::Type::Long | types::Type::ULong => assembly::AssemblyType::Quadword,
            types::Type::Double => todo!(),
            types::Type::Fn(_) => unreachable!()
        }
    }

    fn generate_program(&self, tacky: tacky::Program) -> assembly::Program {
        let fns = tacky.fns.into_iter().map(|f| self.generate_fn(f)).collect();
        let vars = tacky.vars.into_iter().map(|v|
            assembly::StaticVar {
                name: v.id,
                global: v.global,
                init: v.init,
                alignment: v.ty.alignment(),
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
                self.symbol_assembly_type(r.1),
                Operand::Reg(Self::ARG_REGISTERS[r.0]),
                Operand::Pseudo(r.1.clone()),
            ));
        }
        for s in stack_params.iter().enumerate() {
            instructions.push(Instruction::Mov(
                self.symbol_assembly_type(s.1),
                Operand::Stack(((s.0 + 2) as i32) * 8),
                Operand::Pseudo(s.1.clone()),
            ));
        }
        for i in ast.instructions {
            match i {
                tacky::Instruction::Unary(op, dst, src) => {
                    let ty = self.value_assembly_type(&src);
                    match op {
                        tacky::UnaryOp::Complement => {
                            instructions.push(Instruction::Mov(ty, src.into(), dst.clone().into()));
                            instructions
                                .push(Instruction::Unary(assembly::UnaryOp::Not, ty, dst.into()));
                        }
                        tacky::UnaryOp::Negate => {
                            instructions.push(Instruction::Mov(ty, src.into(), dst.clone().into()));
                            instructions
                                .push(Instruction::Unary(assembly::UnaryOp::Neg, ty, dst.into()));
                        }
                        tacky::UnaryOp::Not => {
                            instructions.push(Instruction::Cmp(ty, Operand::Imm(0), src.into()));
                            instructions
                                .push(Instruction::Mov(ty, Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::E, dst.into()));
                        }
                    };
                }
                tacky::Instruction::Return(src) => {
                    let ty = self.value_assembly_type(&src);
                    instructions.push(Instruction::Mov(ty, src.into(), Operand::Reg(Reg::AX)));
                    instructions.push(Instruction::Ret);
                }
                tacky::Instruction::Binary(op, dst, left, right) => {
                    let ty = self.value_assembly_type(&left);
                    let value_ty = self.value_type(&left);
                    let signed = value_ty.signed();
                    match op {
                        tacky::BinaryOp::Add => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Add,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Subtract => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Sub,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Multiply => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Mul,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::BitAnd => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::And,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::BitOr => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Or,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Xor => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            instructions.push(Instruction::Binary(
                                assembly::BinaryOp::Xor,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::ShiftLeft => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            let op = if value_ty.signed() {assembly::BinaryOp::Sal} else {assembly::BinaryOp::Shl};
                            instructions.push(Instruction::Binary(
                                op,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::ShiftRight => {
                            instructions.push(Instruction::Mov(ty, left.into(), dst.clone().into()));
                            let op = if value_ty.signed() {assembly::BinaryOp::Sar} else {assembly::BinaryOp::Shr};
                            instructions.push(Instruction::Binary(
                                op,
                                ty,
                                right.into(),
                                dst.into(),
                            ));
                        }
                        tacky::BinaryOp::Divide => {
                            instructions.push(Instruction::Mov(ty, left.into(), Operand::Reg(Reg::AX)));
                            if signed {
                                instructions.push(Instruction::Cdq(ty));
                                instructions.push(Instruction::Idiv(ty, right.into()));
                            } else {
                                instructions.push(Instruction::Mov(ty, Operand::Imm(0), Operand::Reg(Reg::DX)));
                                instructions.push(Instruction::Div(ty, right.into()));
                            }
                            instructions.push(Instruction::Mov(ty, Operand::Reg(Reg::AX), dst.into()));
                        }
                        tacky::BinaryOp::Remainder => {
                            instructions.push(Instruction::Mov(ty, left.into(), Operand::Reg(Reg::AX)));
                            if signed {
                                instructions.push(Instruction::Cdq(ty));
                                instructions.push(Instruction::Idiv(ty, right.into()));
                            } else {
                                instructions.push(Instruction::Mov(ty, Operand::Imm(0), Operand::Reg(Reg::DX)));
                                instructions.push(Instruction::Div(ty, right.into()));
                            }
                            instructions.push(Instruction::Mov(ty, Operand::Reg(Reg::DX), dst.into()));
                        }
                        tacky::BinaryOp::Equal => {
                            instructions.push(Instruction::Cmp(ty, right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(assembly::AssemblyType::Longword, Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::E, dst.into()));
                        }
                        tacky::BinaryOp::NotEqual => {
                            instructions.push(Instruction::Cmp(ty, right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(assembly::AssemblyType::Longword, Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(assembly::ConditionCode::NE, dst.into()));
                        }
                        tacky::BinaryOp::LessThan => {
                            let code = if signed {assembly::ConditionCode::L} else {assembly::ConditionCode::B};
                            instructions.push(Instruction::Cmp(ty, right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(assembly::AssemblyType::Longword, Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(code, dst.into()));
                        }
                        tacky::BinaryOp::LessOrEqual => {
                            let code = if signed {assembly::ConditionCode::LE} else {assembly::ConditionCode::BE};
                            instructions.push(Instruction::Cmp(ty, right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(assembly::AssemblyType::Longword, Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(code, dst.into()));
                        }
                        tacky::BinaryOp::MoreThan => {
                            let code = if signed {assembly::ConditionCode::G} else {assembly::ConditionCode::A};
                            instructions.push(Instruction::Cmp(ty, right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(assembly::AssemblyType::Longword, Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(code, dst.into()));
                        }
                        tacky::BinaryOp::MoreOrEqual => {
                            let code = if signed {assembly::ConditionCode::GE} else {assembly::ConditionCode::AE};
                            instructions.push(Instruction::Cmp(ty, right.into(), left.into()));
                            instructions
                                .push(Instruction::Mov(assembly::AssemblyType::Longword, Operand::Imm(0), dst.clone().into()));
                            instructions
                                .push(Instruction::SetCc(code, dst.into()));
                        }
                    };
                }
                tacky::Instruction::Jump(label) => instructions.push(Instruction::Jmp(label)),
                tacky::Instruction::JumpIfZero(value, label) => {
                    let ty = self.value_assembly_type(&value);
                    instructions.push(Instruction::Cmp(ty, Operand::Imm(0), value.into()));
                    instructions.push(Instruction::JmpCc(assembly::ConditionCode::E, label));
                }
                tacky::Instruction::JumpIfNotZero(value, label) => {
                    let ty = self.value_assembly_type(&value);
                    instructions.push(Instruction::Cmp(ty, Operand::Imm(0), value.into()));
                    instructions.push(Instruction::JmpCc(assembly::ConditionCode::NE, label));
                }
                tacky::Instruction::Copy(src, dst) => {
                    let ty = self.value_assembly_type(&src);
                    instructions.push(Instruction::Mov(ty, src.into(), dst.into()));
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
                        instructions.push(Instruction::Binary(assembly::BinaryOp::Sub, assembly::AssemblyType::Quadword, Operand::Imm(stack_padding as i64), Operand::Reg(Reg::SP)));
                    }

                    for r in reg_args.iter().enumerate() {
                        instructions.push(Instruction::Mov(
                            self.value_assembly_type(r.1),
                            r.1.clone().into(),
                            Operand::Reg(Self::ARG_REGISTERS[r.0]),
                        ));
                    }
                    for r in stack_args.iter().rev() {
                        let ty = self.value_assembly_type(r);
                        match r.clone().into() {
                            o if matches!(o, Operand::Imm(_) | Operand::Reg(_)) || ty == assembly::AssemblyType:: Quadword => {
                                instructions.push(Instruction::Push(o))
                            }
                            o => {
                                instructions.push(Instruction::Mov(assembly::AssemblyType::Longword, o, Operand::Reg(Reg::AX)));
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
                        instructions.push(Instruction::Binary(assembly::BinaryOp::Add, assembly::AssemblyType::Quadword, Operand::Imm(bytes_to_remove as i64), Operand::Reg(Reg::SP)));
                    }

                    instructions.push(Instruction::Mov(self.value_assembly_type(&result), Operand::Reg(Reg::AX), result.into()));
                }
                tacky::Instruction::SignExtend(src, dst) => {
                    instructions.push(Instruction::Movsx(src.into(), dst.into()));
                }
                tacky::Instruction::Truncate(src, dst) => {
                    instructions.push(Instruction::Mov(assembly::AssemblyType::Longword, src.into(), dst.into()));
                }
                tacky::Instruction::ZeroExtend(src, dst) => {
                    instructions.push(Instruction::MovZeroExtend(src.into(), dst.into()))
                }
                tacky::Instruction::DoubleToInt(src, dst) => {
                    todo!()
                }
                tacky::Instruction::DoubleToUInt(src, dst) => {
                    todo!()
                }
                tacky::Instruction::IntToDouble(src, dst) => {
                    todo!()
                }
                tacky::Instruction::UIntToDouble(src, dst) => {
                    todo!()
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
                if let Operand::Pseudo(n) = operand && let symbols::AssemblySymbolEntry::Obj{ty, is_static} = self.context.assembly_symbols.get(n).unwrap() {
                    if *is_static {
                        *operand = Operand::Data(n.clone());
                    } else {
                        match allocations.get(n) {
                            None => {
                                // Determine next aligned spot in stack by rounding stack up by ty.size()
                                let size = ty.size() - 1;
                                let offset = (f.stack_size + size) & !size;
                                f.stack_size = offset + (size + 1);
                                allocations.insert(n.clone(), -f.stack_size);
                                *operand = Operand::Stack(-f.stack_size)
                            }
                            Some(v) => *operand = Operand::Stack(*v),
                        }
                    }
                }
            };
            for i in f.instructions.iter_mut() {
                match i {
                    Instruction::Cdq(_) => {}
                    Instruction::Ret => {}
                    Instruction::Jmp(_) => {}
                    Instruction::JmpCc(_, _) => {}
                    Instruction::Label(_) => {}
                    Instruction::Mov(_, src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::Movsx(src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::MovZeroExtend(src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::Unary(_, _, src) => {
                        replace(src);
                    }
                    Instruction::Binary(_, _, src1, src2) => {
                        replace(src1);
                        replace(src2);
                    }
                    Instruction::Idiv(_, src) => {
                        replace(src);
                    }
                    Instruction::Div(_, src) => {
                        replace(src);
                    }
                    Instruction::Cmp(_, src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::SetCc(_, src) => {
                        replace(src);
                    }
                    Instruction::Push(src) => {
                        replace(src);
                    }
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
            // Stack size to nearest 16
            let stack_size = ((f.stack_size + 15) & !15) as i64;

            f.instructions.push(Instruction::Binary(assembly::BinaryOp::Sub, assembly::AssemblyType::Quadword, Operand::Imm(stack_size), Operand::Reg(Reg::SP)));

            let is_mem = |o:&Operand| matches!(o, Operand::Stack(_) | Operand::Data(_));
            let imm_too_large = |o:&Operand| matches!(o, Operand::Imm(i) if *i > i32::MAX as i64 || *i < i32::MIN as i64);
            for i in instructions.into_iter() {
                match i {
                    // Replace MovZeroExtend
                    Instruction::MovZeroExtend(src, dst) => {
                        if matches!(dst, Operand::Reg(_)) {
                            f.instructions.push(Instruction::Mov(assembly::AssemblyType::Longword, src, dst));
                        } else {
                            f.instructions.push(Instruction::Mov(assembly::AssemblyType::Longword, src, Operand::Reg(Reg::R11)));
                            f.instructions.push(Instruction::Mov(assembly::AssemblyType::Quadword, Operand::Reg(Reg::R11), dst));
                        }
                    }
                    // Mov can't be between stack addresses
                    Instruction::Mov(ty, src, dst) if is_mem(&src) && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Mov(ty, Operand::Reg(Reg::R10), dst));
                    }
                    // Mov long src immediate shouldn't be too large (just prevents a warning)
                    Instruction::Mov(assembly::AssemblyType::Longword, src, dst) if imm_too_large(&src) =>
                    {
                        if let Operand::Imm(v) = src {
                            let v = v as i32 as i64;
                            f.instructions
                                .push(Instruction::Mov(assembly::AssemblyType::Longword, Operand::Imm(v), dst));
                        } 
                    }
                    // Mov large immediate straight into memory can't be done
                    Instruction::Mov(ty, src, dst) if imm_too_large(&src) && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Mov(ty, Operand::Reg(Reg::R10), dst));
                    }
                    // Cmp can't be between stack addresses
                    Instruction::Cmp(ty, src, dst)
                        if is_mem(&src) && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Cmp(ty, Operand::Reg(Reg::R10), dst));
                    }
                    // Divides can't use immediate values as src
                    Instruction::Idiv(ty, src) if matches!(src, Operand::Imm(_)) => {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Idiv(ty, Operand::Reg(Reg::R10)));
                    }
                    Instruction::Div(ty, src) if matches!(src, Operand::Imm(_)) => {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Div(ty, Operand::Reg(Reg::R10)));
                    }
                    // Cmp operands can't have immediates larger than a signed int
                    Instruction::Cmp(ty, src1, src2) if imm_too_large(&src1) || imm_too_large(&src2) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, src1, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Mov(ty, src2, Operand::Reg(Reg::R11)));
                        f.instructions
                            .push(Instruction::Cmp(ty, Operand::Reg(Reg::R10), Operand::Reg(Reg::R11)));
                    }
                    // Cmp can't use immediate as second src
                    Instruction::Cmp(ty, src1, src2) if matches!(src2, Operand::Imm(_)) => {
                        f.instructions
                            .push(Instruction::Mov(ty, src2, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Cmp(ty, src1, Operand::Reg(Reg::R10)));
                    }
                    // Add, Sub, Or, And, Xor, operands can't both be on stack
                    Instruction::Binary(op, ty, src, dst)
                        if (op == assembly::BinaryOp::Add
                            || op == assembly::BinaryOp::Sub
                            || op == assembly::BinaryOp::And
                            || op == assembly::BinaryOp::Or
                            || op == assembly::BinaryOp::Xor)
                            && is_mem(&src)
                            && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Binary(op, ty, Operand::Reg(Reg::R10), dst));
                    }
                    // Sal, Sar, shl and shr must use CL for src if not a immediate
                    Instruction::Binary(op, ty, src, dst)
                        if matches!(op, assembly::BinaryOp::Sal | assembly::BinaryOp::Sar | assembly::BinaryOp::Shl | assembly::BinaryOp::Shr)
                            && !matches!(src, assembly::Operand::Imm(_)) =>
                    {
                        // TODO: What if immediate is over 255?
                        // What if value in memory/register is more than 255?
                        // I think this may break
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::CX)));
                        f.instructions
                            .push(Instruction::Binary(op, ty, Operand::Reg(Reg::CX), dst));
                    }
                    // Mul must use register for destination
                    Instruction::Binary(op, ty, src, dst)
                        if op == assembly::BinaryOp::Mul && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R11)));
                        f.instructions.push(Instruction::Binary(
                            op,
                            ty,
                            dst.clone(),
                            Operand::Reg(Reg::R11),
                        ));
                        f.instructions
                            .push(Instruction::Mov(ty, Operand::Reg(Reg::R11), dst));
                    }
                    // Movsx src can't be immediate and dst must be a register
                    Instruction::Movsx(src, dst) if !matches!(dst, Operand::Reg(_)) || matches!(src, Operand::Imm(_)) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(assembly::AssemblyType::Longword, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Movsx(Operand::Reg(Reg::R10), Operand::Reg(Reg::R11)));
                        f.instructions
                            .push(Instruction::Mov(assembly::AssemblyType::Quadword, Operand::Reg(Reg::R11), dst));
                    }
                    // Add, Sub, Mul, And, Or, Xor, operands can't have immediates larger than a signed int
                    Instruction::Binary(op, ty, src, dst)
                        if (op == assembly::BinaryOp::Add
                            || op == assembly::BinaryOp::Sub
                            || op == assembly::BinaryOp::Mul
                            || op == assembly::BinaryOp::And
                            || op == assembly::BinaryOp::Xor
                            || op == assembly::BinaryOp::Or
                        )
                            && imm_too_large(&src) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Binary(op, ty, Operand::Reg(Reg::R10), dst));
                    }
                    // Pushq, operand can't have immediate larger than a signed int
                    Instruction::Push(src) if imm_too_large(&src) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(assembly::AssemblyType::Quadword, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Push(Operand::Reg(Reg::R10)));
                    }
                    i => f.instructions.push(i),
                }
            }
        }
    }

    fn make_assembly_symbols(&mut self) {
        let mut assembly_symbols = HashMap::new();
        for s in self.context.symbols.iter() {
            let entry = match s.1.attr {
                symbols::SymbolAttr::VarLocal => {
                    let ty = self.type_assembly_type(&s.1.symbol_type);
                    symbols::AssemblySymbolEntry::Obj { ty, is_static: false }
                }
                symbols::SymbolAttr::VarStatic { initial_value:_, global:_ } => {
                    let ty = self.type_assembly_type(&s.1.symbol_type);
                    symbols::AssemblySymbolEntry::Obj { ty, is_static: true }
                }
                symbols::SymbolAttr::Fn { defined, global:_ }=> {
                    symbols::AssemblySymbolEntry::Fn { defined }
                }
            };
            assembly_symbols.insert(s.0.clone(), entry);
        }
        self.context.assembly_symbols = assembly_symbols;
    }
}
