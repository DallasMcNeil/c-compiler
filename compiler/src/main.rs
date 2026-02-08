// mod assembly;
// mod assembly_generator;
// mod semantic_analysis;
// mod tacky;
// mod tacky_generator;
// mod types;
// mod symbols;

mod context;
mod error;

mod tokenizer;
mod parser;
mod semantic_analysis;
mod tacky;
mod codegen;

use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;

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
    /// Lex, parse, and validate the program
    #[arg(long)]
    validate: bool,
    /// Lex, parse, validate and do TACKY IR generation for the program
    #[arg(long)]
    tacky: bool,
    /// Lex, parse, validate, TACKY IR and assembly code generation for the program
    #[arg(long)]
    codegen: bool,
    /// Source C file to compile
    source: PathBuf,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let mut context = match context::Context::new(args.source.clone()) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Failed to open '{}', {}", args.source.display(), e);
            return ExitCode::FAILURE;
        }
    };

    let tokens = tokenizer::tokenizer::tokenize(&context);
    if !context.check_status() {
        println!("Failed to lex program");
        return ExitCode::FAILURE;
    }
    if args.lex {
        dbg!(tokens);
        return ExitCode::SUCCESS;
    }

    let ast = parser::parser::parse(&context, &tokens);
    if !context.check_status() {
        println!("Failed to parse program");
        return ExitCode::FAILURE;
    }
    if args.parse {
        dbg!(ast);
        return ExitCode::SUCCESS;
    }

    // Semantic analysis and AST modifications
    // Identifiers
    let ast = semantic_analysis::identifier_resolution::validate(&context, ast);
    // Type checking
    let ast = semantic_analysis::type_checking::validate(&mut context, ast);
    // Loop and other label resolution
    let ast = semantic_analysis::goto_labels::validate(&context, ast);
    let ast = semantic_analysis::switch_labels::validate(&context, ast);
    let ast = semantic_analysis::loop_labels::validate(&context, ast);
    if !context.check_status() {
        println!("Failed to validate program");
        return ExitCode::FAILURE;
    }
    if args.validate {
        dbg!(ast);
        dbg!(context.symbols);
        return ExitCode::SUCCESS;
    }

    let tacky = tacky::tacky_generator::generate(&mut context, &ast);
    if !context.check_status() {
        println!("Failed to generate TACKY");
        return ExitCode::FAILURE;
    }
    if args.tacky {
        dbg!(tacky);
        dbg!(context.symbols);
        return ExitCode::SUCCESS;
    }

    let assembly = codegen::assembly_generator::generate(&mut context, tacky);
    if !context.check_status() {
        println!("Failed to generate assembly");
        return ExitCode::FAILURE;
    }
    if args.codegen {
        dbg!(assembly);
        dbg!(context.assembly_symbols);
        return ExitCode::SUCCESS;
    }

    let assembly = assembly.emit(&context);

    let assembly_file = args.source.with_extension("s");
    std::fs::write(assembly_file, assembly).expect("Could not write assembly");

    context.final_status();

    ExitCode::SUCCESS
}

// TODO:
// - Chapter 3 extra credit
// - Move on to chapter 4
