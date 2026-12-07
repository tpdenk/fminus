use crate::builtin::Builtin;
use crate::error::Error;
use crate::ops;
use crate::value::Value;

pub trait Host: Sized {
    type Lambda: Clone;

    fn call(
        &mut self,
        callee: &Value<Self::Lambda>,
        args: &[Value<Self::Lambda>],
    ) -> Result<Value<Self::Lambda>, Error>;
}

fn exactly<const N: usize, L>(args: &[Value<L>]) -> Result<&[Value<L>; N], Error> {
    args.try_into()
        .map_err(|_| Error::new(format!("expected {} arguments, got {}", N, args.len())))
}

pub fn call_builtin<H: Host>(
    host: &mut H,
    builtin: Builtin,
    args: &[Value<H::Lambda>],
) -> Result<Value<H::Lambda>, Error> {
    match builtin {
        Builtin::Append => exactly(args).and_then(|[list, item]| ops::append(list, item)),
        Builtin::Builtin => exactly(args).and_then(|[value]| ops::require_builtin(value)),
        Builtin::Chars => exactly(args).and_then(|[text]| ops::chars(text)),
        Builtin::Each => {
            let [list, function] = exactly(args)?;
            let Value::List(list) = list else {
                return Err(Error::new("left arg must be list"));
            };
            for element in list.iter() {
                host.call(function, std::slice::from_ref(element))?;
            }
            Ok(Value::Nil)
        }
        Builtin::Echo => Ok(Value::text(ops::echo(args))),
        Builtin::Error => Err(Error::new(ops::echo(args))),
        Builtin::Print => {
            println!("{}", ops::echo(args));
            Ok(Value::Nil)
        }
        Builtin::ReadFile => exactly(args).and_then(|[path]| ops::read_file(path)),
        Builtin::Search => {
            exactly(args).and_then(|[haystack, pattern]| ops::search(haystack, pattern))
        }
        Builtin::Source => Err(Error::dynamic_source()),
        Builtin::Tail => exactly(args).and_then(|[list]| ops::tail(list)),
        Builtin::Add => exactly(args).and_then(|[left, right]| ops::add(left, right)),
        Builtin::Subtract => exactly(args).and_then(|[left, right]| ops::subtract(left, right)),
        Builtin::Multiply => exactly(args).and_then(|[left, right]| ops::multiply(left, right)),
        Builtin::Divide => exactly(args).and_then(|[left, right]| ops::divide(left, right)),
        Builtin::Concat => exactly(args).and_then(|[left, right]| ops::concat(left, right)),
        Builtin::Equals => {
            exactly(args).map(|[left, right]| Value::Boolean(ops::equals(left, right)))
        }
        Builtin::Range => exactly(args).and_then(|[start, end]| ops::range(start, end)),
        Builtin::Less => exactly(args).and_then(|[left, right]| ops::less(left, right)),
        Builtin::Greater => exactly(args).and_then(|[left, right]| ops::greater(left, right)),
    }
}
