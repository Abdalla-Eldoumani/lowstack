fn swap(x: &mut i32, y: &mut i32) { let t = *x; *x = *y; *y = t; }
fn main() { let mut a = 1; swap(&mut a, &mut a); }
