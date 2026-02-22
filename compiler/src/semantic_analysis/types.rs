#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Type {
    Int,
    Long,
    UInt,
    ULong,
    Double,
    Pointer(Box<Type>),
    Fn(Box<FnType>),
}

impl Type {
    pub fn is_integer(&self) -> bool {
        match self {
            Type::Int | Type::Long | Type::UInt | Type::ULong => true,
            _ => false,
        }
    }

    pub fn is_signed(&self) -> bool {
        match self {
            Type::Int | Type::Long => true,
            Type::UInt | Type::ULong => false,
            Type::Double => true,
            Type::Pointer(_) => false,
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

    pub fn is_arithmetic(&self) -> bool {
        matches!(self, Type::UInt | Type::ULong | Type::Int | Type::Long | Type::Double)
    }

    pub fn is_pointer(&self) -> bool {
        matches!(self, Type::Pointer(_))
    }

    pub fn is_double(&self) -> bool {
        matches!(self, Type::Double)
    }

    pub fn size(&self) -> i32 {
        match self {
            Type::Int => 4,
            Type::UInt => 4,
            Type::Long => 8,
            Type::ULong => 8,
            Type::Double => 8,
            Type::Pointer(_) => 8,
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
            Type::Pointer(_) => 8,
            Type::Fn(_) => panic!("Fn doesn't have alignment"),
        }
    }

    pub fn common_type(&self, other: &Type) -> Type {
        if self == other {
            self.clone()
        } else if self == &Type::Double || other == &Type::Double {
            Type::Double
        } else if self.size() == other.size() {
            if self.is_signed() {
                other.clone()
            } else {
                self.clone()
            }
        } else if self.size() > other.size() {
            self.clone()
        } else {
            other.clone() 
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct FnType {
    pub params: Vec<Type>,
    pub ret: Type,
}