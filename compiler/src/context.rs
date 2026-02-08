use crate::error::CompilerError;
use crate::tokenizer::tokens;
use crate::semantic_analysis::symbols;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

const CLEAR: &str = "\x1b[0m";
const RED: &str = "\x1b[0;31m";
const YELLOW: &str = "\x1b[0;33m";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn len(&self) -> u32 {
        self.end - self.start
    }

    pub fn join(&mut self, other: Span) {
        self.start = self.start.min(other.start);
        self.end = self.end.min(other.end);
    }

    pub fn joined(&self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.min(other.end),
        }
    }
}

impl From<tokens::Token> for Span {
    fn from(value: tokens::Token) -> Self {
        Span {
            start: value.position,
            end: value.position + (value.len as u32),
        }
    }
}

#[derive(Debug, Default)]
pub struct Context {
    // Compiler status
    pub errors: AtomicUsize,
    pub warnings: AtomicUsize,
    // Source file information
    pub file_path: PathBuf,
    pub source_code: String,
    pub line_starts: Vec<u32>,
    // Translation unit information
    pub symbols: HashMap<String, symbols::SymbolEntry>,
    pub assembly_symbols: HashMap<String, symbols::AssemblySymbolEntry>,
    // Other
    pub unique_counter: AtomicUsize,
}

impl Context {
    pub fn new(source_file: PathBuf) -> std::io::Result<Context> {
        let source = std::fs::read_to_string(&source_file)?;
        let line_starts: Vec<u32> = source
            .as_bytes()
            .iter()
            .enumerate()
            .filter_map(|c| {
                if *c.1 == b'\n' {
                    Some((c.0 + 1) as u32)
                } else if c.0 == 0 {
                    Some(0)
                } else {
                    None
                }
            })
            .collect();

        Ok(Context {
            errors: AtomicUsize::new(0),
            warnings: AtomicUsize::new(0),
            file_path: source_file,
            source_code: source,
            line_starts,
            symbols: HashMap::new(),
            assembly_symbols: HashMap::new(),
            unique_counter: AtomicUsize::new(0),
        })
    }

    pub fn check_status(&self) -> bool {
        let errors = self.errors.load(Ordering::SeqCst);
        let warnings = self.warnings.load(Ordering::SeqCst);
        if errors > 0 {
            println!("{} errors", errors);
            if warnings > 0 {
                println!("{} warnings", warnings);
            }
            return false;
        }
        true
    }

    pub fn final_status(&self) {
        let warnings = self.warnings.load(Ordering::SeqCst);
        if warnings > 0 {
            println!("{} warnings", warnings);
        }
        println!("Finished compiling '{}'", self.file_path.display());
    }

    pub fn report_error(&self, error: CompilerError) {
        match error.span {
            None => self.report_error_message(error.message),
            Some(s) => {
                self.report_error_diagnostic(error.message, s.start as usize, s.len() as usize)
            }
        }
    }

    pub fn report_error_diagnostic(&self, message: String, source_start: usize, source_len: usize) {
        self.errors.fetch_add(1, Ordering::SeqCst);
        let (start_line, start_col) = self.line_col_for_pos(source_start);
        let message = format!("{RED}ERROR{CLEAR}: {}", message);
        let location = format!(
            "{}:{}:{}",
            self.file_path.display(),
            start_line + 1,
            start_col + 1
        );
        let line_str = self.line_str(start_line);
        let underline_gap = " ".repeat(start_col);
        let underline = "^".repeat(source_len);
        eprintln!(
            "{}\n{}\n{}\n{}{RED}{}{CLEAR}",
            message, location, line_str, underline_gap, underline
        );
    }

    pub fn report_error_message(&self, message: String) {
        self.errors.fetch_add(1, Ordering::SeqCst);
        eprintln!("{RED}ERROR{CLEAR}: {}", message);
    }

    pub fn report_warn_diagnostic(&self, message: String, source_start: usize, source_len: usize) {
        self.warnings.fetch_add(1, Ordering::SeqCst);
        let (start_line, start_col) = self.line_col_for_pos(source_start);
        let message = format!("{YELLOW}WARN{CLEAR}: {}", message);
        let location = format!(
            "{}:{}:{}",
            self.file_path.display(),
            start_line + 1,
            start_col + 1
        );
        let line_str = self.line_str(start_line);
        let underline_gap = " ".repeat(start_col);
        let underline = "^".repeat(source_len);
        eprintln!(
            "{}\n{}\n{}\n{}{RED}{}{CLEAR}",
            message, location, line_str, underline_gap, underline
        );
    }

    pub fn report_warn_messages(&self, message: String) {
        self.warnings.fetch_add(1, Ordering::SeqCst);
        eprintln!("{YELLOW}WARN{CLEAR}: {}", message);
    }

    pub fn unique_number(&self) -> usize {
        self.unique_counter.fetch_add(1, Ordering::SeqCst)
    }

    /// Get the corresponding line and column for a position
    fn line_col_for_pos(&self, pos: usize) -> (usize, usize) {
        // NOTE: This could be a binary search
        let mut line: usize = 0;
        for l in self.line_starts.iter().enumerate().rev() {
            if (*l.1 as usize) <= pos {
                line = l.0;
                break;
            }
        }
        (line, pos - self.line_starts[line] as usize)
    }

    /// Get the corresponding string for a line
    fn line_str(&self, line: usize) -> &str {
        let start = self.line_starts[line] as usize;
        let end = if self.line_starts.len() <= line {
            self.line_starts[line + 1] as usize
        } else {
            // Find end of line or end of file
            match self.source_code[start..].find('\n') {
                Some(p) => start + p,
                None => self.source_code.len(),
            }
        };

        // Source is utf-8
        // Line starts do not cross utf-8 character boundaries
        unsafe { str::from_utf8_unchecked(&self.source_code.as_bytes()[start..end]) }
    }

    pub fn token_string(&self, token: tokens::Token) -> &str {
        let start = token.position as usize;
        let end = (token.position + (token.len as u32)) as usize;
        // Source is utf-8
        // We are assuming the token has not been altered since generated by the lexer
        unsafe { str::from_utf8_unchecked(&self.source_code.as_bytes()[start..end]) }
    }

    pub fn span_string(&self, span: Span) -> &str {
        // Source is utf-8
        // We are assuming the token has not been altered since generated by the lexer
        unsafe {
            str::from_utf8_unchecked(
                &self.source_code.as_bytes()[(span.start as usize)..(span.end as usize)],
            )
        }
    }
}
