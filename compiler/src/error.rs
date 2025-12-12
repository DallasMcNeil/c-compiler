use crate::context::Span;

pub type CompilerResult<T> = Result<T, CompilerError>;

#[derive(Debug)]
pub struct CompilerError {
    pub message: String,
    pub span: Option<Span>,
}

impl CompilerError {
    pub fn new_diagnostic(message: String, span: impl Into<Span>) -> CompilerError {
        CompilerError {
            message,
            span: Some(span.into()),
        }
    }

    pub fn new_message(message: String) -> CompilerError {
        CompilerError {
            message,
            span: None,
        }
    }
}
