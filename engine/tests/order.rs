//! Where C leaves open what is worked out first, there is a note, and no question. Everywhere
//! else there is silence, because a note that is often wrong is soon not read.

use lowstack_engine::machine::{Inputs, Limits, Run};
use lowstack_engine::{build, Lang};

const TOOLS: &str = "#include <stdio.h>
#include <stdlib.h>
#include <string.h>
struct stack { int top; int items[10]; };
struct node { int v; struct node *l, *r; };
int count, calls, memo[50];
int next(void) { return ++count; }
int fact(int n) { calls++; return n < 2 ? 1 : n * fact(n - 1); }
int fib(int n) { if (n < 2) return n; if (memo[n]) return memo[n]; return memo[n] = fib(n - 1) + fib(n - 2); }
void push(struct stack *s, int x) { s->items[s->top++] = x; }
int pop(struct stack *s) { return s->items[--s->top]; }
int size(const struct stack *s) { return s->top; }
struct node *node(int v, struct node *l, struct node *r) {
    struct node *n = malloc(sizeof *n);
    n->v = v;
    n->l = l;
    n->r = r;
    return n;
}
int max(int a, int b) { return a > b ? a : b; }
int height(struct node *t) { return t ? 1 + max(height(t->l), height(t->r)) : 0; }
void swap(int *a, int *b) { int t = *a; *a = *b; *b = t; }
char *copy(char *d, const char *s) { char *start = d; while ((*d++ = *s++) != '\\0'); return start; }
int say(const char *t) { puts(t); return 1; }
int inc(int *p) { return ++*p; }
int id(int x) { return x; }
int trace(int n) { printf(\"%d\\n\", n); return n < 2 ? 1 : trace(n - 1) + trace(n - 2); }
int main(void) {
    struct stack q = {0}, r = {0}, *s = &q;
    struct node *t = node(1, node(2, NULL, NULL), node(3, NULL, NULL));
    int i = 1, j = 3, x = 5, a[5] = {1, 2, 3, 4, 5}, *p = a;
    char b[20], c[20];
    push(s, 1); push(s, 2); push(s, 3); push(s, 4); push(&r, 1);
";

/// Notes about the order, for one line put into the program above.
fn notes(line: &str) -> Vec<String> {
    let source = format!("{TOOLS}    {line}\n    return i + j + x + a[0] + *p + b[0] + c[0] + t->v;\n}}\n");
    let program = build(&source, Lang::C).unwrap_or_else(|e| panic!("{line}: {e:?}"));
    let here = TOOLS.lines().count() as u32 + 1;
    program.warnings.iter().filter(|w| w.message.contains("C does not say")).for_each(|w| assert_eq!(w.line, here));
    program.warnings.into_iter().filter(|w| w.message.contains("C does not say")).map(|w| w.message).collect()
}

#[test]
fn a_variable_that_changes_while_it_is_used() {
    for (line, says) in [
        ("printf(\"%d %d\\n\", i++, i);", "i is changed here and also used"),
        ("i = i++;", "i is changed twice"),
        ("x = x++ + ++x;", "x is changed twice"),
        ("a[i] = i++;", "i is changed here and also used"),
        ("a[i++] = a[i];", "i is changed here and also used"),
        ("x += x--;", "x is changed here and also used"),
        ("i = (j = 2) + j;", "j is changed here and also used"),
    ] {
        assert!(notes(line).first().is_some_and(|n| n.starts_with(says)), "{line}: {:?}", notes(line));
    }
}

#[test]
fn calls_that_get_in_each_others_way() {
    for line in [
        "printf(\"%d %d\\n\", pop(s), pop(s));",
        "printf(\"%d %d\\n\", pop(&q), q.top);",
        "printf(\"%d %d\\n\", size(s), pop(s));",
        "push(s, pop(s) - pop(s));",
        "printf(\"%d %d\\n\", next(), next());",
        "printf(\"%d! needs %d calls\\n\", fact(5), calls);",
        "printf(\"%d %d\\n\", inc(&x), x);",
        "x = max(say(\"a\"), say(\"b\"));",
        "printf(\"%c%c\\n\", getchar(), getchar());",
    ] {
        assert_eq!(notes(line), ["C does not say which of these two is worked out first."], "{line}");
    }
}

#[test]
fn silence_about_everything_that_is_settled() {
    for line in [
        "i = i + 1;",
        "a[i++] = 5; *p++ = 7; *p = *p + 1;",
        "x = id(x++);",
        "x = (i++, i);",
        "if (i++ < 9 && i > 2) x = i;",
        "x = i > j ? i-- : j--;",
        "swap(&a[i++], &a[j--]);",
        "push(&r, pop(&q) + pop(&q));",
        "printf(\"%d %d\\n\", size(&q), size(&r));",
        "printf(\"%d %d\\n\", pop(&q), pop(&r));",
        "printf(\"%d %d\\n\", fact(3), fact(4));",
        "printf(\"%d\\n\", fib(9) + fib(8));",
        "printf(\"%d %d %d\\n\", height(t), t->l->v, t->v);",
        "printf(\"%s %s\\n\", copy(b, \"x\"), copy(c, \"y\"));",
        "printf(\"%s %d\\n\", strcat(strcpy(b, \"ab\"), \"cd\"), rand() + rand());",
        "printf(\"%d\\n\", trace(3) + trace(2));",
        "for (i = 0, j = 4; i < j; i++, j--) swap(a + i, a + j);",
        "while (i --> 0) a[i] = i;",
        "i = j = x = 0; i += j += 2;",
    ] {
        assert!(notes(line).is_empty(), "{line}: {:?}", notes(line));
    }
}

#[test]
fn no_question_where_the_order_is_open() {
    let source = "#include <stdio.h>
int count = 0;
int next(void) { return ++count; }
int main(void) {
    int i = 4;
    int x = 2;
    printf(\"%d %d\\n\", next(), next());
    printf(\"%d %d\\n\",
           i++, i);
    x = i * 2;
    printf(\"%d\\n\", x);
    return 0;
}
";
    let program = build(source, Lang::C).expect("this builds");
    assert_eq!(program.warnings.iter().map(|w| w.line).collect::<Vec<_>>(), [7, 9]);
    let mut run = Run::new(program, Inputs::default(), Limits::default(), true);
    let lines: Vec<u32> = (0..60).flat_map(|seed| run.quiz(seed, 8)).map(|q| q.line).collect();
    assert!(lines.contains(&10) && lines.contains(&11), "{lines:?}");
    assert!(lines.iter().all(|l| ![7, 8, 9].contains(l)), "{lines:?}");
}
