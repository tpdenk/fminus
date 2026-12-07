use runtime::*;

type Handle = Shared<u32>;
type V = Value<Handle>;

#[derive(Default)]
struct Recorder {
    seen: Vec<String>,
    fail_on: Option<String>,
}

impl Host for Recorder {
    type Lambda = Handle;

    fn call(&mut self, _callee: &V, args: &[V]) -> Result<V, Error> {
        let text = args[0].to_string();
        if self.fail_on.as_deref() == Some(text.as_str()) {
            return Err(Error::new("stop"));
        }
        self.seen.push(text);
        Ok(args[0].clone())
    }
}

fn n(value: i64) -> V {
    V::Number(value)
}

fn call(builtin: Builtin, args: &[V]) -> Result<V, Error> {
    call_builtin(&mut Recorder::default(), builtin, args)
}

fn message(builtin: Builtin, args: &[V]) -> String {
    call(builtin, args).unwrap_err().message
}

fn list(items: &[i64]) -> V {
    items.iter().copied().map(V::Number).collect()
}

#[test]
fn arithmetic() {
    assert_eq!(call(Builtin::Add, &[n(1), n(2)]).unwrap(), n(3));
    assert_eq!(call(Builtin::Subtract, &[n(1), n(2)]).unwrap(), n(-1));
    assert_eq!(call(Builtin::Multiply, &[n(3), n(2)]).unwrap(), n(6));
    assert_eq!(call(Builtin::Divide, &[n(7), n(3)]).unwrap(), n(2));
    assert_eq!(call(Builtin::Divide, &[n(-7), n(3)]).unwrap(), n(-2));
    assert_eq!(
        message(Builtin::Add, &[n(i64::MAX), n(1)]),
        "integer overflow"
    );
    assert_eq!(
        message(Builtin::Subtract, &[n(i64::MIN), n(1)]),
        "integer overflow"
    );
    assert_eq!(
        message(Builtin::Multiply, &[n(i64::MAX), n(2)]),
        "integer overflow"
    );
    assert_eq!(
        message(Builtin::Divide, &[n(i64::MIN), n(-1)]),
        "integer overflow"
    );
    assert_eq!(message(Builtin::Divide, &[n(1), n(0)]), "division by zero");
    assert_eq!(
        message(Builtin::Add, &[n(1), V::text("a")]),
        "expected numbers"
    );
    assert_eq!(
        call(Builtin::Less, &[n(1), n(2)]).unwrap(),
        V::Boolean(true)
    );
    assert_eq!(
        call(Builtin::Greater, &[n(1), n(2)]).unwrap(),
        V::Boolean(false)
    );
    assert_eq!(message(Builtin::Less, &[V::Nil, n(2)]), "expected numbers");
    assert_eq!(
        call(Builtin::Equals, &[list(&[1, 2]), list(&[1, 2])]).unwrap(),
        V::Boolean(true)
    );
    assert_eq!(
        call(Builtin::Equals, &[n(1), V::text("1")]).unwrap(),
        V::Boolean(false)
    );
}

#[test]
fn argument_counts() {
    let fixed = [
        (Builtin::Append, 2),
        (Builtin::Builtin, 1),
        (Builtin::Chars, 1),
        (Builtin::Each, 2),
        (Builtin::ReadFile, 1),
        (Builtin::Search, 2),
        (Builtin::Tail, 1),
        (Builtin::Add, 2),
        (Builtin::Subtract, 2),
        (Builtin::Multiply, 2),
        (Builtin::Divide, 2),
        (Builtin::Concat, 2),
        (Builtin::Equals, 2),
        (Builtin::Range, 2),
        (Builtin::Less, 2),
        (Builtin::Greater, 2),
    ];
    for (builtin, arity) in fixed {
        for count in [arity - 1, arity + 1] {
            let args = vec![V::Nil; count];
            assert_eq!(
                message(builtin, &args),
                format!("expected {arity} arguments, got {count}"),
                "{}",
                builtin.name()
            );
        }
    }
}

#[test]
fn list_builtins() {
    assert_eq!(
        call(Builtin::Append, &[list(&[1]), V::text("x")])
            .unwrap()
            .to_string(),
        "[1, x]"
    );
    assert_eq!(
        message(Builtin::Append, &[n(1), n(1)]),
        "left arg must be list"
    );
    assert_eq!(
        call(Builtin::Tail, &[list(&[1, 2, 3])])
            .unwrap()
            .to_string(),
        "[1, [2, 3]]"
    );
    assert_eq!(message(Builtin::Tail, &[list(&[])]), "tail of empty list");
    assert_eq!(message(Builtin::Tail, &[n(1)]), "arg must be list");
    assert_eq!(
        call(Builtin::Range, &[n(1), n(4)]).unwrap().to_string(),
        "[1, 2, 3]"
    );
    assert_eq!(
        call(Builtin::Range, &[n(4), n(1)]).unwrap().to_string(),
        "[]"
    );
    assert_eq!(message(Builtin::Range, &[n(4), V::Nil]), "expected numbers");

    let items = list(&[10, 20]);
    let items = items.list().unwrap();
    assert_eq!(ops::index(items, &n(1)).unwrap(), n(20));
    assert_eq!(
        ops::index(items, &V::text("a")).unwrap_err().message,
        "index must be a number"
    );
    assert_eq!(
        ops::index(items, &n(-1)).unwrap_err().message,
        "index must be positive, got -1"
    );
    assert_eq!(
        ops::index(items, &n(2)).unwrap_err().message,
        "index out of bounds: the len is 2 but the index is 2"
    );

    let mut host = Recorder::default();
    assert_eq!(
        call_builtin(&mut host, Builtin::Each, &[list(&[1, 2, 3]), V::Nil]).unwrap(),
        V::Nil
    );
    assert_eq!(host.seen, ["1", "2", "3"]);
    let mut host = Recorder {
        fail_on: Some("2".to_owned()),
        ..Recorder::default()
    };
    let error = call_builtin(&mut host, Builtin::Each, &[list(&[1, 2, 3]), V::Nil]).unwrap_err();
    assert_eq!((error.message.as_str(), error.trace.len()), ("stop", 0));
    assert_eq!(host.seen, ["1"]);
    assert_eq!(
        message(Builtin::Each, &[n(1), V::Nil]),
        "left arg must be list"
    );
    assert_eq!(call(Builtin::Each, &[list(&[]), n(1)]).unwrap(), V::Nil);
}

#[test]
fn string_builtins() {
    assert_eq!(
        call(Builtin::Chars, &[V::text("aé")]).unwrap().to_string(),
        "[a, é]"
    );
    assert_eq!(message(Builtin::Chars, &[n(1)]), "arg must be a string");
    assert_eq!(
        call(Builtin::Echo, &[V::text("a"), n(1), V::Nil])
            .unwrap()
            .string(),
        Some("a 1 nil")
    );
    assert_eq!(call(Builtin::Echo, &[]).unwrap().string(), Some(""));
    assert_eq!(
        message(Builtin::Error, &[V::text("failed:"), n(1)]),
        "failed: 1"
    );
    assert_eq!(
        call(Builtin::Print, &[V::text("printed by the runtime test")]).unwrap(),
        V::Nil
    );
    assert_eq!(
        call(Builtin::Concat, &[V::text("a"), V::text("b")])
            .unwrap()
            .string(),
        Some("ab")
    );
    assert_eq!(
        message(Builtin::Concat, &[n(1), V::text("b")]),
        "left arg must be string"
    );
    assert_eq!(
        message(Builtin::Concat, &[V::text("a"), n(1)]),
        "right arg must be string"
    );
    assert_eq!(
        call(
            Builtin::Search,
            &[V::text("a1b22"), V::text("([a-z])(\\d+)")]
        )
        .unwrap()
        .to_string(),
        "[a, 1, b, 22]"
    );
    assert_eq!(
        call(Builtin::Search, &[V::text("a1"), V::text("\\d")])
            .unwrap()
            .to_string(),
        "[]"
    );
    assert!(message(Builtin::Search, &[V::text("a"), V::text("(")]).starts_with("invalid regex: "));
    assert!(message(Builtin::ReadFile, &[V::text("/nonexistent/x")])
        .starts_with("cannot read file '/nonexistent/x': "));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/greeting.txt");
    assert_eq!(
        call(Builtin::ReadFile, &[V::text(path)]).unwrap().string(),
        Some("hello\n")
    );
    let dynamic = "source needs a string literal path at the call site";
    assert_eq!(message(Builtin::Source, &[V::text("p.fm")]), dynamic);
    assert_eq!(message(Builtin::Source, &[n(1)]), dynamic);
    assert_eq!(message(Builtin::Source, &[]), dynamic);
    assert_eq!(
        call(Builtin::Builtin, &[V::Builtin(Builtin::Add)]).unwrap(),
        V::Nil
    );
    assert_eq!(message(Builtin::Builtin, &[n(1)]), "expected builtin");
}

#[test]
fn builtin_table() {
    assert_eq!(Builtin::ALL.len(), 20);
    for builtin in Builtin::ALL {
        assert_eq!(Builtin::from_id(builtin.id()), Some(builtin));
        assert_eq!(Builtin::from_name(builtin.name()), Some(builtin));
    }
    assert_eq!(Builtin::from_id(20), None);
    assert_eq!(Builtin::from_name("len"), None);
    let names: Vec<&str> = Builtin::ALL.iter().map(|builtin| builtin.name()).collect();
    assert_eq!(
        names.join(" "),
        "append builtin chars each echo error print read_file search source tail + - * / $ == .. < >"
    );
}
