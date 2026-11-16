int add(int a, int b) { return a + b; }
int main(void) { int x = 3; int y = add(x, 4) * add(1, add(2, 3)); return y - 2; }
