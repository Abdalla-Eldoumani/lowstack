int f(int a, int b, int c, int d) { return a - b + c * d; }
int main(void) { int x = 9; return f(x, f(1, 2, 3, 4), x - 3, 2) + (x < 3) + (x >= 9) * 4 + (-x < 0); }
