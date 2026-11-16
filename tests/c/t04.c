int main(void) {
    int n = 0, i = 0;
    while (1) { i++; if (i == 3) continue; if (i > 6) break; n += i; }
    int m = (n > 10 && i == 7) || n == 0;
    return n * 2 + m + !n + (i != 7);
}
