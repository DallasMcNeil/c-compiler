#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Type {
    Int,
    Long,
    Fn(Box<FnType>),
}

impl Type {
    pub fn alignment(&self) -> i32 {
        match self {
            Type::Int => 4,
            Type::Long => 8,
            Type::Fn(_) => panic!("Fn doesn't have alignment"),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct FnType {
    pub params: Vec<Type>,
    pub ret: Type,
}