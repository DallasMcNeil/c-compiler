use std::collections::HashMap;

use crate::tacky::tacky;
use super::assembly::{Instruction, Operand, Reg, Program, FnDef, StaticConst, AssemblyType, BinaryOp, ConditionCode, UnaryOp, StaticVar};
use crate::semantic_analysis::types::Type;
use crate::semantic_analysis::symbols;
use crate::context::Context;
use crate::parser::ast;

pub fn generate(context: &mut Context, tacky: tacky::Program) -> Program {
    let mut state = AssemblyGeneratorState { context, consts: vec![] };
    state.generate(tacky)
}

struct AssemblyGeneratorState<'a> {
    context: &'a mut Context,
    consts: Vec<StaticConst>,
}

impl<'a> AssemblyGeneratorState<'a> {
    const ARG_REGISTERS: [Reg; 6] = [Reg::DI, Reg::SI, Reg::DX, Reg::CX, Reg::R8, Reg::R9];
    const SSE_ARG_REGISTERS: [Reg; 8] = [Reg::XMM0, Reg::XMM1, Reg::XMM2, Reg::XMM3, Reg::XMM4, Reg::XMM5, Reg::XMM6, Reg::XMM7 ];

    fn generate(&mut self, tacky: tacky::Program) -> Program {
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
                    ast::Const::Int(_) => Type::Int,
                    ast::Const::Long(_) => Type::Long,
                    ast::Const::UInt(_) => Type::UInt,
                    ast::Const::ULong(_) => Type::ULong,
                    ast::Const::Double(_) => Type::Double,
                }
            }
        }
    }

    fn value_assembly_type(&self, value:&tacky::Value) -> AssemblyType {
        match &value {
            tacky::Value::Var(v) => {
                self.symbol_assembly_type(v)
            }
            &tacky::Value::Constant(c) => {
                match c {
                    ast::Const::Int(_) | ast::Const::UInt(_) => AssemblyType::Longword,
                    ast::Const::Long(_) | ast::Const::ULong(_) => AssemblyType::Quadword,
                    ast::Const::Double(_) => AssemblyType::Double, 
                }
            }
        }
    }

    fn symbol_assembly_type(&self, name:&String) -> AssemblyType {
        let ty = &self.context.symbols.get(name).unwrap().symbol_type;
        self.type_assembly_type(ty) 
    }

    fn type_assembly_type(&self, ty:&Type) -> AssemblyType {
        match ty {
            Type::Int | Type::UInt => AssemblyType::Longword,
            Type::Long | Type::ULong => AssemblyType::Quadword,
            Type::Double => AssemblyType::Double,
            Type::Pointer(_) => AssemblyType::Quadword,
            Type::Fn(_) => unreachable!()
        }
    }

    fn find_or_make_static_const(&mut self, value: f64, alignment: i32) -> Operand {
        let existing = self.consts.iter().find(|v| 
            if let symbols::StaticInit::Double(v) = v.init {
                v.to_bits() == value.to_bits()
            } else {
                false
            }
        );
        match existing {
            Some(e) => Operand::Data(e.name.clone()),
            None => {
                // TODO(DTM): I'm not sure if this is the correct spot to put the .L local
                // prefix. Maybe this should be done on emission?
                // Requires checking the assembly_symbols table then for is_constant
                // if is_constant, then emit with .L in instructions and in data section
                let label = format!(".Lconst{}", self.context.unique_number());
                let static_const = StaticConst {
                    name: label.clone(),
                    init: symbols::StaticInit::Double(value),
                    alignment
                };
                self.consts.push(static_const);
                let entry = symbols::AssemblySymbolEntry::Obj { ty: AssemblyType::Double, is_static: true, is_constant: true };
                self.context.assembly_symbols.insert(label.clone(), entry);
                Operand::Data(label)
            }
        }
    }

    fn value_to_op(&mut self, value: tacky::Value) -> Operand {
        match value {
            tacky::Value::Constant(v) => {
                match v {
                    ast::Const::Int(i) => Operand::Imm(i as i64),
                    ast::Const::Long(i) => Operand::Imm(i),
                    ast::Const::UInt(i) => Operand::Imm(i as i64),
                    ast::Const::ULong(i) => Operand::Imm(i as i64),
                    ast::Const::Double(f) => {
                        self.find_or_make_static_const(f, 8)
                    },
                }
            } 
            tacky::Value::Var(v) => Operand::Pseudo(v),
        }
    }

    fn classify_arguments(&self, args:Vec<tacky::Value>) -> (Vec<tacky::Value>, Vec<tacky::Value>, Vec<tacky::Value>) {
        let mut regular = vec![];
        let mut sse = vec![];
        let mut stack = vec![];
        for a in args.into_iter() {
            if self.value_assembly_type(&a) != AssemblyType::Double && regular.len() < Self::ARG_REGISTERS.len() {
                regular.push(a);
            } else if self.value_assembly_type(&a) == AssemblyType::Double && sse.len() < Self::SSE_ARG_REGISTERS.len() {
                sse.push(a);
            } else {
                stack.push(a);
            }
        }
        (regular, sse, stack)
    }

    fn generate_program(&mut self, tacky: tacky::Program) -> Program {
        let fns = tacky.fns.into_iter().map(|f| self.generate_fn(f)).collect();
        let vars = tacky.vars.into_iter().map(|v|
            StaticVar {
                name: v.id,
                global: v.global,
                init: v.init,
                alignment: v.ty.alignment(),
            }
        ).collect();
        Program { fns, vars, consts: std::mem::take(&mut self.consts) }
    }

    fn generate_fn(&mut self, ast: tacky::FnDef) -> FnDef {
        let mut instructions = vec![];
        let params:Vec<tacky::Value> = ast.params.iter().map(|v| tacky::Value::Var(v.clone())).collect();
        let (regular_reg, sse_reg, stack) = self.classify_arguments(params);

        for r in regular_reg.into_iter().enumerate() {
            instructions.push(Instruction::Mov(
                self.value_assembly_type(&r.1),
                Operand::Reg(Self::ARG_REGISTERS[r.0]),
                self.value_to_op(r.1),
            ));
        }
        for r in sse_reg.into_iter().enumerate() {
            instructions.push(Instruction::Mov(
                self.value_assembly_type(&r.1),
                Operand::Reg(Self::SSE_ARG_REGISTERS[r.0]),
                self.value_to_op(r.1),
            ));
        }
        for s in stack.into_iter().enumerate() {
            instructions.push(Instruction::Mov(
                self.value_assembly_type(&s.1),
                Operand::Mem(Reg::BP, ((s.0 + 2) as i32) * 8),
                self.value_to_op(s.1),
            ));
        }

        for i in ast.instructions {
            match i {
                tacky::Instruction::Unary(op, dst, src) => {
                    let ty = self.value_assembly_type(&src);
                    match op {
                        tacky::UnaryOp::Complement => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(src), self.value_to_op(dst.clone())));
                            instructions
                                .push(Instruction::Unary(UnaryOp::Not, ty, self.value_to_op(dst)));
                        }
                        tacky::UnaryOp::Negate => {
                            if ty == AssemblyType::Double {
                                let neg_zero = self.find_or_make_static_const(-0.0, 16);
                                instructions.push(Instruction::Mov(ty, self.value_to_op(src), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::Binary(BinaryOp::Xor, ty, neg_zero, self.value_to_op(dst)));
                            } else {
                                instructions.push(Instruction::Mov(ty, self.value_to_op(src), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::Unary(UnaryOp::Neg, ty, self.value_to_op(dst)));
                            }
                        }
                        tacky::UnaryOp::Not => {
                            if ty == AssemblyType::Double {
                                let label_parity = format!("parity{}", self.context.unique_number());
                                let label_end = format!("end{}", self.context.unique_number());
                                instructions.push(Instruction::Binary(BinaryOp::Xor, ty, Operand::Reg(Reg::XMM0), Operand::Reg(Reg::XMM0)));
                                instructions.push(Instruction::Cmp(ty, Operand::Reg(Reg::XMM0), self.value_to_op(src)));
                                instructions.push(Instruction::JmpCc(ConditionCode::P, label_parity.clone()));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::E, self.value_to_op(dst.clone())));
                                instructions.push(Instruction::Jmp(label_end.clone()));
                                instructions.push(Instruction::Label(label_parity));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst)));
                                instructions.push(Instruction::Label(label_end));
                            } else {
                                instructions.push(Instruction::Cmp(ty, Operand::Imm(0), self.value_to_op(src)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::E, self.value_to_op(dst)));
                            }
                        }
                    };
                }
                tacky::Instruction::Return(src) => {
                    let ty = self.value_assembly_type(&src);
                    if ty == AssemblyType::Double {
                        instructions.push(Instruction::Mov(ty, self.value_to_op(src), Operand::Reg(Reg::XMM0)));
                    } else {
                        instructions.push(Instruction::Mov(ty, self.value_to_op(src), Operand::Reg(Reg::AX)));
                    }
                    instructions.push(Instruction::Ret);
                }
                tacky::Instruction::Binary(op, dst, left, right) => {
                    let ty = self.value_assembly_type(&left);
                    let value_ty = self.value_type(&left);
                    let signed = value_ty.is_signed();
                    match op {
                        tacky::BinaryOp::Add => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            instructions.push(Instruction::Binary(
                                BinaryOp::Add,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::Subtract => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            instructions.push(Instruction::Binary(
                                BinaryOp::Sub,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::Multiply => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            instructions.push(Instruction::Binary(
                                BinaryOp::Mul,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::BitAnd => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            instructions.push(Instruction::Binary(
                                BinaryOp::And,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::BitOr => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            instructions.push(Instruction::Binary(
                                BinaryOp::Or,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::Xor => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            instructions.push(Instruction::Binary(
                                BinaryOp::Xor,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::ShiftLeft => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            let op = if value_ty.is_signed() {BinaryOp::Sal} else {BinaryOp::Shl};
                            instructions.push(Instruction::Binary(
                                op,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::ShiftRight => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                            let op = if value_ty.is_signed() {BinaryOp::Sar} else {BinaryOp::Shr};
                            instructions.push(Instruction::Binary(
                                op,
                                ty,
                                self.value_to_op(right),
                                self.value_to_op(dst),
                            ));
                        }
                        tacky::BinaryOp::Divide => {
                            if ty == AssemblyType::Double {
                                instructions.push(Instruction::Mov(ty, self.value_to_op(left), self.value_to_op(dst.clone())));
                                instructions.push(Instruction::Binary(BinaryOp::DivDouble, ty, self.value_to_op(right), self.value_to_op(dst)));
                            } else {
                                instructions.push(Instruction::Mov(ty, self.value_to_op(left), Operand::Reg(Reg::AX)));
                                if signed {
                                    instructions.push(Instruction::Cdq(ty));
                                    instructions.push(Instruction::Idiv(ty, self.value_to_op(right)));
                                } else {
                                    instructions.push(Instruction::Mov(ty, Operand::Imm(0), Operand::Reg(Reg::DX)));
                                    instructions.push(Instruction::Div(ty, self.value_to_op(right)));
                                }
                                instructions.push(Instruction::Mov(ty, Operand::Reg(Reg::AX), self.value_to_op(dst)));
                            }
                        }
                        tacky::BinaryOp::Remainder => {
                            instructions.push(Instruction::Mov(ty, self.value_to_op(left), Operand::Reg(Reg::AX)));
                            if signed {
                                instructions.push(Instruction::Cdq(ty));
                                instructions.push(Instruction::Idiv(ty, self.value_to_op(right)));
                            } else {
                                instructions.push(Instruction::Mov(ty, Operand::Imm(0), Operand::Reg(Reg::DX)));
                                instructions.push(Instruction::Div(ty, self.value_to_op(right)));
                            }
                            instructions.push(Instruction::Mov(ty, Operand::Reg(Reg::DX), self.value_to_op(dst)));
                        }
                        tacky::BinaryOp::Equal => {
                             if ty == AssemblyType::Double {
                                let label_end = format!("parity_end{}", self.context.unique_number());
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions.push(Instruction::JmpCc(ConditionCode::P, label_end.clone()));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::E, self.value_to_op(dst)));
                                instructions.push(Instruction::Label(label_end));
                            } else {
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::E, self.value_to_op(dst)));
                            }
                        }
                        tacky::BinaryOp::NotEqual => {
                             if ty == AssemblyType::Double {
                                let label_parity = format!("parity{}", self.context.unique_number());
                                let label_end = format!("end{}", self.context.unique_number());
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions.push(Instruction::JmpCc(ConditionCode::P, label_parity.clone()));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::NE, self.value_to_op(dst.clone())));
                                instructions.push(Instruction::Jmp(label_end.clone()));
                                instructions.push(Instruction::Label(label_parity));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(1), self.value_to_op(dst)));
                                instructions.push(Instruction::Label(label_end));
                            } else {
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::NE, self.value_to_op(dst)));
                            }
                        }
                        tacky::BinaryOp::LessThan => {
                            if ty == AssemblyType::Double {
                                let label_end = format!("parity_end{}", self.context.unique_number());
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions.push(Instruction::JmpCc(ConditionCode::P, label_end.clone()));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::B, self.value_to_op(dst)));
                                instructions.push(Instruction::Label(label_end));
                            } else {
                                let code = if !signed {
                                    ConditionCode::B
                                } else {
                                    ConditionCode::L
                                };
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(code, self.value_to_op(dst)));
                            }
                        }
                        tacky::BinaryOp::LessOrEqual => {
                            if ty == AssemblyType::Double {
                                let label_end = format!("parity_end{}", self.context.unique_number());
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions.push(Instruction::JmpCc(ConditionCode::P, label_end.clone()));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::BE, self.value_to_op(dst)));
                                instructions.push(Instruction::Label(label_end));
                            } else {
                                let code = if !signed {
                                    ConditionCode::BE
                                } else {
                                    ConditionCode::LE
                                };
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(code, self.value_to_op(dst)));
                            }
                        }
                        tacky::BinaryOp::MoreThan => {
                            if ty == AssemblyType::Double {
                                let label_end = format!("parity_end{}", self.context.unique_number());
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions.push(Instruction::JmpCc(ConditionCode::P, label_end.clone()));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::A, self.value_to_op(dst)));
                                instructions.push(Instruction::Label(label_end));
                            } else {
                                let code = if !signed {
                                    ConditionCode::A
                                } else {
                                    ConditionCode::G
                                };
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(code, self.value_to_op(dst)));
                            }
                        }
                        tacky::BinaryOp::MoreOrEqual => {
                            if ty == AssemblyType::Double {
                                let label_end = format!("parity_end{}", self.context.unique_number());
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions.push(Instruction::JmpCc(ConditionCode::P, label_end.clone()));
                                instructions
                                    .push(Instruction::SetCc(ConditionCode::AE, self.value_to_op(dst)));
                                instructions.push(Instruction::Label(label_end));
                            } else {
                                let code = if !signed {
                                    ConditionCode::AE
                                } else {
                                    ConditionCode::GE
                                };
                                instructions.push(Instruction::Cmp(ty, self.value_to_op(right), self.value_to_op(left)));
                                instructions
                                    .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(0), self.value_to_op(dst.clone())));
                                instructions
                                    .push(Instruction::SetCc(code, self.value_to_op(dst)));
                            }
                        }
                    };
                }
                tacky::Instruction::Jump(label) => instructions.push(Instruction::Jmp(label)),
                tacky::Instruction::JumpIfZero(value, label) => {
                    let ty = self.value_assembly_type(&value);
                    if ty == AssemblyType::Double {
                        let label_parity = format!("parity{}", self.context.unique_number());
                        instructions.push(Instruction::Binary(BinaryOp::Xor, ty, Operand::Reg(Reg::XMM0), Operand::Reg(Reg::XMM0)));
                        instructions.push(Instruction::Cmp(ty, Operand::Reg(Reg::XMM0), self.value_to_op(value)));
                        instructions.push(Instruction::JmpCc(ConditionCode::P, label_parity.clone()));
                        instructions.push(Instruction::JmpCc(ConditionCode::E, label));
                        instructions.push(Instruction::Label(label_parity))
                    } else {
                        instructions.push(Instruction::Cmp(ty, Operand::Imm(0), self.value_to_op(value)));
                        instructions.push(Instruction::JmpCc(ConditionCode::E, label));
                    }
                }
                tacky::Instruction::JumpIfNotZero(value, label) => {
                    let ty = self.value_assembly_type(&value);
                    if ty == AssemblyType::Double {
                        instructions.push(Instruction::Binary(BinaryOp::Xor, ty, Operand::Reg(Reg::XMM0), Operand::Reg(Reg::XMM0)));
                        instructions.push(Instruction::Cmp(ty, Operand::Reg(Reg::XMM0), self.value_to_op(value)));
                        instructions.push(Instruction::JmpCc(ConditionCode::P, label.clone()));
                        instructions.push(Instruction::JmpCc(ConditionCode::NE, label));
                    } else {
                        instructions.push(Instruction::Cmp(ty, Operand::Imm(0), self.value_to_op(value)));
                        instructions.push(Instruction::JmpCc(ConditionCode::NE, label));
                    }
                }
                tacky::Instruction::Copy(src, dst) => {
                    let ty = self.value_assembly_type(&src);
                    instructions.push(Instruction::Mov(ty, self.value_to_op(src), self.value_to_op(dst)));
                }
                tacky::Instruction::Label(label) => {
                    instructions.push(Instruction::Label(label));
                }
                tacky::Instruction::FnCall(name, args, result) => {
                    let (regular_reg, sse_reg, stack) = self.classify_arguments(args);

                    // Calculate required stack padding
                    let stack_padding = (stack.len() % 2) * 8;
                    if stack_padding > 0 {
                        instructions.push(Instruction::Binary(BinaryOp::Sub, AssemblyType::Quadword, Operand::Imm(stack_padding as i64), Operand::Reg(Reg::SP)));
                    }

                    for r in regular_reg.iter().enumerate() {
                        instructions.push(Instruction::Mov(
                            self.value_assembly_type(r.1),
                            self.value_to_op(r.1.clone()),
                            Operand::Reg(Self::ARG_REGISTERS[r.0]),
                        ));
                    }
                    for r in sse_reg.iter().enumerate() {
                        instructions.push(Instruction::Mov(
                            self.value_assembly_type(r.1),
                            self.value_to_op(r.1.clone()),
                            Operand::Reg(Self::SSE_ARG_REGISTERS[r.0]),
                        ));
                    }
                    for r in stack.iter().rev() {
                        let ty = self.value_assembly_type(r);
                        match self.value_to_op(r.clone()) {
                            o if matches!(o, Operand::Imm(_) | Operand::Reg(_)) || ty.size() == 8 => {
                                instructions.push(Instruction::Push(o))
                            }
                            o => {
                                instructions.push(Instruction::Mov(AssemblyType::Longword, o, Operand::Reg(Reg::AX)));
                                instructions.push(Instruction::Push(Operand::Reg(Reg::AX)));
                            }
                        }
                    }

                    if self.is_function_global(&name) {
                        instructions.push(Instruction::Call(name));
                    } else {
                        instructions.push(Instruction::Call(format!("{}@PLT", name)));
                    }

                    let bytes_to_remove = 8 * stack.len() + stack_padding;
                    if bytes_to_remove > 0 {
                        instructions.push(Instruction::Binary(BinaryOp::Add, AssemblyType::Quadword, Operand::Imm(bytes_to_remove as i64), Operand::Reg(Reg::SP)));
                    }

                    let ty = self.value_assembly_type(&result);
                    let return_reg = if ty == AssemblyType::Double {Reg::XMM0} else {Reg::AX};
                    instructions.push(Instruction::Mov(ty, Operand::Reg(return_reg), self.value_to_op(result)));
                }
                tacky::Instruction::SignExtend(src, dst) => {
                    instructions.push(Instruction::Movsx(self.value_to_op(src), self.value_to_op(dst)));
                }
                tacky::Instruction::Truncate(src, dst) => {
                    instructions.push(Instruction::Mov(AssemblyType::Longword, self.value_to_op(src), self.value_to_op(dst)));
                }
                tacky::Instruction::ZeroExtend(src, dst) => {
                    instructions.push(Instruction::MovZeroExtend(self.value_to_op(src), self.value_to_op(dst)))
                }
                tacky::Instruction::DoubleToInt(src, dst) => {
                    let ty = self.value_assembly_type(&dst);
                    instructions.push(Instruction::Cvttsd2si(ty, self.value_to_op(src), self.value_to_op(dst)));
                }
                tacky::Instruction::DoubleToUInt(src, dst) => {
                    let ty = self.value_assembly_type(&dst);
                    if ty == AssemblyType::Longword {
                        instructions.push(Instruction::Cvttsd2si(AssemblyType::Quadword, self.value_to_op(src), Operand::Reg(Reg::AX)));
                        instructions.push(Instruction::Mov(ty, Operand::Reg(Reg::AX), self.value_to_op(dst)));
                    } else {
                        let label1 = format!("out_of_range{}", self.context.unique_number());
                        let label2 = format!("end{}", self.context.unique_number());
                        let upper_bound = self.find_or_make_static_const(9223372036854775808.0, 8);
                        instructions.push(Instruction::Cmp(AssemblyType::Double, upper_bound.clone(), self.value_to_op(src.clone())));
                        instructions.push(Instruction::JmpCc(ConditionCode::AE, label1.clone()));
                        instructions.push(Instruction::Cvttsd2si(AssemblyType::Quadword, self.value_to_op(src.clone()), self.value_to_op(dst.clone())));
                        instructions.push(Instruction::Jmp(label2.clone()));
                        instructions.push(Instruction::Label(label1.clone()));
                        instructions.push(Instruction::Mov(AssemblyType::Double, self.value_to_op(src), Operand::Reg(Reg::XMM0)));
                        instructions.push(Instruction::Binary(BinaryOp::Sub, AssemblyType::Double, upper_bound, Operand::Reg(Reg::XMM0)));
                        instructions.push(Instruction::Cvttsd2si(AssemblyType::Quadword, Operand::Reg(Reg::XMM0), self.value_to_op(dst.clone())));
                        instructions.push(Instruction::Mov(AssemblyType::Quadword, Operand::Imm(-9223372036854775808), Operand::Reg(Reg::AX)));
                        instructions.push(Instruction::Binary(BinaryOp::Add, AssemblyType::Quadword, Operand::Reg(Reg::AX), self.value_to_op(dst)));
                        instructions.push(Instruction::Label(label2.clone()));
                    }
                }
                tacky::Instruction::IntToDouble(src, dst) => {
                    let ty = self.value_assembly_type(&src);
                    instructions.push(Instruction::Cvtsi2sd(ty, self.value_to_op(src), self.value_to_op(dst)));
                }
                tacky::Instruction::UIntToDouble(src, dst) => {
                    let ty = self.value_assembly_type(&src);
                    if ty == AssemblyType::Longword {
                        instructions.push(Instruction::MovZeroExtend(self.value_to_op(src), Operand::Reg(Reg::AX)));
                        instructions.push(Instruction::Cvtsi2sd(AssemblyType::Quadword, Operand::Reg(Reg::AX), self.value_to_op(dst)));
                    } else {
                        let label1 = format!("out_of_range{}", self.context.unique_number());
                        let label2 = format!("end{}", self.context.unique_number());
                        instructions.push(Instruction::Cmp(AssemblyType::Quadword, Operand::Imm(0), self.value_to_op(src.clone())));
                        instructions.push(Instruction::JmpCc(ConditionCode::L, label1.clone()));
                        instructions.push(Instruction::Cvtsi2sd(AssemblyType::Quadword, self.value_to_op(src.clone()), self.value_to_op(dst.clone())));
                        instructions.push(Instruction::Jmp(label2.clone()));
                        instructions.push(Instruction::Label(label1.clone()));
                        instructions.push(Instruction::Mov(AssemblyType::Quadword, self.value_to_op(src), Operand::Reg(Reg::AX)));
                        instructions.push(Instruction::Mov(AssemblyType::Quadword, Operand::Reg(Reg::AX), Operand::Reg(Reg::DX)));
                        instructions.push(Instruction::Unary(UnaryOp::Shr, AssemblyType::Quadword, Operand::Reg(Reg::DX)));
                        instructions.push(Instruction::Binary(BinaryOp::And, AssemblyType::Quadword, Operand::Imm(1), Operand::Reg(Reg::AX)));
                        instructions.push(Instruction::Binary(BinaryOp::Or, AssemblyType::Quadword, Operand::Reg(Reg::AX), Operand::Reg(Reg::DX)));
                        instructions.push(Instruction::Cvtsi2sd(AssemblyType::Quadword, Operand::Reg(Reg::DX), self.value_to_op(dst.clone())));
                        instructions.push(Instruction::Binary(BinaryOp::Add, AssemblyType::Double, self.value_to_op(dst.clone()), self.value_to_op(dst)));
                        instructions.push(Instruction::Label(label2.clone()));
                    }
                }
                tacky::Instruction::Load(src_ptr, dst) => {
                    let ty = self.value_assembly_type(&dst);
                    instructions.push(Instruction::Mov(AssemblyType::Quadword, self.value_to_op(src_ptr), Operand::Reg(Reg::AX)));
                    instructions.push(Instruction::Mov(ty, Operand::Mem(Reg::AX, 0), self.value_to_op(dst)));
                }
                tacky::Instruction::Store(src, dst_ptr) => {
                    let ty = self.value_assembly_type(&src);
                    instructions.push(Instruction::Mov(AssemblyType::Quadword, self.value_to_op(dst_ptr), Operand::Reg(Reg::AX)));
                    instructions.push(Instruction::Mov(ty, self.value_to_op(src), Operand::Mem(Reg::AX, 0)));
                }
                tacky::Instruction::GetAddress(src, dst) => {
                    instructions.push(Instruction::Lea(self.value_to_op(src), self.value_to_op(dst)));
                }
            }
        }

        let global = self.is_function_global(&ast.id); 
        FnDef {
            name: ast.id,
            stack_size: ast.params.len() as i32 * 8,
            instructions,
            global,
        }
    }

    fn replace_pseudoregisters(&mut self, program: &mut Program) {
        for f in program.fns.iter_mut() {
            let mut allocations = HashMap::<String, i32>::new();
            let mut replace = |operand: &mut Operand| {
                if let Operand::Pseudo(n) = operand && let symbols::AssemblySymbolEntry::Obj{ty, is_static, is_constant} = self.context.assembly_symbols.get(n).unwrap() {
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
                                *operand = Operand::Mem(Reg::BP, -f.stack_size)
                            }
                            Some(v) => *operand = Operand::Mem(Reg::BP, *v),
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
                    Instruction::Cvtsi2sd(_, src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::Cvttsd2si(_, src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                    Instruction::Lea(src, dst) => {
                        replace(src);
                        replace(dst);
                    }
                }
            }
        }
    }

    fn fix_instructions(&mut self, program: &mut Program) {
        for f in program.fns.iter_mut() {
            // I hate this whole thing, must be a far better way to iter through and change contents
            let mut instructions = vec![];
            std::mem::swap(&mut instructions, &mut f.instructions);
            // Stack size to nearest 16
            let stack_size = ((f.stack_size + 15) & !15) as i64;

            f.instructions.push(Instruction::Binary(BinaryOp::Sub, AssemblyType::Quadword, Operand::Imm(stack_size), Operand::Reg(Reg::SP)));

            let is_mem = |o:&Operand| matches!(o, Operand::Mem(_,_) | Operand::Data(_));
            let imm_too_large = |o:&Operand| matches!(o, Operand::Imm(i) if *i > i32::MAX as i64 || *i < i32::MIN as i64);
            let temp_src_reg = |ty:AssemblyType| if ty == AssemblyType::Double {Reg::XMM14} else {Reg::R10};
            let temp_dst_reg = |ty:AssemblyType| if ty == AssemblyType::Double {Reg::XMM15} else {Reg::R11};
            for i in instructions.into_iter() {
                match i {
                    // Replace MovZeroExtend
                    Instruction::MovZeroExtend(src, dst) => {
                        if matches!(dst, Operand::Reg(_)) {
                            f.instructions.push(Instruction::Mov(AssemblyType::Longword, src, dst));
                        } else {
                            f.instructions.push(Instruction::Mov(AssemblyType::Longword, src, Operand::Reg(Reg::R11)));
                            f.instructions.push(Instruction::Mov(AssemblyType::Quadword, Operand::Reg(Reg::R11), dst));
                        }
                    }
                    // Mov can't be between stack addresses
                    Instruction::Mov(ty, src, dst) if is_mem(&src) && is_mem(&dst) =>
                    {
                        let reg = temp_src_reg(ty);
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(reg)));
                        f.instructions
                            .push(Instruction::Mov(ty, Operand::Reg(reg), dst));
                    }
                    // Mov long src immediate shouldn't be too large (just prevents a warning)
                    Instruction::Mov(AssemblyType::Longword, src, dst) if imm_too_large(&src) =>
                    {
                        if let Operand::Imm(v) = src {
                            let v = v as i32 as i64;
                            f.instructions
                                .push(Instruction::Mov(AssemblyType::Longword, Operand::Imm(v), dst));
                        } 
                    }
                    // Mov large immediate straight into memory can't be done
                    Instruction::Mov(ty, src, dst) if imm_too_large(&src) && is_mem(&dst) =>
                    {
                        let reg = temp_src_reg(ty);
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(reg)));
                        f.instructions
                            .push(Instruction::Mov(ty, Operand::Reg(reg), dst));
                    }
                    // Cmp with doubles must have register destination 
                    Instruction::Cmp(AssemblyType::Double, src, dst)
                        if is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(AssemblyType::Double, dst, Operand::Reg(Reg::XMM15)));
                        f.instructions
                            .push(Instruction::Cmp(AssemblyType::Double, src, Operand::Reg(Reg::XMM15)));
                    }
                    // Cmp can't operate on two values in memory 
                    Instruction::Cmp(ty, src, dst)
                        if is_mem(&src) && is_mem(&dst) =>
                    {
                        let reg = temp_src_reg(ty);
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(reg)));
                        f.instructions
                            .push(Instruction::Cmp(ty, Operand::Reg(reg), dst));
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
                        let reg_src = temp_src_reg(ty);
                        let reg_dst = temp_dst_reg(ty);
                        f.instructions
                            .push(Instruction::Mov(ty, src1, Operand::Reg(reg_src)));
                        f.instructions
                            .push(Instruction::Mov(ty, src2, Operand::Reg(reg_dst)));
                        f.instructions
                            .push(Instruction::Cmp(ty, Operand::Reg(reg_src), Operand::Reg(reg_dst)));
                    }
                    // Cmp can't use immediate as second src
                    Instruction::Cmp(ty, src1, src2) if matches!(src2, Operand::Imm(_)) => {
                        let reg_src = temp_src_reg(ty);
                        f.instructions
                            .push(Instruction::Mov(ty, src2, Operand::Reg(reg_src)));
                        f.instructions
                            .push(Instruction::Cmp(ty, src1, Operand::Reg(reg_src)));
                    }
                    // Add, Sub, Or, And, Xor, Div for doubles, destination can't be on stack 
                    Instruction::Binary(op, ty, src, dst)
                        if ty == AssemblyType::Double &&
                            (op == BinaryOp::Add
                            || op == BinaryOp::Sub
                            || op == BinaryOp::And
                            || op == BinaryOp::Or
                            || op == BinaryOp::DivDouble
                            || op == BinaryOp::Xor)
                            && is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(ty, dst.clone(), Operand::Reg(Reg::XMM15)));
                        f.instructions
                            .push(Instruction::Binary(op, ty, src, Operand::Reg(Reg::XMM15)));
                        f.instructions
                            .push(Instruction::Mov(ty, Operand::Reg(Reg::XMM15), dst));
                    }
                    // Add, Sub, Or, And, Xor, operands can't both be on stack
                    Instruction::Binary(op, ty, src, dst)
                        if (op == BinaryOp::Add
                            || op == BinaryOp::Sub
                            || op == BinaryOp::And
                            || op == BinaryOp::DivDouble
                            || op == BinaryOp::Or
                            || op == BinaryOp::Xor)
                            && is_mem(&src)
                            && is_mem(&dst) =>
                    {
                        let reg_src = temp_src_reg(ty);
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(reg_src)));
                        f.instructions
                            .push(Instruction::Binary(op, ty, Operand::Reg(reg_src), dst));
                    }
                    // Sal, Sar, shl and shr must use CL for src if not a immediate
                    Instruction::Binary(op, ty, src, dst)
                        if matches!(op, BinaryOp::Sal | BinaryOp::Sar | BinaryOp::Shl | BinaryOp::Shr)
                            && !matches!(src, Operand::Imm(_)) =>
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
                    Instruction::Binary(BinaryOp::Mul, ty, src, dst)
                        if is_mem(&dst) =>
                    {
                        let reg_dst = temp_dst_reg(ty);
                        f.instructions
                            .push(Instruction::Mov(ty, src, Operand::Reg(reg_dst)));
                        f.instructions.push(Instruction::Binary(
                            BinaryOp::Mul,
                            ty,
                            dst.clone(),
                            Operand::Reg(reg_dst),
                        ));
                        f.instructions
                            .push(Instruction::Mov(ty, Operand::Reg(reg_dst), dst));
                    }
                    // Movsx src can't be immediate and dst must be a register
                    Instruction::Movsx(src, dst) if !matches!(dst, Operand::Reg(_)) || matches!(src, Operand::Imm(_)) =>
                    {
                        f.instructions
                            .push(Instruction::Mov(AssemblyType::Longword, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Movsx(Operand::Reg(Reg::R10), Operand::Reg(Reg::R11)));
                        f.instructions
                            .push(Instruction::Mov(AssemblyType::Quadword, Operand::Reg(Reg::R11), dst));
                    }
                    // Add, Sub, Mul, And, Or, Xor, operands can't have immediates larger than a signed int
                    Instruction::Binary(op, ty, src, dst)
                        if (op == BinaryOp::Add
                            || op == BinaryOp::Sub
                            || op == BinaryOp::Mul
                            || op == BinaryOp::And
                            || op == BinaryOp::Xor
                            || op == BinaryOp::Or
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
                            .push(Instruction::Mov(AssemblyType::Quadword, src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Push(Operand::Reg(Reg::R10)));
                    }
                    // Pushq can't have SSE register 
                    Instruction::Push(Operand::Reg(src)) if src.is_sse() =>
                    {
                        f.instructions
                            .push(Instruction::Binary(BinaryOp::Sub, AssemblyType::Quadword, Operand::Imm(8), Operand::Reg(Reg::SP)));
                        f.instructions
                            .push(Instruction::Mov(AssemblyType::Quadword, Operand::Reg(src), Operand::Mem(Reg::SP, 0)));
                    }
                    // Cvttsd2si destination must be a register
                    Instruction::Cvttsd2si(ty, src, dst) if is_mem(&dst) => {
                        f.instructions.push(Instruction::Cvttsd2si(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions.push(Instruction::Mov(ty, Operand::Reg(Reg::R10), dst));
                    }
                    // Cvtsi2sd can't have immediate src and must have register destination 
                    Instruction::Cvtsi2sd(ty, src, dst) if matches!(src, Operand::Imm(_)) || is_mem(&dst) => {
                        f.instructions.push(Instruction::Mov(ty, src, Operand::Reg(Reg::R10)));
                        f.instructions.push(Instruction::Cvtsi2sd(ty, Operand::Reg(Reg::R10), Operand::Reg(Reg::XMM15)));
                        f.instructions.push(Instruction::Mov(AssemblyType::Double, Operand::Reg(Reg::XMM15), dst));
                    }
                    // Lea destination must be a register 
                    Instruction::Lea(src, dst) if is_mem(&dst) =>
                    {
                        f.instructions
                            .push(Instruction::Lea(src, Operand::Reg(Reg::R10)));
                        f.instructions
                            .push(Instruction::Mov(AssemblyType::Quadword, Operand::Reg(Reg::R10), dst));
                    }
                    i => f.instructions.push(i),
                }
            }
        }
    }

    fn make_assembly_symbols(&mut self) {
        for s in self.context.symbols.iter() {
            let entry = match s.1.attr {
                symbols::SymbolAttr::VarLocal => {
                    let ty = self.type_assembly_type(&s.1.symbol_type);
                    symbols::AssemblySymbolEntry::Obj { ty, is_static: false, is_constant: false }
                }
                symbols::SymbolAttr::VarStatic { initial_value:_, global:_ } => {
                    let ty = self.type_assembly_type(&s.1.symbol_type);
                    symbols::AssemblySymbolEntry::Obj { ty, is_static: true, is_constant: false }
                }
                symbols::SymbolAttr::Fn { defined, global:_ }=> {
                    symbols::AssemblySymbolEntry::Fn { defined }
                }
            };
            self.context.assembly_symbols.insert(s.0.clone(), entry);
        }
    }
}
