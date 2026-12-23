//! Der Aufbau einer `.chip`-Datei nach dem Lesen.

use crate::diag::Span;

#[derive(Clone, Debug, Default)]
pub struct SourceFile {
    pub imports: Vec<Import>,
    pub chips: Vec<Chip>,
    pub tests: Vec<Test>,
}

#[derive(Clone, Debug)]
pub struct Import {
    pub path: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Chip {
    pub name: Ident,
    pub is_main: bool,
    pub params: Vec<Param>,
    pub items: Vec<Item>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: Ident,
    pub default: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct Decl {
    pub name: Ident,
    pub width: Option<Expr>,
    pub init: Option<Expr>,
}

#[derive(Clone, Debug)]
pub enum Item {
    In(Vec<Decl>),
    Out(Vec<Decl>),
    Wire(Vec<Decl>),
    Reg(Vec<Decl>),
    Mem {
        name: Ident,
        depth: Expr,
        width: Expr,
        from: Option<(String, Span)>,
    },
    For {
        var: Ident,
        from: Expr,
        to: Expr,
        body: Vec<Item>,
    },
    If {
        cond: Expr,
        then: Vec<Item>,
        otherwise: Vec<Item>,
    },
    Assign {
        target: Target,
        value: Expr,
    },
    Next {
        target: Target,
        value: Expr,
        when: Option<Expr>,
    },
    /// Ein Gerät ohne Ergebnis, zum Beispiel `Screen(…)`.
    Device(Expr),
}

#[derive(Clone, Debug)]
pub struct Target {
    pub name: Ident,
    pub index: Option<Index>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Index {
    At(Expr),
    Range(Expr, Expr),
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    And,
    Or,
    Xor,
    Add,
    Sub,
    Mul,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Concat,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::And => "&",
            BinOp::Or => "|",
            BinOp::Xor => "^",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Concat => "++",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<Ident>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Arm {
    /// Leer heißt `else`.
    pub patterns: Vec<Expr>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Num { value: u64, width: Option<u32> },
    Text(String),
    Name(String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Choose(Box<Expr>, Box<Expr>, Box<Expr>),
    Match(Box<Expr>, Vec<Arm>),
    Call { name: Ident, params: Vec<Expr>, args: Vec<Arg> },
    Field(Box<Expr>, Ident),
    At(Box<Expr>, Box<Expr>),
    Range(Box<Expr>, Box<Expr>, Box<Expr>),
}

/// Eine Wahrheitstabelle. Bei Chips mit Registern ist jede Zeile ein Takt.
#[derive(Clone, Debug)]
pub struct Test {
    pub chip: Ident,
    pub params: Vec<Expr>,
    pub inputs: Vec<Ident>,
    pub outputs: Vec<Ident>,
    pub rows: Vec<Row>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub inputs: Vec<u64>,
    /// `None` heißt: egal.
    pub outputs: Vec<Option<u64>>,
    pub span: Span,
}
