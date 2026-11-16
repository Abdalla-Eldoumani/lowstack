fn fill() -> usize {
    let mut a = [0; 4];
    for i in 0..a.len() {
        a[i] = i + 1;
    }
    let mut s = 0;
    let mut i = 0;
    while i < 4 { s += a[i]; i += 1; }
    if s == 10 && a[3] > 3 { s * 2 } else { 0 }
}
fn main() { let total = fill(); }
