#include <stdio.h>
#include <stdbool.h>

enum color { RED, GREEN = 5, BLUE };

int calls = 0;
bool yes(void) { calls++; return true; }
bool no(void) { calls++; return false; }

int classify(int n) {
    switch (n) {
        case -1: return 100;
        case 0:
        case 1: n += 10; break;
        case 7: { int k = n * 2; n = k; }
        case 8: n++; break;
        default: n = -n;
    }
    return n;
}

int collatz(unsigned n) {
    int steps = 0;
    do {
        n = n % 2 ? 3 * n + 1 : n / 2;
        steps++;
    } while (n != 1);
    return steps;
}

int ack(int m, int n) { return !m ? n + 1 : !n ? ack(m - 1, 1) : ack(m - 1, ack(m, n - 1)); }

int main(void) {
    for (int i = -2; i < 10; i++) printf("%d ", classify(i));
    printf("\n%d %d\n", collatz(27), ack(2, 3));
    int a = no() && yes(), b = yes() || no(), c = !(no() || yes()) || (yes() && yes());
    printf("%d %d %d %d\n", a, b, c, calls);
    int found = -1;
    for (int i = 0;; i++) {
        if (i % 3) continue;
        if (i > 20) break;
        for (int j = 0; j < 100; j++) {
            if (j * j == i) { found = i; break; }
        }
    }
    printf("%d %d %d\n", found, GREEN, BLUE);
    int x = 0;
    while (1) { if (++x == 5) break; if (x == 3) continue; printf("%d,", x); }
    printf("%d\n", (x, x + 1));
    enum color k = BLUE;
    switch (k) { case RED: printf("red\n"); break; case BLUE: printf("blue\n"); }
    int n = 3;
    int r = n > 2 ? n > 5 ? 1 : 2 : 3;
    bool t = 256, z = 0;
    printf("%d %d %d %d\n", r, t, z, t + t);
    if (n = 0) printf("no\n"); else if (n == 0 && !z) printf("yes\n");
    unsigned i = 3;
    while (i-- > 0) printf("%u", i);
    printf("\n");
    return 7;
}
