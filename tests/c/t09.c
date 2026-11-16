int fill(void) {
    int seen = 0;
    int a[4];
    for (int i = 0; i <= 3; i++) {
        a[i] = i + 1;
    }
    seen = a[0] + a[1] + a[2] + a[3];
    return seen;
}
int main(void) { return fill(); }
