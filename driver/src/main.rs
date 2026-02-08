use std::path::PathBuf;

use clap::Parser;
use std::process::ExitCode;

/// Dallas C Compiler Driver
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
    /// Lex, parse and do TACKY IR generation for the program
    #[arg(long)]
    tacky: bool,
    /// Lex, parse, TACKY IR and assembly code generation for the program
    #[arg(long)]
    codegen: bool,
    /// Output program assembly
    #[arg(short = 'S')]
    assemble: bool,
    /// Compile to object file
    #[arg(short = 'c')]
    object: bool,
    /// Libraries to link
    #[arg(short)]
    libs: Vec<String>,
    /// Source C file to compile
    source: PathBuf,
}

fn main() -> ExitCode {
    // TODO: Best way to invocate?
    let current_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dcc = current_dir
        .parent()
        .unwrap()
        .join("target")
        .join("debug")
        .join("dcc")
        .canonicalize()
        .unwrap();

    let args = Args::parse();

    let source_file = args.source;
    let output_file = source_file.with_extension("");
    let preprocessed_file = source_file.with_extension("i");
    let assembly_file = source_file.with_extension("s");

    // Preprocess file
    let status = std::process::Command::new("gcc")
        .args(["-E", "-P"])
        .arg(&source_file)
        .arg("-o")
        .arg(&preprocessed_file)
        .spawn()
        .expect("Could not execute preprocessor")
        .wait()
        .unwrap();
    if !status.success() {
        println!("Preprocessor failed");
        return ExitCode::from(status.code().unwrap_or(1) as u8);
    }

    // Compile file
    let mut dcc_command = std::process::Command::new(&dcc);
    if args.lex {
        dcc_command.arg("--lex");
    } else if args.parse {
        dcc_command.arg("--parse");
    } else if args.validate {
        dcc_command.arg("--validate");
    } else if args.tacky {
        dcc_command.arg("--tacky");
    } else if args.codegen {
        dcc_command.arg("--codegen");
    }
    let status = dcc_command
        .arg(&preprocessed_file)
        .spawn()
        .unwrap()
        .wait()
        .unwrap();
    if !status.success() {
        println!("Compiler failed");
        return ExitCode::from(status.code().unwrap_or(1) as u8);
    }

    if args.lex || args.parse || args.validate || args.codegen || args.tacky {
        return ExitCode::from(0);
    }

    std::fs::remove_file(&preprocessed_file).expect("Could not remove preprocessed file");

    // Link file
    if args.assemble {
        return ExitCode::SUCCESS;
    } else if args.object {
        let object_file = source_file.with_extension("o");
        let mut process = std::process::Command::new("gcc");
        process
            .arg("-c")
            .arg(&assembly_file)
            .arg("-o")
            .arg(&object_file);
        for l in args.libs {
            process.arg(format!("-l{l}"));
        }
        let status = process
            .spawn()
            .expect("Could not execute assembler/linker")
            .wait()
            .unwrap();
        if !status.success() {
            println!("Assembler or linker failed");
            return ExitCode::from(status.code().unwrap_or(1) as u8);
        }
    } else {
        let mut process = std::process::Command::new("gcc");
        process
            .arg(&assembly_file)
            .arg("-o")
            .arg(&output_file);
        for l in args.libs {
            process.arg(format!("-l{l}"));
        }
        let status = process
            .spawn()
            .expect("Could not execute assembler/linker")
            .wait()
            .unwrap();
        if !status.success() {
            println!("Assembler or linker failed");
            return ExitCode::from(status.code().unwrap_or(1) as u8);
        }
    }

    std::fs::remove_file(&assembly_file).expect("Could not remove assembly file");

    ExitCode::SUCCESS
}
