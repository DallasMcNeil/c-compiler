#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Type {
    Int,
    Long,
    UInt,
    ULong,
    Double,
    Fn(Box<FnType>),
}

impl Type {
    pub fn signed(&self) -> bool {
        match self {
            Type::Int | Type::Long => true,
            Type::UInt | Type::ULong => false,
            Type::Double => true,
            Type::Fn(_) => panic!("Fn can't be signed"),
        }
    }

    pub fn is_signed_int(&self) -> bool {
        match self {
            Type::Int | Type::Long => true,
            _ => false,
        }
    }

    pub fn is_unsigned_int(&self) -> bool {
        match self {
            Type::UInt | Type::ULong => true,
            _ => false,
        }
    }

    pub fn size(&self) -> i32 {
        match self {
            Type::Int => 4,
            Type::UInt => 4,
            Type::Long => 8,
            Type::ULong => 8,
            Type::Double => 8,
            Type::Fn(_) => panic!("Fn doesn't have size"),
        }
    }

    pub fn alignment(&self) -> i32 {
        match self {
            Type::Int => 4,
            Type::UInt => 4,
            Type::Long => 8,
            Type::ULong => 8,
            Type::Double => 8,
            Type::Fn(_) => panic!("Fn doesn't have alignment"),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct FnType {
    pub params: Vec<Type>,
    pub ret: Type,
}