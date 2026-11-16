fn swap(x: &mut i32, y: &mut i32) {
    let t = *x;
    *x = *y;
    *y = t;
}
fn run() -> i32 {
    let mut a = 1;
    let mut b = 2;
    swap(&mut a, &mut b);
    a * 10 + b
}
fn main() { let r = run(); }
