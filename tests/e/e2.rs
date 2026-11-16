fn swap(x: &mut i32, y: &mut i32) { let t = *x; *x = *y; *y = t; }
fn main() { let a = 1; let mut b = 2; swap(&mut a, &mut b); }
