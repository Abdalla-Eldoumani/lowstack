/* One vector for every type: void pointers, function pointers, qsort and bsearch. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct vector { void *data; size_t elem, len, cap; } vector;
void vec_init(vector *v, size_t elem) { v->data = NULL; v->elem = elem; v->len = v->cap = 0; }
void vec_push(vector *v, const void *x) {
    if (v->len == v->cap) { v->cap = v->cap ? v->cap * 2 : 2; v->data = realloc(v->data, v->cap * v->elem); if (!v->data) { perror("realloc"); exit(1); } }
    memcpy((char *)v->data + v->len++ * v->elem, x, v->elem);
}
void *vec_at(const vector *v, size_t i) { return i < v->len ? (char *)v->data + i * v->elem : NULL; }
void vec_each(vector *v, void (*fn)(void *, void *), void *ctx) { for (size_t i = 0; i < v->len; i++) fn(vec_at(v, i), ctx); }
static void add(void *x, void *ctx) { *(int *)ctx += *(int *)x; }
typedef struct { char name[8]; int age; } person;
static int by_age(const void *a, const void *b) { const person *p = a, *q = b; return p->age - q->age; }
static void show(void *x, void *ctx) { person *p = x; printf("%s%s(%d)", (const char *)ctx, p->name, p->age); }
void reverse(void *base, size_t n, size_t size) {
    char *lo = base, *hi = lo + (n - 1) * size;
    while (lo < hi) { for (size_t i = 0; i < size; i++) { char t = lo[i]; lo[i] = hi[i]; hi[i] = t; } lo += size; hi -= size; }
}
int main(void) {
    vector v; vec_init(&v, sizeof(int));
    for (int i = 1; i <= 5; i++) vec_push(&v, &i);
    int total = 0; vec_each(&v, add, &total);
    printf("%d %zu %zu %d %s\n", total, v.len, v.cap, *(int *)vec_at(&v, 4), vec_at(&v, 5) == NULL ? "NULL" : "?");
    free(v.data);
    vector p; vec_init(&p, sizeof(person));
    person people[] = { { "Zoe", 31 }, { "Abe", 25 }, { "Kim", 28 } };
    for (int i = 0; i < 3; i++) vec_push(&p, people + i);
    qsort(p.data, p.len, p.elem, by_age);
    vec_each(&p, show, " "); putchar('\n');
    person key = { .age = 28 }; person *hit = bsearch(&key, p.data, p.len, sizeof(person), by_age);
    printf("%s\n", hit ? hit->name : "nobody");
    reverse(p.data, p.len, p.elem); vec_each(&p, show, "/"); putchar('\n');
    free(p.data);
    return 0;
}
