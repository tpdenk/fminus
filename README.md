# fminus
A small functional language

## Syntax
```
# this is a comment

# this is a variable declaration
x := 1;            # x is an integer type
x := -1;           # x is still an integer type, and `-` is a unary function (more on that below, but basically there are no negative integer literals)
y := 'hello';      # y is a string type
z := [1, '2', -3]; # z is a list type, and lists can contain values of different types (also expressions (`-3` is a function call, remember?))
w := z(2);         # index operations are unary function calls

[1, 2, 3] each print;   # you iterate over lists with `each` - a binary function
each([1, 2, 3], print); # this is equivalent to the above

# this is a function declaration
f := \x -> x + 1;
g := \x, y -> x * y;

# although I would have liked it, `=` and `:=` are not functions (because there would be inconsistencies with precedence or a lot of parentheses)

# these are function calls
f 1;
f x;
f - 1; # this is equivalent to `-(f, 1)`, not `f(-1)` - binary functions take precedence over unary functions
f(-1);
f();

# let `h` be some binary function
1 h -2; # this is equivalent to `h(1, -)`, so you need to parenthesize the unary function
1 h (-2); # this is equivalent to `h(1, -2)` and probably what you want
# it is important to notice that unary function calls such as `-x` are desugared into `0-x` after parsing

# this is another example for function calls
1 g 2;
1 g 2 g 3; # equivalent to `(1 g 2) g 3`
g(1, 2);

# unary functions are right-associative (i.e. `f g x` is equivalent to `f (g x)`),
# while binary functions are left-associative (i.e. `f x g y` is equivalent to `(f x) g y`)
# this is so that `-1` is a unary function and `--1` is not `(--) 1`, but `-(-1)`
# but we will still be able to write `x map f map g fold x` instead of having to parenthesize everything

# this is a simple if-else statement
if (x == 1) (
    print 'x is 1';
) else if (x == 2) (
    print 'x is 2';
) else (
    print 'x is not 1';
)

# if statements are expressions and can return values
x := if (y == 1) (
    1
) else (
    2
);
```
## Running
- `cargo run -- example.fm` compiles the stdlib and the program to native code in memory, then runs it.
- `cargo run -- --interpret example.fm` runs the same program with the tree-walking interpreter.
- Both modes print the same output. A trailing expression prints as `> value`.
- The program writes no compiled file to disk.

Language rules that both modes share:
- `source('file.fm')` includes a file whose path is a string literal, relative to the current directory; any other use of `source` fails at run time.
- A syntax error in an included file stops compiled mode before the program starts, but stops the interpreter only when the call runs.
- The builtins and the top-level names of the stdlib are constants, so an assignment to one of them fails with `cannot assign to constant`.
- A lambda call with fewer arguments than parameters fails with `expected at least N arguments, got M`; extra arguments are ignored.
- Integer overflow fails with `integer overflow` and a zero divisor fails with `division by zero`, in debug and in release builds.
- Every runtime failure stops the program with an `error:` line, the message and a `backtrace:` list of the active calls.

## Tests
- `cargo test --workspace` runs every test once per mode. The test names start with `interpreted::` or `compiled::`.
- `cargo test compiled::` runs one mode.
- `fmlib/behavior.fm` and `fmlib/selftest.fm` are fminus test scripts. A failed `assert_eq` in a script stops the run with an error, and the Rust test fails.
- `tests/differential.rs` runs each program in both modes and compares the results.

## Benchmarks
`cargo bench` runs `benches/parse.rs` and `benches/execute.rs`.

History of the interpreter (15 samples each):

| State | Bench | min | median |
|---|---|---|---|
| Interpreter before the immutable-value refactor | list_rebuild(1000) | 7.28 ms | 7.42 ms |
| Interpreter before the immutable-value refactor | list_rebuild(2000) | 16.87 ms | 17.19 ms |
| Interpreter after the refactor (`im::Vector`) | list_rebuild(1000) | 1.46 ms | 2.25 ms |
| Interpreter after the refactor (`im::Vector`) | list_rebuild(2000) | 2.48 ms | 2.57 ms |
| Parser at the same time | parse 2000 statements | 2.71 ms | 2.74 ms |

The growth factor median(2000)/median(1000) was 2.32x before the refactor and 1.15x after it.

Compiled mode, first measurement (one `cargo bench` run; "total" includes the parse and the stdlib, "compile" and "run" split the compiled total):

| Bench | Phase | min | median |
|---|---|---|---|
| list_rebuild(500) | interpreted total | 1.20 ms | 1.58 ms |
| list_rebuild(500) | compiled total | 15.22 ms | 19.34 ms |
| list_rebuild(500) | compiled compile | 13.65 ms | 13.72 ms |
| list_rebuild(500) | compiled run | 105.9 µs | 107.8 µs |
| list_rebuild(1000) | interpreted total | 1.35 ms | 1.37 ms |
| list_rebuild(1000) | compiled total | 13.98 ms | 14.13 ms |
| list_rebuild(1000) | compiled compile | 13.70 ms | 13.86 ms |
| list_rebuild(1000) | compiled run | 173.2 µs | 178.8 µs |
| fib(22) | interpreted total | 26.12 ms | 26.70 ms |
| fib(22) | compiled total | 13.98 ms | 14.10 ms |
| fib(22) | compiled compile | 13.72 ms | 13.77 ms |
| fib(22) | compiled run | 180.0 µs | 181.7 µs |
| parse 2000 statements | parse | 2.79 ms | 2.86 ms |

The growth factor median(1000)/median(500) of list_rebuild was 0.87x interpreted and 0.73x compiled.
