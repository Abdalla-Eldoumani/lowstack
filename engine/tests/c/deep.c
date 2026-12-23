#include <stdio.h>

int id(int x) { return x; }
int six(int a, int b, int c, int d, int e, int f) { return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f; }
int eight(int a, char b, short c, unsigned d, int e, int f, int g, int *h) { return a - b + c - (int)d + e - f + g - *h; }

int ten(int a, int b, int c, int d, int e, int f, int g, int h, char i, int j) { h = 5; j += i; return a + b * c - d + e * f - g + h * i - j; }

int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
int is_odd(int n);
int is_even(int n) { return n == 0 ? 1 : is_odd(n - 1); }
int is_odd(int n) { return n == 0 ? 0 : is_even(n - 1); }

int counter(void) {
    static int n = 10;
    return ++n;
}

int big_frame(int n) {
    int a[700];
    for (int i = 0; i < 700; i++) a[i] = i ^ n;
    int s = 0;
    for (int i = 0; i < 700; i += 7) s += a[i];
    return s + n;
}

int main(void) {
    int a = 1, b = 2, c = 3, d = 4;
    printf("%d\n", ((a + b) * (c - d)) - (((a ^ b) + (c & d)) * ((d | a) - (b << c))));
    printf("%d\n", a + (b + (c + (d + (a + (b + (c + d)))))));
    printf("%d\n", six(id(a), id(b) + id(c), six(a, b, c, d, a, b), d, fib(5), id(id(id(7)))));
    int h = 11;
    printf("%d\n", eight(1, 'a', -300, 70u, id(5), 6, id(7) * id(2), &h));
    printf("%d %d %d %d %d %d %d %d %d\n", ten(1, 2, 3, 4, 5, 6, 7, 8, 'a', id(10)), ten(id(1), id(2), 3, 4, 5, 6, id(7), id(8), id(9), 10), a, b, c, d, id(5), 6, id(7));
    printf("%d %d %d\n", fib(15), is_even(10), is_odd(7));
    counter();
    counter();
    printf("%d\n", counter());
    printf("%d\n", big_frame(3) + big_frame(id(9)));
    int m[2][3][2] = {{{1, 2}, {3, 4}, {5, 6}}, {{7, 8}, {9, 10}, {11, 12}}};
    int t = 0;
    for (int i = 0; i < 2; i++)
        for (int j = 0; j < 3; j++)
            for (int k = 0; k < 2; k++) t = t * 3 + m[i][j][k];
    printf("%d %d\n", t, m[id(1)][id(2)][id(0)]);
    int arr[4] = {0, 1, 2, 3};
    int i = 1;
    arr[i] = arr[i + 1] + arr[arr[3] - 1] * (i ? arr[id(3)] : 0);
    arr[id(2)] += arr[id(1)] - id(i);
    arr[0] -= arr[2]--;
    printf("%d %d %d %d\n", arr[0], arr[1], arr[2], arr[3]);
    {
        int a = 100;
        { int a = 200; b += a; }
        b += a;
    }
    printf("%d %d\n", a, b);
    return fib(12) & 255;
}
