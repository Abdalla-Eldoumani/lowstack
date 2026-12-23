/* A recursive descent calculator: static state, an enum of tokens and strtol. */
#include <stdio.h>
#include <stdlib.h>
#include <ctype.h>
#include <string.h>
typedef enum { NUM, PLUS, MINUS, STAR, SLASH, LP, RP, END, BAD } Kind;
typedef struct { Kind kind; int value; } Token;
static const char *src;
static Token tok;
static void advance(void) {
    while (isspace((unsigned char)*src)) src++;
    if (isdigit((unsigned char)*src)) {
        char *end;
        tok.kind = NUM;
        tok.value = (int)strtol(src, &end, 10);
        src = end;
        return;
    }
    switch (*src) {
    case '\0': tok.kind = END; return;
    case '+': tok.kind = PLUS; break;
    case '-': tok.kind = MINUS; break;
    case '*': tok.kind = STAR; break;
    case '/': tok.kind = SLASH; break;
    case '(': tok.kind = LP; break;
    case ')': tok.kind = RP; break;
    default: tok.kind = BAD; break;
    }
    ++src;
}
static int expr(void);
static int factor(void) {
    int v;
    if (tok.kind == MINUS) { advance(); return -factor(); }
    if (tok.kind == LP) {
        advance();
        v = expr();
        if (tok.kind != RP) { printf("expected )\n"); exit(1); }
        advance();
        return v;
    }
    v = tok.value;
    advance();
    return v;
}
static int term(void) {
    int v = factor();
    while (tok.kind == STAR || tok.kind == SLASH) {
        Kind op = tok.kind;
        advance();
        int r = factor();
        v = op == STAR ? v * r : r ? v / r : 0;
    }
    return v;
}
static int expr(void) {
    int v = term();
    for (;;) {
        if (tok.kind == PLUS) { advance(); v += term(); }
        else if (tok.kind == MINUS) { advance(); v -= term(); }
        else return v;
    }
}
int main(void) {
    const char *tests[] = { "1 + 2 * 3", "(1 + 2) * 3", "-4 * (2 - 7) / 3", "100/7", "2*(3+(4-1))" };
    for (size_t i = 0; i < sizeof tests / sizeof tests[0]; ++i) {
        src = tests[i];
        advance();
        printf("%-18s = %d\n", tests[i], expr());
    }
    return 0;
}
