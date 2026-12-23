#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <ctype.h>

#define SIZE 16
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define SQUARE(x) ((x) * (x))

int compare(int (*f)(const char *, const char *), const char *a, const char *b) {
    int r = f(a, b);
    return r < 0 ? -1 : r > 0;
}
int twice(int x) { return 2 * x; }
int apply(int (*f)(int), int n, int times) {
    while (times--) n = f(n);
    return n;
}
int (*ops[2])(int) = {twice, abs};

int main(void) {
    char buf[SIZE];
    strcpy(buf, "low");
    strcat(buf, "stack");
    printf("%s %d %d\n", buf, (int)strlen(buf), strcmp(buf, "lowstack"));
    printf("%d %d\n", compare(strcmp, "a", "b"), compare(strcmp, "b", "a"));
    printf("%d %d\n", apply(twice, 3, 4), ops[1](-6) + ops[0](4));
    char *at = strchr(buf, 's');
    printf("%s %d\n", at, (int)(at - buf));
    char small[4];
    strncpy(small, "abcdef", 3);
    small[3] = '\0';
    printf("%s %d\n", small, strncmp("abcx", "abcy", 3));
    int n = sprintf(buf, "%d-%s", 42, "x");
    printf("%s %d %d\n", buf, n, snprintf(buf, 4, "%d", 123456));
    printf("%s\n", buf);
    int *a = malloc(3 * sizeof(int));
    for (int i = 0; i < 3; i++) a[i] = SQUARE(i + 1);
    a = realloc(a, 5 * sizeof *a);
    a[3] = 16;
    a[4] = 25;
    int t = 0;
    for (int i = 0; i < 5; i++) t += a[i];
    printf("%d %d\n", t, MIN(t, 40 + 2));
    free(a);
    int *z = calloc(4, sizeof(int));
    printf("%d %d\n", z[0], z[3]);
    memset(z, 1, 4);
    memcpy(z + 1, z, 4);
    printf("%d %d %d\n", z[0], z[1], memcmp(z, z + 1, 4));
    free(z);
    for (char *p = "a1 B?"; *p; p++) printf("%d%d%d%d", !!isdigit(*p), !!isalpha(*p), !!isspace(*p), !!isupper(*p));
    printf("\n%c%c %d %d\n", toupper('q'), tolower('Q'), atoi("  -42abc"), abs(-3));
    puts("done");
    putchar('!');
    putchar('\n');
    char move[] = "abcdef";
    memmove(move + 2, move, 4);
    puts(move);
    int x, y;
    char w[10];
    int got = scanf("%d %d %9s", &x, &y, w);
    printf("%d %d %d %s\n", got, x, y, w);
    int ch, count = 0;
    while ((ch = getchar()) != EOF) count++;
    printf("%d\n", count);
    exit(3);
}
