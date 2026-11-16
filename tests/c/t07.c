int fib(int n) { if (n < 2) { return n; } else { return fib(n - 1) + fib(n - 2); } }
int main(void) { int s = 0; for (int i = 0; i < 10; i = i + 1) { if (i - 5 >= 0 && i != 7) s += fib(i); } return s; }
