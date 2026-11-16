fn fact(n: i32) -> i32 { if n <= 1 { return 1; } n * fact(n - 1) }
fn pick(a: &i32, b: &i32) -> i32 { let mut m = *a; if *b > m { m = *b; } m }
fn run() -> i32 { let x = 4; let y = fact(x); let t = [3, 9, 2]; let mut k = 0; loop { k += 1; if k >= 3 { break; } } pick(&y, &x) + t[1] + k }
fn main() { let r = run(); }
