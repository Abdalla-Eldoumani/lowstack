/* First values with and without inner braces, by name, by number and by both. */
#include <stdio.h>
struct point { int x, y; };
struct named { char name[6]; struct point at; int tags[2]; };
typedef int (*op)(int, int);
int add(int a, int b) { return a + b; }
const struct { const char *name; op f; } table[] = { { "add", add }, { NULL, NULL } };
int grid[3][3] = {0};
int flat[2][3] = { 1, 2, 3, 4, 5, 6 };
int part[3][2] = { 1, 2, 3 };
struct point ps[] = { 1, 2, 3, 4, 5 };
struct named ns[2] = { "ab", 1, 2, 3, 4, "cd", { 5, 6 }, 7 };
void more(void);
int main(void)
{
    more();
    struct point p = { 8, 9 };
    struct named n = { "xyz", p, 1, 2 };
    struct named m[2] = { { "q", { 1 }, { 2 } }, "r", p, { 3, 4 } };
    int cube[2][2][2] = { { 1, 2, 3 }, 5, 6 };
    int mixed[2][3] = { { 1 }, 2, 3 };
    char words[2][4] = { "ab", "cd" };
    union { struct point p; int i; } u[2] = { 1, 2, 3 };
    for (int i = 0; i < 3; i++) printf("%d%d%d %d%d ", grid[i][0], grid[i][1], grid[i][2], part[i][0], part[i][1]);
    printf("\n%d %d, %d %d\n", flat[1][0], flat[1][2], (int)(sizeof ps / sizeof *ps), ps[2].y);
    printf("%s %d %d %d %d / %s %d %d %d %d\n", ns[0].name, ns[0].at.x, ns[0].at.y, ns[0].tags[0], ns[0].tags[1], ns[1].name, ns[1].at.x, ns[1].at.y, ns[1].tags[0], ns[1].tags[1]);
    printf("%s %d %d %d %d\n", n.name, n.at.x, n.at.y, n.tags[0], n.tags[1]);
    printf("%s %d %d %d %d / %s %d %d %d %d\n", m[0].name, m[0].at.x, m[0].at.y, m[0].tags[0], m[0].tags[1], m[1].name, m[1].at.x, m[1].at.y, m[1].tags[0], m[1].tags[1]);
    for (int i = 0; i < 8; i++) printf("%d ", (&cube[0][0][0])[i]);
    printf("%d%d%d %d%d%d %s%s\n", mixed[0][0], mixed[0][1], mixed[0][2], mixed[1][0], mixed[1][1], mixed[1][2], words[0], words[1]);
    printf("%d %d %d %d\n", u[0].p.x, u[0].p.y, u[1].p.x, u[1].p.y);
    printf("%s %d %s\n", table[0].name, table[0].f(2, 3), table[1].f == NULL ? "end" : "more");
    return 0;
}
struct deep { struct named who; int grid[2][3]; };
void more(void)
{
    struct deep d = { .who.at.y = 4, .who.name = "zz", .grid[1][1] = 5, 6 };
    int m[3][3] = { [1][1] = 5, 6, 7, [0] = { 1 } };
    struct point list[] = { [2].y = 9, [0] = { 1, 2 }, { 3 } };
    union { int i; char c[4]; struct point p; } u = { .c = { 'a', 'b' } }, v = { .p.y = 3 };
    printf("%s %d %d %d%d%d %d%d%d\n", d.who.name, d.who.at.x, d.who.at.y, d.grid[0][0], d.grid[0][1], d.grid[0][2], d.grid[1][0], d.grid[1][1], d.grid[1][2]);
    for (int i = 0; i < 9; i++) printf("%d", m[i / 3][i % 3]);
    printf(" %d %d%d %d%d %d%d\n", (int)(sizeof list / sizeof *list), list[0].x, list[0].y, list[1].x, list[1].y, list[2].x, list[2].y);
    printf("%d %d %d\n", u.c[0], u.c[1], v.p.y);
}
