int g = 7;
int tbl[4] = {1, 2, 3, 4};
int sum(int *p, int n) { int s = 0; for (int i = 0; i < n; i++) s += p[i]; return s; }
int main(void) { int a[3] = {10, 20, 30}; g = g + 1; tbl[2] = 9; return sum(a, 3) + sum(tbl, 4) + g; }
