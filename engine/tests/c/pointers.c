#include <stdio.h>
#include <string.h>

int grid[3][4];
char *names[] = {"zero", "one", "two"};
int counter = 5;
int *where = &counter;

void fill(int g[][4], int rows) {
    for (int r = 0; r < rows; r++)
        for (int c = 0; c < 4; c++) g[r][c] = r * 10 + c;
}

int sum(const int *from, const int *to) {
    int s = 0;
    while (from != to) s += *from++;
    return s;
}

void set(int **slot, int *to) { *slot = to; }

int length(const char *s) {
    const char *p = s;
    while (*p) p++;
    return p - s;
}

int main(void) {
    fill(grid, 3);
    printf("%d %d %d\n", grid[2][3], *(*(grid + 1) + 2), sum(grid[0], grid[0] + 12));
    int a[] = {5, 4, 3, 2, 1};
    int *p = a + 1, *q = &a[4];
    printf("%d %d %d %d\n", *p, *q, (int)(q - p), p < q);
    *p++ = 10;
    *++p = 20;
    p[-1] += 7;
    p -= 2;
    for (int i = 0; i < 5; i++) printf("%d ", a[i]);
    printf("%d\n", *p);
    int x = 1, *r = &x, **rr = &r;
    **rr = 8;
    set(rr, where);
    *r += 1;
    printf("%d %d %d\n", x, counter, *where);
    for (int i = 0; i < 3; i++) printf("%s:%d ", names[i], length(names[i]));
    names[0]++;
    printf("%s %c\n", names[0], names[2][1]);
    char word[] = "stack";
    char *e = word + strlen(word) - 1;
    for (char *s = word; s < e; s++, e--) {
        char t = *s;
        *s = *e;
        *e = t;
    }
    printf("%s %d\n", word, (int)sizeof word);
    unsigned char *bytes = (unsigned char *)&x;
    x = 0x12345678;
    printf("%x %x %x %x\n", bytes[0], bytes[1], bytes[2], bytes[3]);
    int (*row)[4] = grid;
    row++;
    printf("%d %d\n", (*row)[1], row[1][0]);
    void *v = &x;
    printf("%x\n", *(int *)v);
    return 0;
}
