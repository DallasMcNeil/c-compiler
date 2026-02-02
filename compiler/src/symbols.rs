use crate::assembly::AssemblyType;
use crate::types::Type;
use crate::ast;


#[derive(Debug)]
pub struct SymbolEntry {
    pub symbol_type: Type,
    pub attr: SymbolAttr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SymbolAttr {
    Fn{defined:bool, global:bool},
    VarStatic{initial_value: InitialValue, global:bool},
    VarLocal,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InitialValue {
    Tentative,
    Init(StaticInit),
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StaticInit {
    Int(i32),
    Long(i64),
    UInt(u32),
    ULong(u64),
    Double(f64),
}

pub fn const_to_static_init(ty: Type, value: &ast::Const) -> StaticInit {
    let value:i128 = match value {
        ast::Const::Int(v) => *v as i128,
        ast::Const::Long(v) => *v as i128,
        ast::Const::UInt(v) => *v as i128,
        ast::Const::ULong(v) => *v as i128,
        ast::Const::Double(v) => *v as i128,
    };
    match ty {
        Type::Int => StaticInit::Int(value as i32),
        Type::Long => StaticInit::Long(value as i64),
        Type::UInt => StaticInit::UInt(value as u32),
        Type::ULong => StaticInit::ULong(value as u64),
        Type::Double => StaticInit::Double(value as f64),
        Type::Fn(_) => unreachable!()
    }
}

pub fn const_to_other_const(ty: &Type, value: &ast::Const) -> ast::Const {
    let value:i128 = match value {
        ast::Const::Int(v) => *v as i128,
        ast::Const::Long(v) => *v as i128,
        ast::Const::UInt(v) => *v as i128,
        ast::Const::ULong(v) => *v as i128,
        ast::Const::Double(v) => *v as i128,
    };
    match ty {
        Type::Int => ast::Const::Int(value as i32),
        Type::Long => ast::Const::Long(value as i64),
        Type::UInt => ast::Const::UInt(value as u32),
        Type::ULong => ast::Const::ULong(value as u64),
        Type::Double => ast::Const::Double(value as f64),
        Type::Fn(_) => unreachable!()
    }
}

#[derive(Debug)]
pub enum AssemblySymbolEntry {
    Obj{ty:AssemblyType, is_static:bool},
    Fn{defined:bool},
}