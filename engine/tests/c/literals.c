/* Struct and array literals, and commas, in the middle of expressions that wait for them. */
#include <stdio.h>
typedef enum { A, B } kind;
typedef struct { kind type; double amount; } tx;
typedef struct { int x, y; char name[12]; } point;
typedef struct { int n; tx *h; } acc;
typedef struct { int v[40]; } big;
int f(int x) { return x * 2; }
double g(double x) { return x / 4; }
int sum(const int *p, int n) { int s = 0; while (n--) s += *p++; return s; }
int total(big b) { return sum(b.v, 40); }
point make(int x, int y) { return (point){ x + f(y), y, "made" }; }
void rec(acc *a, kind t, double amount) { a->h[a->n++] = (tx){ .type = t, .amount = amount }; }
int main(void) {
    tx room[4];
    acc a = { 0, room };
    point list[3];
    int n = 0, i = 1, k;
    rec(&a, B, 2.5);
    rec(&a, A, g(3.5) + g(1));
    printf("%d %d %.3f %d %.3f\n", a.n, room[0].type, room[0].amount, room[1].type, room[1].amount);
    list[n++] = (point){ f(3) + f(4), f(f(1)) - f(2), "abc" };
    list[n++] = (point){ .y = f(i) + f(i), .name = "de" };
    list[n] = make(f(1) + f(2), 3 + f(3));
    for (i = 0; i < 3; i++) printf("%d %d %s\n", list[i].x, list[i].y, list[i].name);
    i = 1;
    list[i] = *&(point){ list[0].x + f(1), i + f(i) * f(2), "ghi" };
    printf("%d %d %s\n", list[1].x, list[1].y, list[1].name);
    int arr[4] = { 0 };
    arr[i] = (k = f(1) + f(2), k + f(k));
    arr[f(1)] = f(1) + (k = f(5) + f(6), k * 2) + f(3);
    printf("%d %d %d\n", arr[1], arr[2], k);
    printf("%d\n", 5 + sum((int[]){ f(1) + f(2), f(3), 4 }, 3) * f(2));
    printf("%d\n", 1000 * f(1) + total((big){ { 1, 2, f(3) + f(4) } }) + f(1));
    double d = g(8) + ((k = f(2) + f(3)), g(k) + g(2));
    printf("%.3f\n", d);
    return 0;
}
