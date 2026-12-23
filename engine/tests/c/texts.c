/* The parts of string.h, stdlib.h and stdio.h that labs with text use. */
#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct person { char name[12]; int age; };

int by_age(const void *a, const void *b) {
    const struct person *p = a, *q = b;
    return p->age - q->age;
}
int by_number(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }
int by_text(const void *a, const void *b) { return strcmp(*(char *const *)a, *(char *const *)b); }

int main(void) {
    int n[] = {5, 3, 9, 1, 4, 7}, key = 7;
    qsort(n, 6, sizeof n[0], by_number);
    for (int i = 0; i < 6; i++) printf("%d ", n[i]);
    int *hit = bsearch(&key, n, 6, sizeof(int), by_number);
    key = 6;
    printf("%d %s\n", (int)(hit - n), bsearch(&key, n, 6, 4, by_number) == NULL ? "none" : "some");
    struct person p[] = {{"ann", 40}, {"bo", 20}, {"cy", 30}, {"di", 25}};
    qsort(p, 4, sizeof *p, by_age);
    for (int i = 0; i < 4; i++) printf("%s:%d ", p[i].name, p[i].age);
    char *w[] = {"pear", "fig", "apple"};
    qsort(w, 3, sizeof(char *), by_text);
    for (int i = 0; i < 3; i++) printf("%s ", w[i]);
    puts("");

    char line[] = "  one, two,,three ";
    for (char *t = strtok(line, " ,"); t != NULL; t = strtok(NULL, " ,")) printf("[%s]", t);
    char *end;
    long v = strtol("  -77abc", &end, 10);
    printf("%ld %s %ld %ld %lu\n", v, end, strtol("0x1fz", NULL, 0), strtol("017", NULL, 0), strtoul("ff", NULL, 16));
    printf("%s %s %s ", strstr("hello world", "o w"), strrchr("a/b/c", '/'), strpbrk("hello", "xyzl"));
    printf("%u %u %d\n", (unsigned)strspn("aabc", "ab"), (unsigned)strcspn("hello, x", ",;"), strstr("ab", "c") == NULL);
    char *at = memchr("a-b-c", '-', 5);
    printf("%s\n", at);

    int a = 0, b = 0;
    char word[10], rest[20], c;
    short h;
    int k = sscanf("12 apples and 7", "%d %9s and %d", &a, word, &b);
    printf("%d %d %s %d\n", k, a, word, b);
    k = sscanf("key=value here", "%[^=]=%[a-z]", word, rest);
    printf("%d %s %s\n", k, word, rest);
    k = sscanf("9 z", "%hd %c", &h, &c);
    printf("%d %d %c\n", k, h, c);
    printf("%d %d\n", sscanf("x", "%d", &a), sscanf("4,5", "%d;%d", &a, &b));
    printf("%d %d\n", sscanf("10 20 30", "%*d %d", &a), a);
    k = sscanf("0x1F 077 -3", "%i %i %i", &a, &b, &key);
    printf("%d %d %d %d\n", k, a, b, key);

    char buf[8];
    while (fgets(buf, sizeof buf, stdin) != NULL) {
        buf[strcspn(buf, "\n")] = '\0';
        printf("<%s>", buf);
    }
    printf("%d %d %d %d\n", ispunct('!') != 0, isxdigit('g') != 0, isprint('\n') != 0, isblank('\t') != 0);
    fputs("fputs ", stdout);
    fputc('x', stdout);
    putc('\n', stdout);
    fprintf(stdout, "%5.2d|%-4s|\n", 7, "ab");
    char **list = malloc(3 * sizeof *list);
    for (int i = 0; i < 3; i++) list[i] = strdup(w[i]);
    for (int i = 0; i < 3; i++) { printf("%s ", list[i]); free(list[i]); }
    free(list);
    printf("%s %d\n", __func__, __LINE__);
    return 0;
}
