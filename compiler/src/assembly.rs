use core::prelude::v1;

use crate::context::Context;
use crate::tacky;

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Program {
    pub fns: Vec<FnDef>,
    pub vars: Vec<StackVar>,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct FnDef {
    pub name: String,
    pub instructions: Vec<Instruction>,
    pub stack_size: i32,
    pub global: bool,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct StackVar {
    pub name: String,
    pub global: bool,
    pub init: i32,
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
    And,
    Or,
    Xor,
    Sal,
    Sar,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum ConditionCode {
    E,
    NE,
    G,
    GE,
    L,
    LE,
}

impl ConditionCode {
    fn emit(&self) -> &str {
        match *self {
            Self::E => "e",
            Self::NE => "ne",
            Self::L => "l",
            Self::LE => "le",
            Self::G => "g",
            Self::GE => "ge",
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Instruction {
    AllocateStack(i32),
    DeallocateStack(i32),
    Mov(Operand, Operand),
    Unary(UnaryOp, Operand),
    Binary(BinaryOp, Operand, Operand),
    Idiv(Operand),
    Cdq,
    Ret,
    Cmp(Operand, Operand),
    Jmp(String),
    JmpCc(ConditionCode, String),
    SetCc(ConditionCode, Operand),
    Label(String),
    Push(Operand),
    Call(String),
}

impl Instruction {
    fn emit(&self) -> String {
        match self {
            Self::AllocateStack(v) => {
                format!("    subq ${}, %rsp\n", v)
            }
            Self::DeallocateStack(v) => {
                format!("    addq ${}, %rsp\n", v)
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
                BinaryOp::And => format!("    andl {}, {}\n", src.emit(), dst.emit()),
                BinaryOp::Xor => format!("    xorl {}, {}\n", src.emit(), dst.emit()),
                BinaryOp::Or => format!("    orl {}, {}\n", src.emit(), dst.emit()),
                BinaryOp::Sal => format!("    sall {}, {}\n", src.emit_1byte(), dst.emit()),
                BinaryOp::Sar => format!("    sarl {}, {}\n", src.emit_1byte(), dst.emit()),
            },
            Self::Idiv(src) => format!("    idivl {}\n", src.emit()),
            Self::Ret => "    movq %rbp, %rsp\n    popq %rbp\n    ret\n".to_string(),
            Self::Cdq => "    cdq\n".to_string(),
            Self::JmpCc(code, label) => format!("    j{} .L{}\n", code.emit(), &label),
            Self::SetCc(code, src) => format!("    set{} {}\n", code.emit(), src.emit_1byte()),
            Self::Cmp(src1, src2) => format!("    cmpl {}, {}\n", src1.emit(), src2.emit()),
            Self::Jmp(label) => format!("    jmp .L{}\n", &label),
            Self::Label(label) => format!(".L{}:\n", &label),
            Self::Push(src) => format!("    pushq {}\n", src.emit_8byte()),
            Self::Call(label) => format!("    call {}\n", &label),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Operand {
    Imm(i32),
    Reg(Reg),
    Pseudo(String),
    Stack(i32),
    Data(String),
}

impl Operand {
    fn emit(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Reg(r) => r.emit_4byte(),
            Self::Stack(o) => format!("{o}(%rbp)"),
            Self::Pseudo(_) => panic!("Pseudo register cannot be emitted"),
            Self::Data(d) => format!("{d}(%rip)"),

        }
    }

    fn emit_8byte(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Reg(r) => r.emit_8byte(),
            Self::Stack(o) => format!("{o}(%rbp)"),
            Self::Pseudo(_) => panic!("Pseudo register cannot be emitted"),
            Self::Data(d) => format!("{d}(%rip)"),
        }
    }

    fn emit_1byte(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Reg(r) => r.emit_1byte(),
            Self::Stack(o) => format!("{o}(%rbp)"),
            Self::Pseudo(_) => panic!("Pseudo register cannot be emitted"),
            Self::Data(d) => format!("{d}(%rip)"),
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

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Reg {
    AX,
    CX,
    DX,
    DI,
    SI,
    R8,
    R9,
    R10,
    R11,
}

impl Reg {
    fn emit_8byte(&self) -> String {
        match self {
            Self::AX => "%rax".to_string(),
            Self::CX => "%rcx".to_string(),
            Self::DX => "%rdx".to_string(),
            Self::DI => "%rdi".to_string(),
            Self::SI => "%rsi".to_string(),
            Self::R8 => "%r8".to_string(),
            Self::R9 => "%r9".to_string(),
            Self::R10 => "%r10".to_string(),
            Self::R11 => "%r11".to_string(),
        }
    }

    fn emit_4byte(&self) -> String {
        match self {
            Self::AX => "%eax".to_string(),
            Self::CX => "%ecx".to_string(),
            Self::DX => "%edx".to_string(),
            Self::DI => "%edi".to_string(),
            Self::SI => "%esi".to_string(),
            Self::R8 => "%r8d".to_string(),
            Self::R9 => "%r9d".to_string(),
            Self::R10 => "%r10d".to_string(),
            Self::R11 => "%r11d".to_string(),
        }
    }

    fn emit_1byte(&self) -> String {
        match self {
            Self::AX => "%al".to_string(),
            Self::CX => "%cl".to_string(),
            Self::DX => "%dl".to_string(),
            Self::DI => "%dil".to_string(),
            Self::SI => "%sil".to_string(),
            Self::R8 => "%r8b".to_string(),
            Self::R9 => "%r9b".to_string(),
            Self::R10 => "%r10b".to_string(),
            Self::R11 => "%r11b".to_string(),
        }
    }
}

impl Program {
    pub fn emit(&self, context: &Context) -> String {
        // TODO: Just a guess, one page
        let mut output = String::with_capacity(4096);

        for v in &self.vars {
            if v.global {
                output += &format!("    .globl {}\n", &v.name);
            }
            if v.init != 0 {
                output += "    .data\n";
                output += "    .align 4\n";
                output += &format!("{}:\n", &v.name);
                output += &format!("    .long {}\n", v.init);
            } else {
                output += "    .bss\n";
                output += "    .align 4\n";
                output += &format!("{}:\n", &v.name);
                output += "    .zero 4\n";
            }
        }

        for f in &self.fns {
            output += "    .text\n";
            if f.global {
                output += &format!("    .globl {}\n", &f.name);
            }
            output += &format!("{}:\n", &f.name);
            output += "    pushq %rbp\n";
            output += "    movq %rsp, %rbp\n";
            for i in &f.instructions {
                output += &i.emit()
            }
        }

        output += "    .section	.note.gnu-stack,\"\",@progbits\n";

        output
    }
}
