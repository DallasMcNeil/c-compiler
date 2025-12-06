mod error;
mod lexer;
mod ast;
mod parser;
mod assembly;

use std::path::PathBuf;
use std::process::ExitCode;
use clap::Parser;

/// Dallas C Compiler
#[derive(Parser, Debug)]
#[command(version)]
struct Args {
    /// Only do lexical analysis on the program
    #[arg(long)]
    lex: bool,
    /// Lex and parse the program
    #[arg(long)]
    parse: bool,
    /// Lex, parse and do code generation for the program
    #[arg(long)]
    codegen: bool,
    /// Source C file to compile
    source: PathBuf,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let tokens = match lexer::Source::tokenize(args.source.clone()) {
        Ok(t) => t,
        Err(e) => {
            println!("Failed to lex program");
            println!("{}", e); 
            return ExitCode::FAILURE;
        }
    };

    if args.lex {
        return ExitCode::SUCCESS;
    }

    let ast = match parser::Parser::parse(&tokens) {
        Ok(t) => t,
        Err(e) => {
            println!("Failed to parse program");
            println!("{}", e); 
            return ExitCode::FAILURE;
        }
    };

    if args.parse {
        return ExitCode::SUCCESS;
    }

    let assembly = assembly::AssemblyGenerator::generate(&tokens, &ast); 

    if args.codegen {
        return ExitCode::SUCCESS;
    }

    let assembly = assembly.emit();

    let assembly_file = args.source.with_extension("s");
    std::fs::write(assembly_file, assembly).expect("Could not write assembly");

    ExitCode::SUCCESS
}

