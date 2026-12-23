/* Lets the reference compiler's programs run under qemu-riscv32: start, exit, read, write. */
#include <stdio.h>

static long call(long n, long a, long b, long c) {
    register long a0 __asm__("a0") = a, a1 __asm__("a1") = b, a2 __asm__("a2") = c, a7 __asm__("a7") = n;
    __asm__ volatile("ecall" : "+r"(a0) : "r"(a1), "r"(a2), "r"(a7) : "memory");
    return a0;
}
static int put(char c, FILE *f) { (void)f; call(64, 1, (long)&c, 1); return (unsigned char)c; }
static int get(FILE *f) { unsigned char c; (void)f; return call(63, 0, (long)&c, 1) == 1 ? c : _FDEV_EOF; }
static FILE io = FDEV_SETUP_STREAM(put, get, NULL, _FDEV_SETUP_RW);
FILE *const stdin = &io, *const stdout = &io, *const stderr = &io;

void _exit(int code) { call(93, code, 0, 0); for (;;) {} }
int main(void);
static char heap[1 << 16];
static char *brk = heap;
void *sbrk(ptrdiff_t n) { char *p = brk; brk += n; return p; }
/* strtok and rand keep what they remember per thread, at the address in tp. */
char thread[256] __attribute__((aligned(16)));
__attribute__((naked, noreturn)) void _start(void) {
    __asm__ volatile(".option push\n.option norelax\nla gp, __global_pointer$\n.option pop\nla tp, thread\n"
                     "call main\ncall _exit");
}
