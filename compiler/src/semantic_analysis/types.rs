
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Type {
    Int,
    Fn{
        param_count: usize
    }
}