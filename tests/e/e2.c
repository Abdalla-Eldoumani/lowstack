void swap(int *x, int *y) { int t = *x; *x = *y; *y = t; }
int main(void) { int a = 1, b = 2; swap(a, b); return a; }
