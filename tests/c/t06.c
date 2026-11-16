void bump(int *p) { *p = *p + 1; (*p)++; }
int main(void) { int a[4]; int *q = a; int i; for (i = 0; i < 4; i++) { a[i] = i * i; } bump(&a[2]); q = q + 1; q++; int v = *q; int k = 5; int j = k++ + ++k; return v * 10 + j + a[3]; }
