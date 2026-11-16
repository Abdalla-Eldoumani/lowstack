int main(void) { int a = 200; int b = a * 3 - 1000; int c = b >> 2; int d = 0; if (b < 0) d = 1; else d = 2; int *p = &d; *p += 40; return c + d + 120; }
