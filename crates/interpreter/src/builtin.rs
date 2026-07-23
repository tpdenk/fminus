use std::fs::read_to_string;
use std::rc::Rc;

use im::Vector;
use parser::Identifier;

use crate::eval::SeparateScope;
use crate::value::{Slot, Value};
use crate::Interpreter;

impl Interpreter {
    pub fn register_builtins(&mut self) {
        self.register_builtin("append", Self::builtin_append);
        self.register_builtin("builtin", Self::builtin_builtin);
        self.register_builtin("chars", Self::builtin_chars);
        self.register_builtin("each", Self::builtin_each);
        self.register_builtin("echo", Self::builtin_echo);
        self.register_builtin("error", Self::builtin_error);
        self.register_builtin("print", Self::builtin_print);
        self.register_builtin("read_file", Self::builtin_read_file);
        self.register_builtin("search", Self::builtin_search);
        self.register_builtin("source", Self::builtin_source);
        self.register_builtin("tail", Self::builtin_tail);
        self.register_builtin("+", create_builtin_binary_arith_op(|a, b| a + b));
        self.register_builtin("-", create_builtin_binary_arith_op(|a, b| a - b));
        self.register_builtin("*", create_builtin_binary_arith_op(|a, b| a * b));
        self.register_builtin("/", create_builtin_binary_arith_op(|a, b| a / b));
        self.register_builtin("$", Self::builtin_concat);
        self.register_builtin("==", Self::builtin_equals);
        self.register_builtin("..", Self::builtin_range);
        self.register_builtin("<", create_builtin_binary_cmp_op(|a, b| a < b));
        self.register_builtin(">", create_builtin_binary_cmp_op(|a, b| a > b));
    }

    pub fn register_builtin(
        &mut self,
        name: impl Into<String>,
        func: impl Fn(&mut Interpreter, Vec<Value>) -> Option<Value> + 'static,
    ) {
        self.declare(
            Identifier(name.into()),
            Value::Builtin(Rc::new(func)),
        );
    }

    pub fn builtin_append(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 2, &args);
        let mut args = args.into_iter();
        let list = args.next().unwrap();
        let item = args.next().unwrap();
        let Value::List(mut list) = list else {
            self.error("left arg must be list");
        };
        list.push_back(item);
        Some(Value::List(list))
    }

    pub fn builtin_builtin(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 1, &args);
        if args[0].builtin_fn().is_none() {
            self.error("expected builtin");
        }
        None
    }

    pub fn builtin_chars(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 1, &args);
        let string = args[0].string().expect("arg must be a string");
        let res: Vector<Value> = string.chars().map(|c| Value::text(c.to_string())).collect();
        Some(Value::List(res))
    }

    pub fn builtin_each(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 2, &args);
        let mut args = args.into_iter();
        let list = args.next().unwrap();
        let function = args.next().unwrap();
        let Value::List(list) = list else {
            self.error("left arg must be list");
        };
        for element in list {
            self.call_value("<each>", &function, vec![Slot::new(element)]);
        }
        None
    }

    pub fn builtin_echo(&mut self, args: Vec<Value>) -> Option<Value> {
        let res = args
            .iter()
            .map(|arg| format!("{}", arg))
            .collect::<Vec<_>>()
            .join(" ");
        Some(Value::text(res))
    }

    pub fn builtin_concat(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 2, &args);
        let left = args[0].string().expect("left arg must be string");
        let right = args[1].string().expect("right arg must be string");
        Some(Value::text(format!("{}{}", left, right)))
    }

    pub fn builtin_equals(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 2, &args);
        Some(Value::Boolean(args[0] == args[1]))
    }

    pub fn builtin_error(&mut self, args: Vec<Value>) -> Option<Value> {
        let message = self.builtin_echo(args).unwrap();
        let message = message.string().unwrap();
        self.error(message)
    }

    pub fn builtin_print(&mut self, args: Vec<Value>) -> Option<Value> {
        let message = self.builtin_echo(args).unwrap();
        println!("{}", message.string().unwrap());
        None
    }

    pub fn builtin_read_file(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 1, &args);
        let path = args[0].string().expect("arg must be string");
        let content = read_to_string(path).unwrap();
        Some(Value::text(content))
    }

    pub fn builtin_range(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 2, &args);
        match (args[0].number(), args[1].number()) {
            (Some(left), Some(right)) => Some(Value::List((left..right).map(Value::Number).collect())),
            _ => self.error("expected numbers"),
        }
    }

    fn builtin_search(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 2, &args);
        let haystack = args[0].string().expect("left arg must be string");
        let needle = args[1].string().expect("right arg must be string");
        let list: Vector<Value> = regex::Regex::new(needle)
            .unwrap()
            .captures_iter(haystack)
            .flat_map(|captures| {
                captures
                    .iter()
                    .skip(1)
                    .filter_map(|capture| capture.map(|c| c.as_str().to_owned()))
                    .collect::<Vec<_>>()
            })
            .map(Value::text)
            .collect();
        Some(Value::List(list))
    }

    fn builtin_source(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 1, &args);
        let path = args[0].string().expect("arg must be string");
        let content = read_to_string(path).unwrap();
        let block = parser::parse(&content).block;

        // Source files declare into the global table, so hide the caller's
        // lexical frames while evaluating the top-level block.
        let saved = std::mem::take(&mut self.frames);
        let res = self.eval_block(&block, SeparateScope::No);
        self.frames = saved;
        res
    }

    pub fn builtin_tail(&mut self, args: Vec<Value>) -> Option<Value> {
        must_n_args(self, 1, &args);
        let Value::List(list) = &args[0] else {
            self.error("arg must be list");
        };
        if list.is_empty() {
            self.error("tail of empty list");
        }
        let first = list.get(0).cloned().unwrap();
        let rest = list.skip(1);
        let res: Vector<Value> = [first, Value::List(rest)].into_iter().collect();
        Some(Value::List(res))
    }
}

fn must_n_args(interpreter: &mut Interpreter, n: usize, args: &[Value]) {
    if args.len() != n {
        interpreter.error(format!("expected {} arguments, got {}", n, args.len()).as_str());
    }
}

fn create_builtin_binary_arith_op(
    op: impl Fn(i64, i64) -> i64 + 'static,
) -> impl Fn(&mut Interpreter, Vec<Value>) -> Option<Value> + 'static {
    move |interpreter: &mut Interpreter, args: Vec<Value>| -> Option<Value> {
        must_n_args(interpreter, 2, &args);
        match (args[0].number(), args[1].number()) {
            (Some(left), Some(right)) => Some(Value::Number(op(left, right))),
            _ => interpreter.error("expected numbers"),
        }
    }
}

fn create_builtin_binary_cmp_op(
    op: impl Fn(i64, i64) -> bool + 'static,
) -> impl Fn(&mut Interpreter, Vec<Value>) -> Option<Value> + 'static {
    move |interpreter: &mut Interpreter, args: Vec<Value>| -> Option<Value> {
        must_n_args(interpreter, 2, &args);
        match (args[0].number(), args[1].number()) {
            (Some(left), Some(right)) => Some(Value::Boolean(op(left, right))),
            _ => interpreter.error("expected numbers"),
        }
    }
}
