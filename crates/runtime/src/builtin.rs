// ABI: the discriminant is the raw payload word of a builtin value.
#[repr(u64)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Builtin {
    Append = 0,
    Builtin = 1,
    Chars = 2,
    Each = 3,
    Echo = 4,
    Error = 5,
    Print = 6,
    ReadFile = 7,
    Search = 8,
    Source = 9,
    Tail = 10,
    Add = 11,
    Subtract = 12,
    Multiply = 13,
    Divide = 14,
    Concat = 15,
    Equals = 16,
    Range = 17,
    Less = 18,
    Greater = 19,
}

impl Builtin {
    pub const ALL: [Builtin; 20] = [
        Builtin::Append,
        Builtin::Builtin,
        Builtin::Chars,
        Builtin::Each,
        Builtin::Echo,
        Builtin::Error,
        Builtin::Print,
        Builtin::ReadFile,
        Builtin::Search,
        Builtin::Source,
        Builtin::Tail,
        Builtin::Add,
        Builtin::Subtract,
        Builtin::Multiply,
        Builtin::Divide,
        Builtin::Concat,
        Builtin::Equals,
        Builtin::Range,
        Builtin::Less,
        Builtin::Greater,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Builtin::Append => "append",
            Builtin::Builtin => "builtin",
            Builtin::Chars => "chars",
            Builtin::Each => "each",
            Builtin::Echo => "echo",
            Builtin::Error => "error",
            Builtin::Print => "print",
            Builtin::ReadFile => "read_file",
            Builtin::Search => "search",
            Builtin::Source => "source",
            Builtin::Tail => "tail",
            Builtin::Add => "+",
            Builtin::Subtract => "-",
            Builtin::Multiply => "*",
            Builtin::Divide => "/",
            Builtin::Concat => "$",
            Builtin::Equals => "==",
            Builtin::Range => "..",
            Builtin::Less => "<",
            Builtin::Greater => ">",
        }
    }

    pub const fn id(self) -> u64 {
        self as u64
    }

    pub const fn from_id(id: u64) -> Option<Builtin> {
        if id < Builtin::ALL.len() as u64 {
            Some(Builtin::ALL[id as usize])
        } else {
            None
        }
    }

    pub fn from_name(name: &str) -> Option<Builtin> {
        Builtin::ALL
            .into_iter()
            .find(|builtin| builtin.name() == name)
    }
}

const _: () = {
    let mut id = 0;
    while id < Builtin::ALL.len() {
        assert!(Builtin::ALL[id] as u64 == id as u64);
        id += 1;
    }
};
