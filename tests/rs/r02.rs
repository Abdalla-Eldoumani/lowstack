fn fill() -> usize {
    let mut seen = 0;
    let mut a = [0; 4];
    for i in 0..=4 {
        a[i] = i + 1;
    }
    seen = a[0] + a[1] + a[2] + a[3];
    seen
}
fn main() { let total = fill(); }
