use core::alloc;
use std::collections::HashMap;

use crate::tacky;

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Program {
    pub fns: Vec<FnDef>,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct FnDef {
    pub name: String,
    pub instructions: Vec<Instruction>,
    pub stack_size: i32,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Instruction {
    AllocateStack(i32),
    Mov(Operand, Operand),
    Unary(UnaryOp, Operand),
    Binary(BinaryOp, Operand, Operand),
    Idiv(Operand),
    Cdq,
    Ret,
}

impl Instruction {
    fn emit(&self) -> String {
        match self {
            Self::AllocateStack(v) => {
                format!("    subq ${}, %rsp\n", v)
            }
            Self::Mov(dst, src) => format!("    movl {}, {}\n", dst.emit(), src.emit()),
            Self::Unary(op, src) => match op {
                UnaryOp::Neg => format!("    negl {}\n", src.emit()),
                UnaryOp::Not => format!("    notl {}\n", src.emit()),
            },
            Self::Binary(op, src, dst) => match op {
                BinaryOp::Add => format!("    addl {}, {}\n", src.emit(), dst.emit()),
                BinaryOp::Sub => format!("    subl {}, {}\n", src.emit(), dst.emit()),
                BinaryOp::Mul => format!("    imull {}, {}\n", src.emit(), dst.emit()),
            },
            Self::Idiv(src) => format!("    idivl {}\n", src.emit()),
            Self::Ret => "    movq %rbp, %rsp\n    popq %rbp\n    ret\n".to_string(),
            Self::Cdq => "    cdq\n".to_string(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Operand {
    Imm(i32),
    Reg(Reg),
    Pseudo(String),
    Stack(i32),
}

impl Operand {
    fn emit(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Reg(r) => r.emit(),
            Self::Stack(o) => format!("{o}(%rbp)"),
            Self::Pseudo(_) => panic!("Pseudo register cannot be emitted"),
        }
    }
}

impl From<tacky::Value> for Operand {
    fn from(value: tacky::Value) -> Self {
        match value {
            tacky::Value::Constant(v) => Self::Imm(v),
            tacky::Value::Var(v) => Self::Pseudo(v),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Reg {
    AX,
    DX,
    R10,
    R11,
}

impl Reg {
    fn emit(&self) -> String {
        match self {
            Self::AX => "%eax".to_string(),
            Self::DX => "%edx".to_string(),
            Self::R10 => "%r10d".to_string(),
            Self::R11 => "%r11d".to_string(),
        }
    }
}

impl Program {
    pub fn emit(&self) -> String {
        // TODO: Just a guess, one page
        let mut output = String::with_capacity(4096);

        output += "    .text\n";
        output += "    .globl main\n";
        output += "    .type main, @function\n";
        for f in &self.fns {
            output += &format!("{}:\n", &f.name);
            output += "    pushq %rbp\n";
            output += "    movq %rsp, %rbp\n";
            for i in &f.instructions {
                output += &i.emit()
            }
        }

        output += "    .size main, .-main\n";
        output += "    .section	.note.gnu-stack,\"\",@progbits\n";

        output
    }
}
