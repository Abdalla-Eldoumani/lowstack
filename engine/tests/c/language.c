/* The preprocessor, goto, values without a name and other corners of the language. */
#include <stdio.h>
#include <stdlib.h>

#define DEBUG 1
#define LEVEL 3
#ifdef DEBUG
#define LOG(fmt, ...) printf("[log] " fmt "\n", ##__VA_ARGS__)
#else
#define LOG(fmt, ...)
#endif
#if LEVEL > 2 && defined(DEBUG)
int level = 2;
#elif LEVEL == 1
int level = 1;
#else
int level = 0;
#endif
#ifndef NOPE /* a comment */
#  define YES 1
#endif
#if 0
it's not even C here "
#endif
#undef LEVEL
#ifdef LEVEL
#error this part does not count
#endif
#define SHOW(x) printf(#x " = %d\n", x)
#define OUTER(y) SHOW(y)
#define GLUE(a, b) a##b
#define NOW() 42
#define SWAP(x, y) do { int t = x; \
    x = y; \
    y = t; } while (0)

struct p { int x, y; };
int g = 5;
const int N = 4;

int sum(const int *a, int n) { int s = 0; for (int i = 0; i < n; i++) s += a[i]; return s; }
int area(struct p q) { return q.x * q.y; }
struct p make(int x, int y) { return (struct p){x, y}; }
int find(int v) {
    int m[3][3] = {{1, 2, 3}, {4, 5, 6}, {7, 8, 9}}, i, j;
    for (i = 0; i < 3; i++)
        for (j = 0; j < 3; j++)
            if (m[i][j] == v) goto found;
    return -1;
found:
    return i * 10 + j;
}
int again(void) {
    int n = 0;
more:
    n++;
    if (n < 4) goto more;
    return n;
}

int main(void) {
    extern int g;
    const int SIZE = 3;
    int a[SIZE], b[N], c[SIZE * 2];
    for (int i = 0; i < SIZE; i++) a[i] = i;
    printf("%d %d %d %d\n", g, a[2], (int)(sizeof b / sizeof b[0]), (int)(sizeof c / sizeof(int)));
    int one = 1, two = 2, GLUE(fo, o) = 5;
    SWAP(one, two);
    LOG("%d %d", one, two);
    LOG("nothing");
    SHOW(one + two);
    OUTER(foo);
    printf("%d %d %d one \
two\n", level, NOW(), YES);
    struct p q;
    q = (struct p){3, 4};
    struct p *r = &(struct p){.y = 6, .x = 5};
    printf("%d %d %d %d\n", q.x, q.y, r->x, r->y);
    printf("%d %d %d\n", sum((int[]){1, 2, 3}, 3), area((struct p){6, 7}), (struct p){8, 9}.y);
    int *t = (int[]){4, 5, 6};
    t[1] += 10;
    printf("%d %d\n", t[1], make(2, 3).y);
    for (int i = 0; i < 3; i++) { int *z = (int[2]){i}; z[1]++; printf("%d%d ", z[0], z[1]); }
    printf("\n%d %d %d\n", find(6), find(10), again());
    printf("%d\n", 1 + area((struct p){2, 1 + area((struct p){3, 4})}));
    char *s = (char[]){"abc"}; s[0] = 'x'; puts(s);
    int k = 3;
    if (k) out: k--;
    if (k > 0) goto out;
    return k + 7;
}
