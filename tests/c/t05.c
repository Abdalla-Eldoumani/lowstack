int main(void) { int x = 0x1234; int y = (x >> 4) & 0xff; int z = (y << 2) | 1; int w = z ^ 0x55; return (~w & 0x7f) + (-3 + 5); }
