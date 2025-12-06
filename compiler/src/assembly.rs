use crate::ast;
use crate::lexer::Source;

pub struct Program {
    fns: Vec<FnDef>
}

pub struct FnDef {
    name: String,
    instructions: Vec<Instruction>
}

pub enum Instruction {
    Mov(Operand, Operand),
    Ret,
}

impl Instruction {
    fn emit(&self) -> String {
        match self {
            Self::Mov(dst, src) => format!("    movl {}, {}\n", dst.emit(), src.emit()),
            Self::Ret => "    ret\n".to_string()
        }
    } 
}

pub enum Operand {
    Imm(i32),
    Register,
}

impl Operand {
    fn emit(&self) -> String {
        match self {
            Self::Imm(v) => format!("${v}"),
            Self::Register => "%eax".to_string()
        }
    } 
}

pub struct AssemblyGenerator<'a> {
    source: &'a Source,
}

impl<'a> AssemblyGenerator<'a> {
    pub fn generate(source:&Source, ast:&ast::Program) -> Program {
        let generator = AssemblyGenerator {
            source
        };
        generator.generate_program(ast)
    }

    fn generate_program(&self, ast:&ast::Program) -> Program {
        let fns = ast.fns.iter().map(|f| {
            self.generate_fn(f)
        }).collect();
        Program { fns }
    }

    fn generate_fn(&self, ast:&ast::FnDef) -> FnDef {
        let name = self.source.token_string(ast.id).to_string();
        let instructions = self.generate_stmt(&ast.body);
        FnDef { name, instructions }
    }

    fn generate_stmt(&self, ast:&ast::Stmt) -> Vec<Instruction> {
        match ast {
            ast::Stmt::Return(v) => {
                let src = self.generate_expr(v);
                vec![
                    Instruction::Mov(src, Operand::Register),
                    Instruction::Ret
                ]
            }
        }
    }

    fn generate_expr(&self, ast:&ast::Expr) -> Operand {
        match ast {
           ast::Expr::Constant(v) => Operand::Imm(*v) 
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
            for i in &f.instructions {
                output += &i.emit() 
            }
        }

        output += "    .size main, .-main\n";
        output += "    .section	.note.gnu-stack,\"\",@progbits\n";

        output
    }
}