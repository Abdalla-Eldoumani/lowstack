/* Backtracking three times: a way out of a maze, five queens, and the orders of three letters. */
#include <stdio.h>
#include <stdlib.h>
enum { N = 5 };
static const int maze[N][N] = {
    {1, 0, 1, 1, 1},
    {1, 1, 1, 0, 1},
    {0, 0, 0, 0, 1},
    {1, 1, 1, 1, 1},
    {1, 0, 0, 0, 1}
};
static int seen[N][N], best = -1;
static struct { int r, c; } path[N * N];
int solve(int r, int c, int depth) {
    static const int dir[4][2] = {{0, 1}, {1, 0}, {0, -1}, {-1, 0}};
    if (r < 0 || c < 0 || r >= N || c >= N || !maze[r][c] || seen[r][c]) return 0;
    path[depth].r = r; path[depth].c = c;
    if (r == N - 1 && c == 0) { best = depth; return 1; }
    seen[r][c] = 1;
    for (int d = 0; d < 4; d++)
        if (solve(r + dir[d][0], c + dir[d][1], depth + 1)) return 1;
    seen[r][c] = 0;
    return 0;
}
int queens(int row, int cols, int d1, int d2, int n) {
    if (row == n) return 1;
    int total = 0;
    for (int c = 0; c < n; c++) {
        int a = 1 << c, b = 1 << (row + c), e = 1 << (row - c + n);
        if (cols & a || d1 & b || d2 & e) continue;
        total += queens(row + 1, cols | a, d1 | b, d2 | e, n);
    }
    return total;
}
void permute(char *a, int l, int r) {
    if (l == r) { printf("%s ", a); return; }
    for (int i = l; i <= r; i++) {
        char t = a[l]; a[l] = a[i]; a[i] = t;
        permute(a, l + 1, r);
        t = a[l]; a[l] = a[i]; a[i] = t;
    }
}
int main(void) {
    if (solve(0, 0, 0)) for (int i = 0; i <= best; i++) printf("(%d,%d)%s", path[i].r, path[i].c, i == best ? "\n" : "->");
    else puts("no way");
    printf("%d\n", queens(0, 0, 0, 0, 5));
    char s[] = "abc";
    permute(s, 0, 2); putchar('\n');
    return 0;
}
