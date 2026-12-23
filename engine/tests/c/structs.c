#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct node {
    int value;
    struct node *next;
} Node;

struct mixed { char a; int b; char c; short d; };
struct inner { short lo, hi; };
struct outer { char tag; struct inner in[2]; int tail; };
struct big { int v[30]; };
union word { int i; unsigned char b[4]; };
typedef struct { int x, y; } Vec;

Node *push(Node *head, int v) {
    Node *n = malloc(sizeof(Node));
    n->value = v;
    n->next = head;
    return n;
}

Vec add(Vec a, Vec b) {
    a.x += b.x;
    a.y += b.y;
    return a;
}

Vec scale(Vec v, int k) { return (Vec *)0 == 0 ? add(v, (k > 1 ? scale(v, k - 1) : (add(v, v)))) : v; }

struct big make(int seed) {
    struct big b;
    for (int i = 0; i < 30; i++) b.v[i] = seed + i;
    return b;
}

int total(struct big b) {
    int t = 0;
    for (int i = 0; i < 30; i++) t += b.v[i];
    b.v[0] = 999;
    return t;
}

int main(void) {
    Node *list = NULL;
    for (int i = 1; i <= 4; i++) list = push(list, i * i);
    for (Node *n = list; n; n = n->next) printf("%d ", n->value);
    printf("\n");
    while (list) {
        Node *dead = list;
        list = list->next;
        free(dead);
    }
    struct mixed m = {'x', 7, 'y', -3};
    struct mixed copy = m;
    copy.b++;
    printf("%d %d %c %c %d %d\n", (int)sizeof m, m.b, copy.a, copy.c, copy.d, copy.b);
    struct outer o = {.tag = 't', .tail = 9, .in = {{1, 2}, {3}}};
    o.in[1].hi = o.in[0].lo + o.in[0].hi;
    printf("%d %d %d %d %d\n", (int)sizeof o, o.in[1].lo, o.in[1].hi, o.tail, (int)((char *)&o.tail - (char *)&o));
    union word w;
    w.i = 0x01020304;
    printf("%d %d\n", w.b[0], w.b[3]);
    Vec a = {1, 2}, b = {10, 20};
    Vec c = add(add(a, b), a);
    printf("%d %d %d\n", c.x, c.y, add(a, c).y);
    c = scale(a, 3);
    printf("%d %d\n", c.x, c.y);
    struct big k = make(5);
    printf("%d %d\n", total(k), k.v[0]);
    k = make(1);
    struct big *kp = &k;
    struct big other = *kp;
    printf("%d %d\n", total(other), kp->v[29]);
    Vec table[3] = {{1, 1}, {2, 4}, {3, 9}};
    table[0] = table[2];
    Vec *t = table;
    printf("%d %d %d\n", t->y, (t + 1)->y, t[2].x);
    return 0;
}
