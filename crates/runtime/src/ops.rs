use std::fmt::Write;

use im_rc::Vector;

use crate::error::Error;
use crate::text::Text;
use crate::value::Value;

fn numbers<L>(left: &Value<L>, right: &Value<L>) -> Result<(i64, i64), Error> {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => Ok((*left, *right)),
        _ => Err(Error::new("expected numbers")),
    }
}

fn overflow() -> Error {
    Error::new("integer overflow")
}

pub fn add<L>(left: &Value<L>, right: &Value<L>) -> Result<Value<L>, Error> {
    let (left, right) = numbers(left, right)?;
    left.checked_add(right)
        .map(Value::Number)
        .ok_or_else(overflow)
}

pub fn subtract<L>(left: &Value<L>, right: &Value<L>) -> Result<Value<L>, Error> {
    let (left, right) = numbers(left, right)?;
    left.checked_sub(right)
        .map(Value::Number)
        .ok_or_else(overflow)
}

pub fn multiply<L>(left: &Value<L>, right: &Value<L>) -> Result<Value<L>, Error> {
    let (left, right) = numbers(left, right)?;
    left.checked_mul(right)
        .map(Value::Number)
        .ok_or_else(overflow)
}

pub fn divide<L>(left: &Value<L>, right: &Value<L>) -> Result<Value<L>, Error> {
    let (left, right) = numbers(left, right)?;
    if right == 0 {
        return Err(Error::new("division by zero"));
    }
    left.checked_div(right)
        .map(Value::Number)
        .ok_or_else(overflow)
}

pub fn less<L>(left: &Value<L>, right: &Value<L>) -> Result<Value<L>, Error> {
    let (left, right) = numbers(left, right)?;
    Ok(Value::Boolean(left < right))
}

pub fn greater<L>(left: &Value<L>, right: &Value<L>) -> Result<Value<L>, Error> {
    let (left, right) = numbers(left, right)?;
    Ok(Value::Boolean(left > right))
}

pub fn equals<L: Clone>(left: &Value<L>, right: &Value<L>) -> bool {
    left == right
}

pub fn concat<L>(left: &Value<L>, right: &Value<L>) -> Result<Value<L>, Error> {
    let left = left
        .string()
        .ok_or_else(|| Error::new("left arg must be string"))?;
    let right = right
        .string()
        .ok_or_else(|| Error::new("right arg must be string"))?;
    Ok(Value::String(Text::concat(left, right)))
}

pub fn range<L: Clone>(start: &Value<L>, end: &Value<L>) -> Result<Value<L>, Error> {
    let (start, end) = numbers(start, end)?;
    Ok((start..end).map(Value::Number).collect())
}

pub fn index<L: Clone>(list: &Vector<Value<L>>, index: &Value<L>) -> Result<Value<L>, Error> {
    let index = index
        .number()
        .ok_or_else(|| Error::new("index must be a number"))?;
    if index < 0 {
        return Err(Error::new(format!("index must be positive, got {index}")));
    }
    list.get(index as usize).cloned().ok_or_else(|| {
        Error::new(format!(
            "index out of bounds: the len is {} but the index is {}",
            list.len(),
            index
        ))
    })
}

pub fn echo<L: Clone>(values: &[Value<L>]) -> String {
    let mut text = String::new();
    for (position, value) in values.iter().enumerate() {
        if position != 0 {
            text.push(' ');
        }
        write!(text, "{value}").expect("writing to a String cannot fail");
    }
    text
}

pub fn append<L: Clone>(list: &Value<L>, item: &Value<L>) -> Result<Value<L>, Error> {
    let Value::List(list) = list else {
        return Err(Error::new("left arg must be list"));
    };
    let mut items = Vector::clone(list);
    items.push_back(item.clone());
    Ok(Value::from(items))
}

pub fn tail<L: Clone>(list: &Value<L>) -> Result<Value<L>, Error> {
    let Value::List(list) = list else {
        return Err(Error::new("arg must be list"));
    };
    let Some(first) = list.front() else {
        return Err(Error::new("tail of empty list"));
    };
    Ok([first.clone(), Value::from(list.skip(1))]
        .into_iter()
        .collect())
}

pub fn chars<L: Clone>(text: &Value<L>) -> Result<Value<L>, Error> {
    let text = text
        .string()
        .ok_or_else(|| Error::new("arg must be a string"))?;
    Ok(text
        .chars()
        .map(|character| Value::text(character.encode_utf8(&mut [0; 4])))
        .collect())
}

pub fn require_builtin<L>(value: &Value<L>) -> Result<Value<L>, Error> {
    match value {
        Value::Builtin(_) => Ok(Value::Nil),
        _ => Err(Error::new("expected builtin")),
    }
}

pub fn read_file<L>(path: &Value<L>) -> Result<Value<L>, Error> {
    let path = path
        .string()
        .ok_or_else(|| Error::new("arg must be string"))?;
    std::fs::read_to_string(path)
        .map(Value::text)
        .map_err(|cause| Error::unreadable_file(path, &cause))
}

pub fn search<L: Clone>(haystack: &Value<L>, pattern: &Value<L>) -> Result<Value<L>, Error> {
    let haystack = haystack
        .string()
        .ok_or_else(|| Error::new("left arg must be string"))?;
    let pattern = pattern
        .string()
        .ok_or_else(|| Error::new("right arg must be string"))?;
    let regex = regex::Regex::new(pattern)
        .map_err(|cause| Error::new(format!("invalid regex: {cause}")))?;
    Ok(regex
        .captures_iter(haystack)
        .flat_map(|captures| {
            captures
                .iter()
                .skip(1)
                .flatten()
                .map(|group| Value::text(group.as_str()))
                .collect::<Vec<_>>()
        })
        .collect())
}
