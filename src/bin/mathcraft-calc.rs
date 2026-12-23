//! `mathcraft-calc` — a Maple-style command-line calculator built on the
//! `mathcraft` symbolic engine.
//!
//! The crate itself is a library (`rlib` / `cdylib` / `staticlib`), which is why
//! `cargo build` never produced an `.exe`. This binary target wraps the library
//! into a standalone calculator:
//!
//! ```text
//! C:\> mathcraft-calc
//! mathcraft-calc 0.1.5 - mathcraft calculator
//! Type an expression and press Enter. Type :help for help, :quit to exit.
//!
//! >>> 2+3*4
//! 14
//! >>> 1/3
//! 1/3
//! >>> a+2a
//! 3*a
//! ```
//!
//! This file is only the shell: argument handling, the REPL, the `:commands`
//! and the session state ([`Env`]). Everything else lives in `src/symbolic/`,
//! one module per layer, mounted below with `#[path]` because a binary target
//! only sees modules next to its own source:
//!
//! | Module | Layer |
//! |--------|-------|
//! | [`source`] | Unicode folding, implicit multiplication, factorial, radicals |
//! | [`pipeline`] | text -> DAG -> [`Term`], and the numeric [`collapse`] |
//! | [`value`] | exact rational arithmetic with a float fallback |
//! | [`builtins`] | the built-in function library |
//! | [`simplify`] | like terms, common factors, powers |
//! | [`render`] | Maple-style formatting and precedence printing |
//!
//! ```text
//! >>> 2+3*4                14        arithmetic
//! >>> 1/3                  1/3       exact rational
//! >>> 1./3                 0.3333333333   a decimal point makes it inexact
//! >>> sqrt(4)              2         exact root
//! >>> a/b                  a/b       free symbols need no definition
//! >>> a+2a                 3*a       like terms collected
//! >>> (a+b)+2*(a+b)        3*(a+b)   common factor extracted
//! ```
//!
//! [`source`]: mod.source.html
//! [`pipeline`]: mod.pipeline.html
//! [`value`]: mod.value.html
//! [`builtins`]: mod.builtins.html
//! [`simplify`]: mod.simplify.html
//! [`render`]: mod.render.html
//! [`Term`]: pipeline.Term.html
//! [`Env`]: struct.Env.html

use std::collections::HashMap;
use std::io::{self, BufRead, Write};

use mathcraft::symbolic::bigfloat;
use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::calculus;
use mathcraft::symbolic::evalhf;
use mathcraft::symbolic::pipeline::collapse;
use mathcraft::symbolic::random;
use mathcraft::symbolic::render::{format_value, render};
use mathcraft::symbolic::value::Value;
use mathcraft::symbolic::{EvalError, Term, evaluate, userproc};

/// Number of significant digits printed for non-integral results (Maple's
/// default is 10 as well).
const DEFAULT_DIGITS: usize = bigfloat::DEFAULT_DIGITS;

// ===========================================================================
// Entry point
// ===========================================================================

fn main() {
    // Collapsing and rendering walk the term tree recursively, and a long
    // expression such as `1+1+1+...` nests one level per term. The Windows main
    // thread only gets 1 MiB of stack, so run the REPL on a roomy worker.
    match std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(run)
    {
        Ok(worker) => {
            let _ = worker.join();
        }
        Err(_) => run(),
    }
}

fn run() {
    let cli: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    // `mathcraft-calc "2+3*4"` — batch mode, print the result and exit.
    if !cli.is_empty() {
        let line = cli.join(" ");
        let mut env = Env::new();
        match line.strip_prefix(':') {
            Some(cmd) => {
                command(cmd.trim(), &mut env);
            }
            None => env.run(&line),
        }
        return;
    }

    interactive();
}

// ===========================================================================
// REPL
// ===========================================================================

fn interactive() {
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut env = Env::new();
    let mut pending = String::new();

    println!(
        "mathcraft-calc {} - mathcraft calculator",
        env!("CARGO_PKG_VERSION")
    );
    println!("Type an expression and press Enter. Type :help for help, :quit to exit.\n");

    loop {
        let prompt = if pending.is_empty() { ">>> " } else { "... " };
        print!("{prompt}");
        let _ = io::stdout().flush();

        let mut raw = Vec::new();
        match reader.read_until(b'\n', &mut raw) {
            Ok(0) => {
                println!();
                break;
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("input error: {e}");
                break;
            }
        }

        // `from_utf8_lossy` keeps the REPL alive when piped data is not UTF-8.
        let line = String::from_utf8_lossy(&raw)
            .trim_matches(|c: char| c == '\r' || c == '\n')
            .trim()
            .to_owned();

        if pending.is_empty() {
            if line.is_empty() {
                continue;
            }
            if let Some(cmd) = line.strip_prefix(':') {
                match command(cmd.trim(), &mut env) {
                    Flow::Continue => {}
                    Flow::Quit => break,
                }
                continue;
            }
            match line.to_ascii_lowercase().as_str() {
                "quit" | "exit" | "bye" => break,
                "help" | "?" => {
                    print_help();
                    continue;
                }
                _ => {}
            }
        }

        let combined = if pending.is_empty() {
            line
        } else {
            format!("{pending}\n{line}")
        };

        // Keep reading while the expression is still syntactically incomplete
        // (unbalanced parentheses, unterminated argument list, ...).
        match env.prepare(&combined) {
            Prepared::Incomplete => pending = combined,
            Prepared::Done(Ok(text)) => {
                pending.clear();
                println!("{text}");
            }
            Prepared::Done(Err(msg)) => {
                pending.clear();
                println!("error: {msg}   [in `{combined}`]");
            }
        }
    }
}

enum Flow {
    Continue,
    Quit,
}

fn command(cmd: &str, env: &mut Env) -> Flow {
    let mut parts = cmd.split_whitespace();
    let Some(name) = parts.next() else {
        return Flow::Continue;
    };
    match name.to_ascii_lowercase().as_str() {
        "q" | "quit" | "exit" => Flow::Quit,
        "help" | "h" | "?" => {
            print_help();
            Flow::Continue
        }
        "version" => {
            println!("mathcraft-calc {}", env!("CARGO_PKG_VERSION"));
            Flow::Continue
        }
        "digits" => {
            match parts.next().and_then(|a| a.parse::<usize>().ok()) {
                Some(d) if (1..=bigfloat::MAX_DIGITS).contains(&d) => {
                    env.digits = d;
                    bigfloat::set_default_digits(d);
                    println!("digits = {d}");
                }
                _ => println!(
                    "usage: :digits <1..{}>   (currently {})",
                    bigfloat::MAX_DIGITS, env.digits
                ),
            }
            Flow::Continue
        }
        "vars" => {
            if env.vars.is_empty() {
                println!("(no variables assigned)");
            } else {
                let mut names: Vec<&String> = env.vars.keys().collect();
                names.sort();
                for name in names {
                    let term = env.vars[name].clone();
                    let shown = env.display(&term).unwrap_or_else(|_| "<error>".to_owned());
                    println!("{name} = {shown}");
                }
            }
            Flow::Continue
        }
        _ => {
            println!("unknown command `:{}` — try :help", name);
            Flow::Continue
        }
    }
}

fn print_help() {
    println!(
        "\
Commands
  :help                 this help
  :digits <1..100000>   significant digits shown in the result (same as Digits)
  :vars                 list assigned variables
  :quit / :q            exit

Operators (highest precedence first)
  ^ **                  power (right associative)
  * / %                 multiply, divide, floored remainder
  + -                   add, subtract
  -x                    negation
  x mod y               word operator (same as mod(x, y))
  f(x, ...)             function call
  n!                    factorial (postfix); n!! is a repeated factorial

Implicit multiplication is supported: 2pi, 3(4+5), (1+2)(3+4), 2sin(pi/4).

Numbers
  Arithmetic is exact wherever the answer is rational, Maple-style:
    1/3            -> 1/3            (never 0.3333333333)
    1/3+1/6        -> 1/2
    2/4            -> 1/2            (reduced)
    3^40           -> 12157665459056928801
    20!            -> 2432902008176640000
    sqrt(4)        -> 2               sqrt(9/16) -> 3/4
    (1/8)^(1/3)    -> 1/2
  A literal with a decimal point is inexact, and a result that has one is a
  float, printed with :digits significant digits (default 10):
    1./3           -> 0.3333333333
    1/3.           -> 0.3333333333
    1/3+0.5        -> 0.8333333333
    0.1+0.2        -> 0.3
    sqrt(2)        -> sqrt(2)          (an irrational answer stays exact)
    (-8)^(1/2)     -> 2*I*sqrt(2)
    sqrt(-4)       -> 2*I              (I is the imaginary unit)
    0^-1           -> division by zero

Symbols
  Symbols are never required; an expression that still contains one is
  simplified and printed back in infix form:
    a/b            -> a/b
    2a             -> 2*a
    a^2+b^2        -> a^2+b^2
    a^(-b)         -> a^(-b)
    a-(b-c)        -> a-b+c
    a mod b        -> a mod b
    sin(a)         -> sin(a)
  Like terms are collected, common factors pulled out and repeated factors
  turned into powers, the way Maple does it:
    a+2a           -> 3*a            2a+3a+4a -> 9*a
    a/2+1/3        -> 5/6            sqrt(a)+1+2 -> sqrt(a)+3
    (a+b)+2*(a+b)  -> 3*(a+b)        a*b+a*c    -> a*(b+c)
    a^2+a^2        -> 2*a^2          a*a*a      -> a^3
    a*1/3          -> a/3            a-a        -> 0
    1+2*a+3        -> 2*a+4
  pi and the other constants behave like numbers once no symbol is left
  (pi/3 -> 1.047197551) and stay symbolic while one is (a*pi -> a*pi).
    a := 5 ; a/b   -> 5/b            (`:=` binds a symbol to a value)
  expand() distributes products over sums and keeps the result expanded:
    expand((x+1)^2)   -> x^2+2*x+1       expand(a*(b+c)) -> a*b+a*c
    expand((a+b)^2)   -> a^2+2*a*b+b^2   expand(x*y+x)   -> x*y+x
    expand((x+1)*(x-1)) -> x^2-1         a+expand(x*y+x) -> x*y+a+x
    expand(a^(b+c))   -> a^b*a^c         expand(a^(b-c)) -> a^b*a^(-c)
  eval(f, x=v) substitutes into f and evaluates what became constant:
    eval(x^2+1, x=3)    -> 10            eval(a*x+b, x=3) -> 3*a+b
    eval(x+y, x=2, y=3) -> 5
  limit(f, x=a) is the limit at a: a continuous point is answered by
  substitution, a 0/0 form or a pole by approaching it from both sides:
    limit(sin(x)/x, x=0) -> 1            limit(1/x, x=0)    -> undefined
    limit(x^2, x=infinity) -> infinity   limit(1/x^2, x=0)  -> infinity
  diff(f, x) is the derivative of f with respect to x, once per variable
  listed, so diff(f, x, x) is the second derivative:
    diff(x^2, x) -> 2*x                 diff(2^x, x) -> 2^x*ln(2)
    diff(x*sin(x), x) -> sin(x)+x*cos(x)
    diff(x^x, x) -> x^x*(ln(x)+1)
    diff(sin(x)/x, x) -> (x*cos(x)-sin(x))/x^2
    diff(x^2, x, x) -> 2                diff(a/x^2, x) -> (-2*a)/x^3
  solve(f, x) is the value of x where f is zero, for f up to degree two:
    solve(2*x-10=0, x)   -> 5            solve(x^2=1, x)    -> {{1, -1}}
    solve(x^2-4*x+4, x)  -> 2
  simplify(f) folds constants and applies the standard identities:
    simplify(sin(x)^2+cos(x)^2) -> 1     simplify(2*sin(x)*cos(x)) -> sin(2*x)
    simplify(exp(ln(x))) -> x            simplify(sin(x)/cos(x))   -> tan(x)
    simplify(1-sin(x)^2) -> cos(x)^2     simplify(abs(x)^2)        -> x^2
    simplify(1+tan(x)^2) -> sec(x)^2     simplify(cosh(x)^2-sinh(x)^2) -> 1
    simplify(ln(x)+ln(y)) -> ln(x*y)
  simplify(f, trig) keeps a common angle and never introduces a double angle:
    simplify(cos(2*x)+sin(x)^2, trig) -> cos(x)^2
    simplify(sin(x)*cos(x)^2-cos(x)^3+cos(x), trig)
                                      -> cos(x)*sin(x)*(cos(x)+sin(x))
    simplify(sin(x)^3, trig) -> sin(x)^3
  numer(f) and denom(f) split a rational expression into its parts:
    numer((x+1)/(x-1)) -> x+1           denom((x+1)/(x-1)) -> x-1
    numer(x) -> x                        denom(x) -> 1
  coeff(p, x, n), coeff(p, x^n), and coeff(p, x) take a polynomial coefficient:
    coeff(a*x^2+b*x+c, x, 2) -> a       coeff(a*x^2+b*x+c, x) -> b
    coeff(3*a*(x+1)^2-y^2*x, x) -> -y^2+6*a
  coeffs(p[, x[, 't']]) returns every coefficient, and binds t to the terms:
    coeffs(3*v^2*y^2+2*v*y^3) -> 3, 2
    coeffs(3*v^2*y^2+2*v*y^3, v, 't') -> 3*y^2, 2*y^3
    (t is then v^2, v)
  maxnorm(p) is the infinity norm of the coefficients of p:
    maxnorm(x-3*y) -> 3           maxnorm((3-4*I)*x - 3*I*y) -> 4
  lcoeff(p[, x[, 't']]) and tcoeff(p[, x[, 't']]) take the leading or trailing
  coefficient; x may be one name or a list/set (lexicographic order):
    lcoeff(3*v^2*w^3*x^4+1) -> 3     tcoeff(3*v^2*w^3*x^4+1) -> 1
    lcoeff(3*v^2*w^3*x^4+1, [v, w], 't') -> 3*x^4   (t is then v^2*w^3)
    lcoeff(-7*x^2+4*x*y+x+5*y, y) -> 4*x+5
  order=plex(...), grlex(...), or tdeg(...) chooses the monomial order:
    lcoeff(5*x^2*z^2+2*x*y^2*z+4*x^3+1, order=tdeg(x,y,z)) -> 2
  degree(p[, x]) and ldegree(p[, x]) take the highest or lowest degree; x may
  be one name, a set (total degree), or a list (lexicographic order):
    degree(x*y^3+x^2) -> 4              degree(x*y^3+x^2, x) -> 2
    degree(x*y^3+x^2, [x, y]) -> 2      degree(x*y^3+x^2, [y, x]) -> 4
    ldegree(1/x+x, x) -> -1             degree(0, x) -> -infinity
    ldegree(0, x) -> infinity           degree(x*y, []) -> 0
  subs(x=v, f) substitutes v for x in f (same as eval but with one binding):
    subs(x=2, x^2+1) -> 5               subs(x=2, a*x)     -> 2*a
  collect(p, x) gathers p by powers of x, adding each power's coefficients:
    collect(x^2+a*x+x, x) -> x^2+(a+1)*x
    collect(x*y+x*z+a*y+a*z, x) -> (y+z)*x+a*y+a*z
  collect(p, x, f) also applies f (normal, simplify, factor or expand) to each
  coefficient: collect(x^2/(x+1)+x/(x+1), x, normal) -> x
  combine(f) folds sums of logs, products of exps, and sin/cos products back:
    combine(ln(x)+ln(y)) -> ln(x*y)        combine(exp(a)*exp(b)) -> exp(a+b)
    combine(2*ln(x)) -> ln(x^2)             combine(sin(x)*cos(y)) ->
      sin(x+y)/2+sin(x-y)/2
    combine(sqrt(x)*sqrt(y)) -> sqrt(x*y)   combine(ln(exp(x))) -> x
    combine(exp(x)^2) -> exp(2*x)           combine(2*sin(x)*cos(y)) ->
      sin(x+y)+sin(x-y)
  factor(p) splits a polynomial into products, over the rationals:
    factor(2*x^2+4*x) -> 2*x*(x+2)        factor(x^2-y^2) -> (x+y)*(x-y)
    factor(x^3-1) -> (x^2+x+1)*(x-1)      factor(x^2+1)   -> x^2+1
  AFactor(p) is inert; evala forces an absolute factorization over the complex
  numbers, with algebraic roots printed as RootOf(_Z^2-d):
    evala(AFactor(x^2-2*y^2)) -> (x-RootOf(_Z^2-2)*y)*(x+RootOf(_Z^2-2)*y)
    evala(AFactor(x^2+1)) -> (x-RootOf(_Z^2+1))*(x+RootOf(_Z^2+1))
    unsupported shapes keep evala(AFactor(...)) unevaluated
  Berlekamp(a, x) is inert; mod p (p prime) factors the monic square-free
  univariate polynomial a into irreducibles over the field GF(p):
    mod(Berlekamp(x^6+x^5+x^4+x^3+2*x^2+2*x+1, x), 2)
      -> {{x^2+x+1, x^4+x+1}}
  Berlekamp(a, x, K) uses the extension K=RootOf(f, t), with f irreducible
  mod p, as the coefficient field GF(p^d):
    mod(Berlekamp(x^6+x^5+x^4+x^3+2*x^2+2*x+1, x, RootOf(t^2+t+1, t)), 2)
      -> {{x+RootOf(t^2+t+1, t), x+RootOf(t^2+t+1, t)+1,
          x^2+x+RootOf(t^2+t+1, t), x^2+x+RootOf(t^2+t+1, t)+1}}
  Non-monic or repeated input and composite moduli stay unevaluated
  Factors(a[, K]) is inert; mod p factors over GF(p), or over the extension
  K=RootOf(f, t), and answers [unit, [[factor, exponent], ...]]:
    mod(Factors(2*x^2+6*x+6), 7) -> [2, [[x+4, 1], [x+6, 1]]]
    mod(Factors(x^5+1, RootOf(x^2+x+1)), 2)
      -> [1, [[x+1, 1], [x^2+RootOf(_Z^2+_Z+1)*x+1, 1],
              [x^2+(RootOf(_Z^2+_Z+1)+1)*x+1, 1]]]
    mod(Factors(x*y^7+x^4*y^2+3*y^5+3*x^3+2*x*y^2+6), 7)
      -> [1, [[x*y^2+3, 1], [y^5+x^3+2, 1]]]
  evala(Factors(a, K)) factors quadratics over algebraic/function fields:
    evala(Factors(2*x^2-1, RootOf(x^2-2)))
      -> [2, [[x-RootOf(x^2-2)/2, 1], [x+(RootOf(x^2-2))/2, 1]]]
  modp1(Factors(a), p) keeps its flat unit/factor/exponent sequence
  Divide(a, b, 'q') is inert on its own; mod p, modp1 and evala perform the
  exact division, answer true/false and bind q to the quotient only on success:
    mod(Divide(x^3+x^2+2*x+3, x+2, 'q'), 5) -> true   (then q -> x^2+4*x+4)
    evala(Divide(x^2+x-2-RootOf(_Z^2-2), x-RootOf(_Z^2-2), 'q'))
      -> true   (then q -> RootOf(_Z^2-2)+x+1)
    evala(Divide(x^2-z, x-sqrt(z), 'q2'))
      -> true   (then q2 -> sqrt(z)+x)
  Gcd(a, b[, 's', 't']) is inert on its own; mod p, modp1 and evala compute
  the GCD and bind the cofactors s = a/g and t = b/g only when it succeeds:
    mod(Gcd(x+2, x+3), 7) -> 1
    mod(Gcd(x^2+3*x+2, x^2+4*x+3, 's', 't'), 11) -> x+1
      (then s -> x+2, t -> x+3)
    evala(Gcd(x^2-x-2^(1/2)*x+2^(1/2), x^2-2, 's1', 't1')) -> x-sqrt(2)
      (then s1 -> x-1, t1 -> x+sqrt(2))
    evala(Gcd((x^2-z)^2, (x-RootOf(_Z^2-z))^3)) -> (x-RootOf(_Z^2-z))^2
  normal(f) puts a rational expression over one denominator, cancels the
  factors both sides share and expands them:
    normal(1/(x+1)+1/(x+2)) -> (2*x+3)/(x^2+3*x+2)
    normal((x^2-1)/(x-1)) -> x+1          normal(1/x+1/x) -> 2/x
  sum(f, k=m..n) computes a closed-form formula for the sum; Product is inert:
    sum(k, k=1..n) -> n*(n+1)/2           sum(k^2, k=1..n) -> n*(n+1)*(2*n+1)/6
  product(f, k=m..n) computes a closed-form formula for the product:
    product(k, k=1..n) -> factorial(n)    product(k^2, k=1..4) -> 576
    product(k, k=m..n) -> GAMMA(n+1)/GAMMA(m)
    product(2*k+1, k=1..4) -> 945
  mul(f, k=m..n) multiplies a finite sequence explicitly:
    mul(x+k, k=0..2) -> x*(x+1)*(x+2)     mul(k^2, k=1..4) -> 576
  Product(f, k=m..n) is inert and stays unevaluated
  Eval(a, x=n[, ...]) is inert; value(Eval(a, x=n)) substitutes the point and
  evaluates. mod(Eval(a, x=n), p) evaluates the polynomial over GF(p):
    value(Eval(x^7+x+1, x=1)) -> 3
    mod(Eval(x^2+y, [x=3, y=2]), 5) -> 1
  convert(f, form[, x]) rewrites f into another form, as Maple does:
    convert(sin(x), exp) -> (exp(I*x)-exp(-(I*x)))/(2*I)
    convert(exp(I*x), trig) -> cos(x)+I*sin(x)
    convert(sin(x), tan) -> cos(x)*tan(x)
    convert(x^3/(x^2-1), parfrac, x) -> x+1/(2*(x-1))+1/(2*(x+1))
    convert(x^3-3*x^2+7*x+9, horner, x) -> 9+(7+(-3+x)*x)*x
    convert(x*y+x+3, horner, x) -> 3+(1+y)*x
    convert(1.25, rational) -> 5/4
    convert(17, base, 3) -> [2, 2, 1]      (least significant digit first)
    convert([2,2,1], base, 3, 10) -> [7, 1]
    convert(123, binary) -> 1111011
    convert(12.34, binary) -> 1100.010101   (optional third arg: digit count)
    convert(101, decimal, binary) -> 5
    convert(\"1A.C\", decimal, hex) -> 26.75000000
    convert(1/2, float) -> 0.5000000000
    convert(Pi, float, 3) -> 3.14
    convert(123456, hex) -> 1E240
    convert(12345, octal) -> 30071
    convert(100.0, 'units', 'ft', 'm') -> 30.48000000
  `x=2` on its own is an equation (`5=2` stays `5=2`), while a lone name
  on the left assigns, just like `:=`.

Constants
  pi, e, tau, phi, catalan, gamma (Euler's constant; euler is also accepted), inf, nan, I
  (also Pi, PI, E, Tau, Phi, Infinity)

Functions
  sqrt cbrt abs sign signum floor ceil round trunc frac doublefactorial
  sin cos tan sec csc cot sinh cosh tanh coth sech csch
  arcsin arccos arctan arccot arcsec arccsc asin acos atan
  arcsinh arccosh arctanh arccoth arcsech arccsch asinh acosh atanh
  exp ln log log2 log10 ilog2 ilog10 expm1
  atan2 arctan2 min max mod rand randomize rem quo divide pow nroot surd hypot gcd lcm iperfpow iratrecon psqrt proot realroot roots
  binomial euler bernoulli fibonacci numbpart mipolys isqrfree issqr isqrt iroot irem iquo evalf expand eval Eval value limit diff fdiff solve isolve simplify
  numer denom coeff coeffs lcoeff tcoeff degree ldegree maxnorm subs collect combine factor AFactor Factors evala Berlekamp Divide Gcd normal convert
  sum product mul Product GAMMA fact factorial doublefactorial erf erfc Beta radians degrees
  re Re im Im arg argument conjugate csgn (complex parts)
  BesselJ BesselY BesselI BesselK (real order, arbitrary precision)
      also spelled J Y I K; a bare I is still the imaginary unit
  LegendreP(a, b, x) for x > 1 and non-integer a, b (arbitrary precision)
  (sin/asin/... also accept the long names sinh->asinh etc.)
  log[b](x) is the logarithm base b: log[10](100) -> 2
  ilog[b](x) is the integer logarithm: ilog[3](10) -> 2

Notes
  max/min keep the winning expression exact and follow Maple's undefined and
    infinity rules: max(3/2, 1.49, undefined, 2.5) -> undefined,
    max[defined](3/2, 1.49, undefined, 2.5) -> 2.5, max() -> -infinity,
    min() -> infinity. convert(max(a, b), piecewise) and
    convert(min(a, b), piecewise) handle two univariate polynomials.
  sign is Maple's polynomial leading-coefficient sign (sign(0) -> 1);
     sign(expr,y,x,'a') also assigns the leading term to a. signum and sgn
     keep the numeric signum convention (signum(0) -> 0).
   mod is floored (the result carries the divisor's sign): -10 mod 3 -> 2.
    Its left precedence is lower than +/- so `a+b mod m` reduces the whole
    sum, while the right operand still binds tighter than +/-:
      2 + 10 mod 3 * 4 -> 6
    Integer and polynomial coefficients reduce over Z_m; inert Factor, Normal,
    Expand, Power, Factors, Divide and Gcd compute under mod:
      Factor(x^3+2) mod 5 -> (x-2)*(x^2+2*x-1)
      5 &^ 1000 mod 100 -> 25
    alias(alpha=RootOf(y^2+2*y-1,y)) keeps alpha short in finite-field
      answers: Normal(1/alpha) mod 5 -> alpha+2
    modp uses the positive range, mods the symmetric range, and assigning
    `mod` := mods switches ordinary mod to the symmetric range too.
   chrem(u, m) combines integer, polynomial or list residues modulo pairwise
     coprime integers: chrem([1,2],[5,7]) -> 16,
     chrem([3*x+1,x+2*y+2],[5,7]) -> 8*x+16+30*y.
   rand() draws from 0..10^12-1; rand(a..b) returns a generator procedure:
     roll := rand(1..6); roll() yields an integer in 1..6.
     randomize(n) reseeds the shared stream and returns n, so a later
     randomize(n) reproduces the same draws.
   abs(n, x), trunc(n, x), round(n, x), frac(n, x), floor(n, x) and ceil(n, x)
     are Maple's nth-derivative forms; away from discontinuities the derivative
     is 0 (frac(1, x) is 1 and abs(1, x) is signum(x)).
   The rounding functions also keep exact fractions (frac(8/3) -> 2/3),
   print frac(pi) as pi-3, and round complex numbers component-wise:
     ceil(3.5+4.2*I) -> 4+4*I.
  psqrt(p) and proot(p, n) return an exact polynomial root, or _NOSQRT /
    _NOROOT when p is not that power
  rem/quo/divide are polynomial division; rem(a, b, x, 'q') and
    quo(a, b, x, 'r') assign the other half of the division, and divide
    assigns its quotient only when the division is exact
  coefficients may still contain other variables, e.g.
    rem(a*x^2+b*x+c, x-1, x) -> a+b+c
  realroot(p[, w]) returns sorted isolating intervals for the real roots of a
    univariate polynomial; endpoints are binary rationals
  roots(p[, x][, K]) returns [[root, multiplicity], ...]; K is a square root,
    I, a quadratic RootOf, or a list/set of those, e.g.
    roots(x^4-4, {{I, sqrt(2)}}) -> [[-sqrt(2), 1], [-I*sqrt(2), 1],
    [I*sqrt(2), 1], [sqrt(2), 1]]
  euler(n) is the nth Euler number and euler(n, x) the nth Euler polynomial:
    euler(6) -> -61                    euler(4, x) -> x^4-2*x^3+x
  fibonacci(n) is the nth Fibonacci number and fibonacci(n, x) the nth
  Fibonacci polynomial; negative indices use F(-n) = (-1)^(n+1) F(n):
    fibonacci(10) -> 55   fibonacci(-10) -> -55
    fibonacci(4,x) -> x^3+2*x    fibonacci(-4,x) -> -x^3-2*x
  gcd/lcm work on polynomials and exact rational constants, e.g.
    gcd(x^2-y^2, x^3-y^3) -> x-y      lcm(x^2-y^2, x^3-y^3) -> (x+y)*(x^3-y^3)
    gcd(1/2, 1/3) -> 1/6             lcm(-2*x, 3*x) -> 6*x
  gcd(a, b, 's', 't') also assigns s = a/g and t = b/g
  irem/iquo are truncated: -7 = iquo(-7,2)*2 + irem(-7,2) -> -3 and -1
    irem(m,n,'q') also assigns the quotient and iquo(m,n,'r') the remainder
  isqrt(n) rounds sqrt(n) to the nearest integer: isqrt(8) -> 3
  issqr(n) returns true when n is a perfect square integer
  iroot(n,k,'exact') assigns true when the kth root is exact
  isqrfree(n) gives [u, [[f1,e1],...]] with equal exponents grouped:
    isqrfree(180) -> [1, [[5, 1], [6, 2]]]
  iratrecon(u,m) reconstructs rational images modulo m, also for polynomials,
    lists, vectors and matrices; iratrecon(u,m,N,D) bounds numerator and
    denominator, iratrecon(u,m,maxquo,Q) uses Monagan's largest quotient,
    and iratrecon(u,m,N,D,num,den) assigns a common-denominator numerator
  evalf(x) forces a float; evalf[n](x) and evalf(x, n) ask for n digits
  user extension hooks: `evalf/constant/K` evaluates a new constant K, and
    `evalf/f` is reached by evalf('f'(x)) or a direct `evalf/f`(x) call; simple
    proc(x) ... end proc bodies with if/return are supported
  Digits := n changes the default precision used by evalf (kernelopts(maxdigits)
    reports the largest accepted value, 100000)
  evalf(Int(f, x=a..b)) and evalf(Sum(f, x=a..b)) evaluate numerically
  fdiff(f(x), x=a) differentiates numerically; repeated variables, lists and
    argument positions work: fdiff(BesselJ, [1], [a,b]) is D[1](BesselJ)(a,b)
    workprec = n raises the working precision by the rounded n-1 share of
    Digits (n > 1); Maple proc bodies are not parsed
  evalhf/fcnlist lists the functions handled directly by hardware-float evalhf
  logarithms follow Maple's branch onto the complex plane: ln(-1) -> I*pi,
    ln(3+4*I) -> 1.609437912+0.927295218*I, log10(-1) -> 1.364376354*I
  so do exp and the direct transcendentals: exp(I*pi) -> -1, sin(I) -> I*sinh(1)

Examples
  2+3*4                -> 14
  2^10                 -> 1024
  1/3                  -> 1/3
  sqrt(2)              -> 1.414213562
  sin(pi/6)^2+cos(pi/6)^2 -> 1
  3!                   -> 6
  a := 5 ; a^2         -> 25      (optional: `:=` stores a value)
"
    );
}

/// Recognises Maple help-topic queries whose name contains a slash. The
/// expression parser would otherwise read `evalhf/fcnlist` as a division.
fn help_topic(src: &str) -> Option<&'static str> {
    let topic = src.trim().trim_end_matches(';').trim();
    match topic {
        "evalhf/fcnlist" | "evalhf[fcnlist]" | "`evalhf/fcnlist`" => Some("evalhf/fcnlist"),
        _ => None,
    }
}

// ===========================================================================
// Environment + driver
// ===========================================================================

/// Registers an inline procedure used as `fsolve`'s first argument and rewrites
/// the call to mention it by name. The expression parser has no statement
/// grammar, so `fsolve(proc(t) ... end proc, complex)` must be lifted before
/// parsing in the same way a named `p := proc(t) ...` assignment is.
fn lift_fsolve_procedure(src: &str) -> Option<String> {
    let trimmed = src.trim();
    let rest = trimmed.strip_prefix("fsolve(")?;
    if !rest.trim_start().starts_with("proc") {
        return None;
    }
    let start = rest.find("proc")?;
    let end = rest.find("end proc")? + "end proc".len();
    if end < start {
        return None;
    }
    let source = &rest[start..end];
    let tail = rest[end..].trim_start();
    if !tail.starts_with(',') {
        return None;
    }
    let procedure = userproc::Procedure::parse(source)?;
    userproc::define("__fsolve_inline_proc", procedure);
    // `tail` already contains the call's closing parenthesis.
    Some(format!("fsolve(__fsolve_inline_proc{tail}"))
}

/// Session state: assigned variables and display precision.
struct Env {
    vars: HashMap<String, Term>,
    digits: usize,
}

impl Env {
    fn new() -> Self {
        bigfloat::set_default_digits(DEFAULT_DIGITS);
        Self {
            vars: HashMap::new(),
            digits: DEFAULT_DIGITS,
        }
    }

    /// Resolves a bare symbol: an assigned value, a built-in constant, or a
    /// free symbol that is printed back symbolically (`a/b` stays `a/b`).
    fn resolve(&self, name: &str) -> Term {
        if name == "Digits" {
            return Term::Num(Value::from_int(i128::try_from(self.digits).unwrap_or(i128::MAX)));
        }
        if let Some(term) = self.vars.get(name) {
            return term.clone();
        }
        if let Some(canonical) = constant_name(name) {
            return Term::Const(canonical);
        }
        Term::Var(name.to_owned())
    }

    /// `Digits := n` sets the session precision, Maple-style. The value is a
    /// positive integer no larger than `kernelopts(maxdigits)`.
    fn set_digits(&mut self, rhs: &str) -> Result<String, EvalError> {
        let term = evaluate(rhs, |name| self.resolve(name))?;
        let value = collapse(&term)
            .map_err(EvalError::Fatal)?
            .ok_or_else(|| EvalError::Fatal("Digits expects a positive integer".to_owned()))?;
        let Value::Exact(rational) = value else {
            return Err(EvalError::Fatal(
                "Digits expects a positive integer".to_owned(),
            ));
        };
        let digits = usize::try_from(rational.num).ok().filter(|_| rational.den == 1);
        let Some(digits) = digits.filter(|d| (1..=bigfloat::MAX_DIGITS).contains(d)) else {
            return Err(EvalError::Fatal(format!(
                "Digits expects an integer in 1..{}",
                bigfloat::MAX_DIGITS
            )));
        };
        self.digits = digits;
        bigfloat::set_default_digits(digits);
        Ok(format!("Digits := {digits}"))
    }

    /// Runs one complete input line and prints the outcome (batch mode).
    fn run(&mut self, src: &str) {
        match self.prepare(src) {
            Prepared::Incomplete => println!("error: incomplete expression"),
            Prepared::Done(Ok(text)) => println!("{text}"),
            Prepared::Done(Err(msg)) => println!("error: {msg}"),
        }
    }

    /// Handles one input line: either a `name := value` assignment or a plain
    /// expression. `Incomplete` means the REPL should keep collecting lines.
    fn prepare(&mut self, src: &str) -> Prepared {
        if help_topic(src).is_some() {
            return Prepared::Done(Ok(render(&evalhf::fcnlist(), self.digits)));
        }
        let rewritten = lift_fsolve_procedure(src);
        let src = rewritten.as_deref().unwrap_or(src);
        if let Some(pairs) = split_multi_assignment(src) {
            let mut text = Vec::new();
            for (name, rhs) in &pairs {
                let clean = rhs.trim().trim_end_matches([';', ':']).trim();
                if let Some((params, body)) = arrow_procedure(clean) {
                    userproc::define(name, userproc::Procedure::new(params, body.to_owned()));
                } else {
                    match evaluate(clean, |name| self.resolve(name)) {
                        Ok(term) => {
                            self.vars.insert((*name).to_owned(), term);
                        }
                        Err(error) => {
                            let message = match error {
                                EvalError::Fatal(message) => message,
                                EvalError::Incomplete => "incomplete expression".to_owned(),
                            };
                            return Prepared::Done(Err(message));
                        }
                    }
                }
                text.push(format!("{name} := {clean}"));
            }
            return Prepared::Done(Ok(text.join(", ")));
        }
        let assignment = split_assignment(src);
        // `evalf/...` hooks and `proc` bodies are not ordinary expressions:
        // keep the definition in the procedure registry before the expression
        // parser ever sees statements such as `if ... then ... end if`.
        if let Some((name, rhs)) = assignment
            && (name.starts_with("evalf/") || rhs.trim_start().starts_with("proc"))
            && let Some(procedure) = userproc::Procedure::parse(rhs)
        {
            userproc::define(name, procedure);
            return Prepared::Done(Ok(format!("{name} := {}", rhs.trim())));
        }
        if let Some((name, rhs)) = assignment {
            let clean = rhs.trim().trim_end_matches([';', ':']).trim();
            if let Some((params, body)) = arrow_procedure(clean) {
                userproc::define(name, userproc::Procedure::new(params, body.to_owned()));
                return Prepared::Done(Ok(format!("{name} := {clean}")));
            }
        }
        let outcome = match assignment {
            Some(("Digits", rhs)) => self.set_digits(rhs),
            Some((name, _)) if calculus::is_protected(&name) => Err(EvalError::Fatal(format!(
                "Error, attempting to assign to protected name `{name}`"
            ))),
            Some((name, rhs)) => match evaluate(rhs, |name| self.resolve(name)) {
                Ok(term) => {
                    let text = self.display(&term);
                    if name == "mod" {
                        let function = match &term {
                            Term::Var(function) => Some(function.as_str()),
                            _ => None,
                        };
                        calculus::set_mod_function(function);
                    }
                    random::bind_assignment(name, &term);
                    self.vars.insert(name.to_owned(), term);
                    text
                }
                Err(e) => Err(e),
            },
            None => evaluate(src, |name| self.resolve(name)).and_then(|term| self.display(&term)),
        };
        // A command such as `coeffs(p, x, 't')` binds a name while it runs;
        // record those bindings before the next line is read.
        for (name, term) in calculus::take_pending_assignments() {
            self.vars.insert(name, term);
        }
        match outcome {
            Ok(text) => Prepared::Done(Ok(text)),
            Err(EvalError::Fatal(msg)) => Prepared::Done(Err(msg)),
            Err(EvalError::Incomplete) => Prepared::Incomplete,
        }
    }

    /// Collapses what it can, and falls back to infix output when free symbols
    /// are left (`a/b`, `sqrt(a)+1`).
    fn display(&self, term: &Term) -> Result<String, EvalError> {
        if let Some(text) = bigfloat::render(term, self.digits) {
            return Ok(text);
        }
        match collapse(term) {
            Ok(Some(value)) => Ok(format_value(
                &value,
                bigfloat::digits_for(term, self.digits),
            )),
            Ok(None) => Ok(render(term, self.digits)),
            Err(msg) => Err(EvalError::Fatal(msg)),
        }
    }
}

/// Result of [`Env::prepare`].
enum Prepared {
    /// The REPL must read another line before this input can be evaluated.
    Incomplete,
    /// Terminal outcome of the line.
    Done(Result<String, String>),
}

/// Detects assignment: Maple's `name := value` and the plainer `name = value`.
///
/// Only a lone identifier on the left assigns; anything else (an operator, a
/// call, parentheses) leaves `=` for the parser, which reads it as Maple's
/// equation operator.
fn split_assignment(src: &str) -> Option<(&str, &str)> {
    let mut index = 0;
    while let Some(offset) = src[index..].find(['=', ':']) {
        let pos = index + offset;
        // `::` is a type assertion, never an assignment.
        if src[pos..].starts_with("::") {
            index = pos + 2;
            if index >= src.len() {
                break;
            }
            continue;
        }
        // `:=`, `=` … but never part of `<=`, `>=` or `!=`.
        let operator_len = if src[pos..].starts_with(":=") { 2 } else { 1 };
        let before = src[..pos].chars().next_back();
        if !matches!(before, None | Some('<' | '>' | '!')) {
            let (name, rest) = src.split_at(pos);
            let name = name.trim();
            // Maple escapes names that collide with keywords, or that contain
            // punctuation, with backticks: `` `mod` := mods `` binds the global
            // `mod`, while `` `evalf/constant/K` := ... `` defines a hook whose
            // name could not be written as a bare identifier.
            let (name, valid) = if let Some(quoted) = name
                .strip_prefix('`')
                .and_then(|quoted| quoted.strip_suffix('`'))
            {
                let quoted = quoted.trim();
                (
                    quoted,
                    !quoted.is_empty() && !quoted.contains('`') && !quoted.contains('\''),
                )
            } else {
                let mut chars = name.chars();
                (
                    name,
                    chars
                        .next()
                        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_'),
                )
            };
            if valid && rest.len() > operator_len {
                return Some((name, rest.get(operator_len..)?.trim()));
            }
        }
        index = pos + operator_len;
        if index >= src.len() {
            break;
        }
    }
    None
}

/// Splits a list at commas that are not nested inside brackets or quotes.
fn split_top_level(src: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut quote = None;
    for (index, ch) in src.char_indices() {
        if let Some(mark) = quote {
            if ch == mark {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '`' | '"' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ if ch == separator && depth == 0 => {
                parts.push(src[start..index].trim());
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(src[start..].trim());
    parts
}

/// Recognises `f, g := expr1, expr2` assignments used by equation collections.
fn split_multi_assignment(src: &str) -> Option<Vec<(&str, &str)>> {
    let pos = src.find(":=")?;
    let names = split_top_level(&src[..pos], ',');
    if names.len() < 2 || !names.iter().all(|name| valid_name(name)) {
        return None;
    }
    let values = split_top_level(&src[pos + 2..], ',');
    (values.len() == names.len()).then(|| {
        names
            .into_iter()
            .zip(values)
            .map(|(name, value)| (name, value.trim()))
            .collect()
    })
}

fn valid_name(name: &str) -> bool {
    let name = name.trim();
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Recognises Maple's arrow-defined procedures such as `x -> x-cos(x)`.
fn arrow_procedure(src: &str) -> Option<(Vec<String>, &str)> {
    let mut depth = 0usize;
    let mut arrow = None;
    let bytes = src.as_bytes();
    let mut index = 0;
    while index + 1 < bytes.len() {
        match bytes[index] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b'-' if depth == 0 && bytes[index + 1] == b'>' => {
                arrow = Some(index);
                break;
            }
            _ => {}
        }
        index += 1;
    }
    let pos = arrow?;
    let params = split_top_level(&src[..pos], ',');
    if params.is_empty() || !params.iter().all(|name| valid_name(name)) {
        return None;
    }
    let body = src[pos + 2..].trim();
    (!body.is_empty()).then(|| {
        (
            params
                .into_iter()
                .map(|name| name.trim().to_owned())
                .collect(),
            body,
        )
    })
}
