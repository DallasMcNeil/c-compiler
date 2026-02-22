
use crate::context::Context;
use crate::semantic_analysis::symbols::StaticInit;
use crate::tacky::tacky;
use crate::parser::ast;

#[derive(Debug, PartialEq, Clone)]
pub struct Program {
    pub fns: Vec<FnDef>,
    pub vars: Vec<StaticVar>,
    pub consts: Vec<StaticConst>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct FnDef {
    pub name: String,
    pub instructions: Vec<Instruction>,
    pub stack_size: i32,
    pub global: bool,
}

#[derive(Debug, PartialEq, Clone)]
pub struct StaticVar {
    pub name: String,
    pub global: bool,
    pub init: StaticInit,
    pub alignment: i32,
}

#[derive(Debug, PartialEq, Clone)]
pub struct StaticConst {
    pub name: String,
    pub init: StaticInit,
    pub alignment: i32,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum AssemblyType {
    Longword,
    Quadword,
    Double,
}

impl AssemblyType {
    pub fn size(&self) -> i32 {
        match self {
            AssemblyType::Longword => 4,
            AssemblyType::Quadword => 8,
            AssemblyType::Double => 8,
        }
    }

    pub fn postfix(&self) -> &str {
        match self {
            AssemblyType::Longword => "l",
            AssemblyType::Quadword => "q",
            AssemblyType::Double => "sd",
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UnaryOp {
    Neg,
    Not,
    Shr,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Sal,
    Sar,
    Shl,
    Shr,
    DivDouble,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ConditionCode {
    E,
    NE,
    G,
    GE,
    L,
    LE,
    A,
    AE,
    B,
    BE,
    P,
}

impl ConditionCode {
    fn emit(&self) -> &str {
        match *self {
            Self::E => "e",
            Self::NE => "ne",
            Self::G => "g",
            Self::GE => "ge",
            Self::L => "l",
            Self::LE => "le",
            Self::A => "a",
            Self::AE => "ae",
            Self::B => "b",
            Self::BE => "be",
            Self::P => "p",
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Instruction {
    Mov(AssemblyType, Operand, Operand),
    Movsx(Operand, Operand),
    MovZeroExtend(Operand, Operand),
    Unary(UnaryOp, AssemblyType, Operand),
    Binary(BinaryOp, AssemblyType, Operand, Operand),
    Idiv(AssemblyType, Operand),
    Div(AssemblyType, Operand),
    Cdq(AssemblyType),
    Ret,
    Cmp(AssemblyType, Operand, Operand),
    Jmp(String),
    JmpCc(ConditionCode, String),
    SetCc(ConditionCode, Operand),
    Label(String),
    Push(Operand),
    Call(String),
    Cvttsd2si(AssemblyType, Operand, Operand),
    Cvtsi2sd(AssemblyType, Operand, Operand),
    Lea(Operand, Operand),
}

impl Instruction {
    fn emit(&self) -> String {
        match self {
            Self::Mov(ty, src, dst) => format!("    mov{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty)),
            Self::Movsx(src, dst) => format!("    movslq {}, {}\n", src.emit_longword(), dst.emit_quadword()),
            Self::Unary(op, ty, src) => match op {
                UnaryOp::Neg => format!("    neg{} {}\n", ty.postfix(), src.emit(*ty)),
                UnaryOp::Not => format!("    not{} {}\n", ty.postfix(), src.emit(*ty)),
                UnaryOp::Shr => format!("    shr{} {}\n", ty.postfix(), src.emit(*ty)),
            },
            Self::Binary(op, ty, src, dst) => match op {
                BinaryOp::Add => format!("    add{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty)),
                BinaryOp::Sub => format!("    sub{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty)),
                BinaryOp::Mul if *ty == AssemblyType::Double => format!("    mulsd {}, {}\n", src.emit(*ty), dst.emit(*ty)),
                BinaryOp::Mul => format!("    imul{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty)),
                BinaryOp::And => format!("    and{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty)),
                BinaryOp::Xor if *ty == AssemblyType::Double => format!("    xorpd {}, {}\n", src.emit(*ty), dst.emit(*ty)),
                BinaryOp::Xor => format!("    xor{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty)),
                BinaryOp::Or => format!("    or{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty)),
                BinaryOp::Sal => format!("    sal{} {}, {}\n", ty.postfix(), src.emit_byte(), dst.emit(*ty)),
                BinaryOp::Sar => format!("    sar{} {}, {}\n", ty.postfix(), src.emit_byte(), dst.emit(*ty)),
                BinaryOp::Shl => format!("    shl{} {}, {}\n", ty.postfix(), src.emit_byte(), dst.emit(*ty)),
                BinaryOp::Shr => format!("    shr{} {}, {}\n", ty.postfix(), src.emit_byte(), dst.emit(*ty)),
                BinaryOp::DivDouble => format!("    div{} {}, {}\n", ty.postfix(), src.emit_byte(), dst.emit(*ty)),
            },
            Self::Idiv(ty, src) => format!("    idiv{} {}\n", ty.postfix(), src.emit(*ty)),
            Self::Div(ty, src) => format!("    div{} {}\n", ty.postfix(), src.emit(*ty)),
            Self::Ret => "    movq %rbp, %rsp\n    popq %rbp\n    ret\n".to_string(),
            Self::Cdq(ty) => match ty {
                AssemblyType::Longword => "    cdq\n".to_string(),
                AssemblyType::Quadword => "    cqo\n".to_string(),
                AssemblyType::Double => unreachable!(),
            }
            Self::JmpCc(code, label) => format!("    j{} .L{}\n", code.emit(), &label),
            Self::SetCc(code, src) => format!("    set{} {}\n", code.emit(), src.emit_byte()),
            Self::Cmp(ty, src1, src2) if *ty == AssemblyType::Double => format!("    comisd {}, {}\n", src1.emit(*ty), src2.emit(*ty)),
            Self::Cmp(ty, src1, src2) => format!("    cmp{} {}, {}\n", ty.postfix(), src1.emit(*ty), src2.emit(*ty)),
            Self::Jmp(label) => format!("    jmp .L{}\n", &label),
            Self::Label(label) => format!(".L{}:\n", &label),
            Self::Push(src) => format!("    pushq {}\n", src.emit_quadword()),
            Self::Call(label) => format!("    call {}\n", &label),
            Self::Cvtsi2sd(ty, src, dst) => format!("    cvtsi2sd{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty) ),
            Self::Cvttsd2si(ty, src, dst) => format!("    cvttsd2si{} {}, {}\n", ty.postfix(), src.emit(*ty), dst.emit(*ty) ),
            Self::Lea(src, dst) => format!("    leaq {}, {}\n", src.emit_quadword(), dst.emit_quadword() ),
            Self::MovZeroExtend(_, _) => unreachable!(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Operand {
    Imm(i64),
    Reg(Reg),
    Pseudo(String),
    Mem(Reg, i32),
    Data(String),
}

impl Operand {
    fn emit(&self, ty: AssemblyType) -> String {
        match ty {
            AssemblyType::Longword => self.emit_longword(),
            AssemblyType::Quadword => self.emit_quadword(),
            AssemblyType::Double => self.emit_quadword(),
        }
    }

    fn emit_quadword(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Reg(r) => r.emit_quadword(),
            Self::Mem(r, o) => format!("{o}({})", r.emit_quadword()),
            Self::Pseudo(_) => panic!("Pseudo register cannot be emitted"),
            Self::Data(d) => format!("{d}(%rip)"),
        }
    }

    fn emit_longword(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Reg(r) => r.emit_longword(),
            Self::Mem(r, o) => format!("{o}({})", r.emit_quadword()),
            Self::Pseudo(_) => panic!("Pseudo register cannot be emitted"),
            Self::Data(d) => format!("{d}(%rip)"),
        }
    }

    fn emit_byte(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Reg(r) => r.emit_byte(),
            Self::Mem(r, o) => format!("{o}({})", r.emit_quadword()),
            Self::Pseudo(_) => panic!("Pseudo register cannot be emitted"),
            Self::Data(d) => format!("{d}(%rip)"),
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
    SP,
    BP,

    XMM0,
    XMM1,
    XMM2,
    XMM3,
    XMM4,
    XMM5,
    XMM6,
    XMM7,
    XMM14,
    XMM15,
}

impl Reg {
    fn emit(&self, ty: AssemblyType) -> String {
        match ty {
            AssemblyType::Longword => self.emit_longword(),
            AssemblyType::Quadword => self.emit_quadword(),
            AssemblyType::Double => self.emit_quadword(),
        }
    }

    fn emit_quadword(&self) -> String {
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
            Self::SP => "%rsp".to_string(),
            Self::BP => "%rbp".to_string(),
            Self::XMM0 => "%xmm0".to_string(),
            Self::XMM1 => "%xmm1".to_string(),
            Self::XMM2 => "%xmm2".to_string(),
            Self::XMM3 => "%xmm3".to_string(),
            Self::XMM4 => "%xmm4".to_string(),
            Self::XMM5 => "%xmm5".to_string(),
            Self::XMM6 => "%xmm6".to_string(),
            Self::XMM7 => "%xmm7".to_string(),
            Self::XMM14 => "%xmm14".to_string(),
            Self::XMM15 => "%xmm15".to_string(),
        }
    }

    fn emit_longword(&self) -> String {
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
            Self::SP => "%esp".to_string(),
            Self::BP => "%ebp".to_string(),
            Self::XMM0 => "%xmm0".to_string(),
            Self::XMM1 => "%xmm1".to_string(),
            Self::XMM2 => "%xmm2".to_string(),
            Self::XMM3 => "%xmm3".to_string(),
            Self::XMM4 => "%xmm4".to_string(),
            Self::XMM5 => "%xmm5".to_string(),
            Self::XMM6 => "%xmm6".to_string(),
            Self::XMM7 => "%xmm7".to_string(),
            Self::XMM14 => "%xmm14".to_string(),
            Self::XMM15 => "%xmm15".to_string(),
        }
    }

    fn emit_byte(&self) -> String {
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
            Self::SP => "%spb".to_string(),
            Self::BP => "%rpb".to_string(),
            Self::XMM0 => "%xmm0".to_string(),
            Self::XMM1 => "%xmm1".to_string(),
            Self::XMM2 => "%xmm2".to_string(),
            Self::XMM3 => "%xmm3".to_string(),
            Self::XMM4 => "%xmm4".to_string(),
            Self::XMM5 => "%xmm5".to_string(),
            Self::XMM6 => "%xmm6".to_string(),
            Self::XMM7 => "%xmm7".to_string(),
            Self::XMM14 => "%xmm14".to_string(),
            Self::XMM15 => "%xmm15".to_string(),
        }
    }

    pub fn is_sse(&self) -> bool {
        matches!(self, Self::XMM0 | Self::XMM1 |Self::XMM2 |Self::XMM3 |Self::XMM4 |Self::XMM5 |Self::XMM6 |Self::XMM7 | Self::XMM14 | Self::XMM15)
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
            
            match v.init {
                StaticInit::Int(0) => {
                    output += "    .bss\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .zero {}\n", v.alignment);
                }
                StaticInit::Int(i) => {
                    output += "    .data\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .long {}\n", i);
                }
                StaticInit::Long(0) => {
                    output += "    .bss\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .zero {}\n", v.alignment);
                }
                StaticInit::Long(i) => {
                    output += "    .data\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .quad {}\n", i);
                }
                StaticInit::UInt(0) => {
                    output += "    .bss\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .zero {}\n", v.alignment);
                }
                StaticInit::UInt(i) => {
                    output += "    .data\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .long {}\n", i);
                }
                StaticInit::ULong(0) => {
                    output += "    .bss\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .zero {}\n", v.alignment);
                }
                StaticInit::ULong(i) => {
                    output += "    .data\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .quad {}\n", i);
                }
                StaticInit::Double(f) => {
                    output += "    .data\n";
                    output += &format!("    .align {}\n", v.alignment);
                    output += &format!("{}:\n", &v.name);
                    output += &format!("    .quad {}\n", f.to_bits());
                }
            }
        }

        for c in &self.consts {
            match c.init {
                StaticInit::Double(f) => {
                    output += "    .section .rodata\n";
                    output += &format!("    .align {}\n", c.alignment);
                    output += &format!("{}:\n", &c.name);
                    output += &format!("    .quad {}\n", f.to_bits());
                }
                _ => unreachable!()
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
