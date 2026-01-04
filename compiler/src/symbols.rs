use crate::assembly::AssemblyType;
use crate::types::Type;
use crate::ast;


#[derive(Debug)]
pub struct SymbolEntry {
    pub symbol_type: Type,
    pub attr: SymbolAttr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolAttr {
    Fn{defined:bool, global:bool},
    VarStatic{initial_value: InitialValue, global:bool},
    VarLocal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialValue {
    Tentative,
    Init(StaticInit),
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StaticInit {
    Int(i32),
    Long(i64),
}

pub fn const_to_static_init(ty: Type, value: &ast::Const) -> StaticInit {
    let value = match value {
        ast::Const::Int(v) => *v as i64,
        ast::Const::Long(v) => *v
    };
    match ty {
        Type::Int => StaticInit::Int(value as i32), // May be wrong!
        Type::Long => StaticInit::Long(value),
        Type::Fn(_) => unreachable!()
    }
}

pub fn const_to_other_const(ty: &Type, value: &ast::Const) -> ast::Const {
    let value = match value {
        ast::Const::Int(v) => *v as i64,
        ast::Const::Long(v) => *v
    };
    match ty {
        Type::Int => ast::Const::Int(value as i32), // May be wrong!
        Type::Long => ast::Const::Long(value),
        Type::Fn(_) => unreachable!()
    }
}

#[derive(Debug)]
pub enum AssemblySymbolEntry {
    Obj{ty:AssemblyType, is_static:bool},
    Fn{defined:bool},
}