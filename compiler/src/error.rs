
pub type CompilerResult<T> = Result<T, CompilerError>;

#[derive(Debug)]
pub struct CompilerError {
    pub diagnostic: String
}

impl CompilerError {

}

impl std::fmt::Display for CompilerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.diagnostic)
    }
}

impl std::error::Error for CompilerError {}


