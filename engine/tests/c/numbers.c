#include <stdio.h>
#include <limits.h>
#include <stdint.h>

short half = -5;
unsigned char wrap = 250;
const int table[4] = {1, -2, 3, -4};
static int hidden = 0x7fffffff;

int main(void) {
    char c = 200;
    unsigned char u = 200;
    short s = 40000;
    unsigned short us = -1;
    printf("%d %d %d %d\n", c, u, s, us);
    wrap += 10;
    half <<= 2;
    printf("%d %d\n", wrap, half);
    int a = -17, b = 5;
    printf("%d %d %d %d\n", a / b, a % b, -a / b, a >> 2);
    unsigned ua = a, ub = 5;
    printf("%u %u %u\n", ua / ub, ua % ub, ua >> 28);
    printf("%d %d %d\n", a < b, ua < ub, a < (int)ub);
    printf("%d %d %d\n", INT_MAX, INT_MIN, INT_MIN + 1);
    printf("%d %x %o %u\n", 'A' + 1, 255, 8, UINT_MAX);
    int bits = 0;
    for (unsigned v = 0xF0F0; v; v &= v - 1) bits++;
    printf("%d %d %d\n", bits, ~0, !5);
    printf("%d %d %d\n", 6 & 3, 6 | 3, 6 ^ 3);
    printf("[%5d] [%-5d] [%05d] [%+d] [%.3d] [%5.2d]\n", 42, 42, -42, 42, 7, 3);
    printf("[%8s] [%-8s] [%.2s] [%c] [%%]\n", "abc", "abc", "abc", 'z');
    printf("%#x %X %08x\n", 48879, 48879, 48879);
    int m = 0;
    m += 3; m *= 7; m -= 1; m /= 4; m %= 3; m |= 8; m ^= 1; m &= 13; m <<= 3; m >>= 1;
    printf("%d\n", m);
    char q = 'a';
    q++; ++q; q += 2;
    int before = q--;
    printf("%c %d\n", q, before);
    int i = 5;
    int j = i++ * 2 + --i;
    printf("%d %d\n", i, j);
    int8_t t8 = 127; t8++;
    uint16_t t16 = 65535; t16++;
    int32_t big = 65536 * 3;
    printf("%d %d %d %d\n", t8, t16, big, (short)big + (char)300);
    printf("%d %d %d\n", (int)sizeof(int), (int)sizeof(char *), (int)(sizeof table / sizeof table[0]));
    printf("%d %d\n", table[1] * table[3], hidden);
    unsigned h = 2166136261u;
    for (const char *p = "lowstack"; *p; p++) h = (h ^ *p) * 16777619u;
    printf("%u %x\n", h, h);
    printf("%d\n", (a ^ b) & 0xFFF ? 1 + 2 * 3 - 4 / 2 : 9);
    long L = 100000L; long unsigned LU = 4000000000UL;
    printf("%ld %lu %hd %hhd\n", L, LU, 70000, 300);
    return 0;
}
