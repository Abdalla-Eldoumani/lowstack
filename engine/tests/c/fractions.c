/* Numbers with a fraction: storing, calculating, converting, passing and printing them. */
#include <float.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

struct item { char name[8]; double price; float weight; int n; };
union bits { float f; unsigned u; double d; unsigned w[2]; };

double g = 2.5, table[3] = {1.0, 2, -3.25};
float gf = 1.1f;
const double RATE = 0.05;

double average(const double *a, int n) {
    double sum = 0;
    for (int i = 0; i < n; i++) sum += a[i];
    return sum / n;
}
float half(float x) { return x / 2; }
double mix(int a, double b, float c, int d, double e) { return a + b * c - d / e; }
/* More than eight numbers with a fraction, so some travel as whole numbers and one on the stack. */
double many(double a, double b, double c, double d, double e, double f, double g, double h, double i, float j,
            int k, int l, int m, int n, int o, double s) {
    return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f + 7 * g + 8 * h + 9 * i + 10 * j + k + l + m + n * 100 +
           o * 1000 + s * 10000;
}
double power(double x, int n) { return n == 0 ? 1 : x * power(x, n - 1); }
void scale(double *a, int n, double by) { while (n-- > 0) *a++ *= by; }
double twice(double (*f)(double), double x) { return f(f(x)); }
double root(double x) { return sqrt(x); }

int main(void) {
    double x = 3.75, y = -0.5, z;
    float f = 0.1f;
    int i = 7, j = 2;
    printf("%f %.2f %e %g %G\n", x, y, x * 1000, x / 3, 1e-7);
    printf("%d %d %u %d\n", (int)x, (int)-2.9, (unsigned)3e9, (char)65.7);
    printf("%f %f %f\n", i / j * 1.0, (double)i / j, i / 2.0);
    z = x + y * 2 - 1;
    x += 1; x -= 0.25; x *= 2; x /= 3; y++; --y;
    printf("%.10f %.10f %.3f\n", x, z, y);
    i += 0.7; i *= 1.5; j = 9.99;
    printf("%d %d\n", i, j);
    printf("%.9f %.17g %.3f\n", f, f + 0.1, f * 3);
    printf("%d %d %d %d %d %d\n", x > y, x < y, x == x, x != x, 0.1 + 0.2 == 0.3, f == 0.1f);
    if (x && !y) puts("a"); else puts("b");
    if (y || 0.0) puts("c");
    while (y < 0) y += 0.25;
    double a[4] = {1.5, 2.5}, *p = a;
    p[2] = 7; *(p + 3) = a[1] * 2; p++;
    printf("%.2f %.2f %d %.3f\n", average(a, 4), *p, (int)(p - a), half(5));
    scale(a, 4, 0.5);
    printf("%.3f %.3f %.3f %.3f\n", a[0], a[1], a[2], a[3]);
    printf("%.3f %.3f\n", mix(1, 2.5, 1.5f, 3, 0.5), twice(root, 81));
    printf("%.3f\n", many(1, 2, 3, 4, 5, 6, 7, 8, 9.5, 10.5f, 1, 2, 3, 4, 5, 0.125));
    struct item it = {"tea", 3.5, 0.25f, 4}, *q = &it, c;
    c = it; c.price *= c.n; q->weight += 1;
    printf("%s %.2f %.2f %.2f %d\n", c.name, c.price, it.price, q->weight, (int)sizeof(struct item));
    printf("%.4f %.4f %.4f %.4f\n", sqrt(2), pow(2, 0.5), fabs(-3.5), floor(-2.5));
    printf("%.4f %.4f %.4f %.4f %.4f\n", ceil(2.1), round(2.5), fmod(7.5, 2), sin(1), atan2(1, 2));
    printf("%.5f %.5f %.5f %.5f\n", exp(1), log(10), log10(1000), sqrtf(3.0f));
    double none = 0;
    printf("%f %f %d %d\n", 1 / none, -1 / none, isnan(none / none) != 0, isinf(1 / none) != 0);
    printf("[%8.2f] [%-8.2f] [%08.2f] [%+.1f] [% .1f] [%.0f] [%#.0f]\n", 3.14159, 3.14159, -3.14159, 2.0, 2.0, 2.5, 3.0);
    printf("%g %g %g %g %g %g\n", 100000.0, 1000000.0, 0.0001, 0.00001, 123456789.0, 0.5);
    printf("%*.*f|%lf %.1lf\n", 9, 3, 2.0 / 3, atof("2.5e3xyz"), strtod(" -1.25", NULL));
    double s, t; float u;
    int n = sscanf("1.5 -2e1 .75", "%lf %lf %f", &s, &t, &u);
    printf("%d %.3f %.3f %.3f\n", n, s, t, u);
    printf("%.3f %.3f %.3f %.1f\n", g, table[2], gf, RATE * 100);
    for (int k = 0; k < 2; k++) { static double st = 0.5; st += g; printf("%.2f\n", st); }
    double m[2][2] = {{1, 2}, {3, 4.5}};
    m[1][0] += m[0][1];
    printf("%.1f %.1f %.3f\n", m[1][0], m[1][1], power(1.5, 3) + power(2, 10));
    char ch = 'a'; double d = ch; unsigned uu = 4000000000u; d += uu;
    printf("%.1f %s %.2f\n", d, 5 > 4.5 ? "yes" : "no", 1 > 2 ? 1 : 2.5);
    for (double k = 0; k < 1; k += 0.25) printf("%.2f ", k);
    int count = 0;
    for (float k = 0; k != 1; k += 0.125f) count++;
    printf("%d %d %g %g\n", count, DBL_DIG, DBL_EPSILON, FLT_MAX);
    double w = (x = 2.5) + (y = 1.5), v = x++ + ++y;
    printf("%.4f %.4f %.1f %.1f %.1f %.1f\n", -x, -(-x), w, v, x, y);
    union bits b; b.f = 1.0f; printf("%x ", b.u); b.d = -2.0; printf("%x %x\n", b.w[0], b.w[1]);
    int whole = (_Bool)0.25 + (_Bool)0.0 + (x > 3 && y);
    return (int)(x * 2) + whole;
}
