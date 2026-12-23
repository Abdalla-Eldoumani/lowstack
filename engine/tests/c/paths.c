/* Shortest paths with a heap of structs, macros that take a type, and struct literals. */
#include <stdio.h>
#include <stdlib.h>
#include <limits.h>
#define PARENT(i) (((i) - 1) / 2)
#define LEFT(i)   (2 * (i) + 1)
#define RIGHT(i)  (2 * (i) + 2)
#define SWAP(T, a, b) do { T t_ = (a); (a) = (b); (b) = t_; } while (0)
#define INF INT_MAX
#define V 5
typedef struct { int dist, node; } item;
typedef struct { item *data; int size, cap; } heap;
heap *heap_new(int cap) { heap *h = malloc(sizeof(heap)); h->data = malloc(sizeof(item) * cap); h->size = 0; h->cap = cap; return h; }
void heap_push(heap *h, item x) {
    int i = h->size++;
    h->data[i] = x;
    while (i > 0 && h->data[PARENT(i)].dist > h->data[i].dist) { SWAP(item, h->data[i], h->data[PARENT(i)]); i = PARENT(i); }
}
item heap_pop(heap *h) {
    item top = h->data[0];
    h->data[0] = h->data[--h->size];
    for (int i = 0;;) {
        int s = i, l = LEFT(i), r = RIGHT(i);
        if (l < h->size && h->data[l].dist < h->data[s].dist) s = l;
        if (r < h->size && h->data[r].dist < h->data[s].dist) s = r;
        if (s == i) break;
        SWAP(item, h->data[i], h->data[s]);
        i = s;
    }
    return top;
}
void dijkstra(int g[V][V], int from) {
    int dist[V]; int done[V] = {0};
    for (int i = 0; i < V; i++) dist[i] = INF;
    heap *h = heap_new(V * V);
    dist[from] = 0;
    heap_push(h, (item){ 0, from });
    while (h->size) {
        item it = heap_pop(h);
        if (done[it.node]) continue;
        done[it.node] = 1;
        for (int v = 0; v < V; v++)
            if (g[it.node][v] && dist[it.node] + g[it.node][v] < dist[v]) {
                dist[v] = dist[it.node] + g[it.node][v];
                heap_push(h, (item){ .node = v, .dist = dist[v] });
            }
    }
    for (int i = 0; i < V; i++) if (dist[i] == INF) printf("%d: unreachable\n", i); else printf("%d: %d\n", i, dist[i]);
    free(h->data); free(h);
}
int main(void) {
    int g[V][V] = { { 0, 4, 1, 0, 0 }, { 4, 0, 2, 5, 0 }, { 1, 2, 0, 8, 0 }, { 0, 5, 8, 0, 0 } };
    dijkstra(g, 0);
    return 0;
}
