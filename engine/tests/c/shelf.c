/* Books on a shelf: a linked list of structs, in the style of a lab hand-in. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdbool.h>

#define MAX_TITLE   (31)
#define NOT_FOUND   (-1)

typedef struct Date { unsigned short year; unsigned char month, day; } Date;

typedef struct Book
{
    char        title[MAX_TITLE + 1];
    float       price;
    Date        added;
    bool        lent;
    struct Book *next;
} Book;

typedef struct
{
    Book  *first;
    size_t count;
} Shelf;

static Book *newBook(const char *title, float price, Date added);
static void  addBook(Shelf *shelf, Book *book);
static Book *findBook(const Shelf *shelf, const char *title);
static bool  removeBook(Shelf *shelf, const char *title);
static void  printShelf(const Shelf *shelf);
static void  freeShelf(Shelf *shelf);

int main(void)
{
    Shelf shelf = { NULL, 0 };
    Date  today = { 2026, 12, 23 };

    addBook(&shelf, newBook("Computer Systems", 129.99f, today));
    addBook(&shelf, newBook("The C Programming Language", 67.5, (Date){ 1988, 3, 22 }));
    addBook(&shelf, newBook("A very long title that does not fit in there", 1, today));

    printShelf(&shelf);

    Book *b = findBook(&shelf, "Computer Systems");
    if (b != NULL) { b->lent = !b->lent; b->price *= 0.5; }
    printf("%s\n", findBook(&shelf, "Missing") ? "found" : "not found");
    printf("removed: %s\n", removeBook(&shelf, "The C Programming Language") ? "yes" : "no");
    printShelf(&shelf);
    freeShelf(&shelf);
    return EXIT_SUCCESS;
}

static Book *newBook(const char *title, float price, Date added)
{
    Book *book = (Book *)calloc(1, sizeof(Book));
    if (!book)
    {
        fprintf(stderr, "%s:%d: out of memory\n", __FILE__, __LINE__);
        exit(EXIT_FAILURE);
    }
    strncpy(book->title, title, MAX_TITLE);
    book->title[MAX_TITLE] = '\0';
    book->price = price;
    book->added = added;
    return book;
}

static void addBook(Shelf *shelf, Book *book)
{
    book->next   = shelf->first;
    shelf->first = book;
    shelf->count++;
}

static Book *findBook(const Shelf *shelf, const char *title)
{
    for (Book *b = shelf->first; b; b = b->next)
        if (strcmp(b->title, title) == 0)
            return b;
    return NULL;
}

static bool removeBook(Shelf *shelf, const char *title)
{
    Book **link = &shelf->first;
    while (*link)
    {
        Book *b = *link;
        if (!strcmp(b->title, title))
        {
            *link = b->next;
            free(b);
            shelf->count -= 1;
            return true;
        }
        link = &b->next;
    }
    return false;
}

static void printShelf(const Shelf *shelf)
{
    const Book *b;
    int i = 1;
    printf("%zu book%s\n", shelf->count, shelf->count == 1 ? "" : "s");
    for (b = shelf->first; b != NULL; b = b->next)
        printf("%2d. %-*s $%7.2f %04hu-%02hhu-%02hhu%s\n", i++, MAX_TITLE, b->title, b->price,
               b->added.year, b->added.month, b->added.day, b->lent ? " (lent)" : "");
}

static void freeShelf(Shelf *shelf)
{
    Book *b = shelf->first, *next;
    for (; b; b = next) { next = b->next; free(b); }
    shelf->first = NULL;
    shelf->count = 0;
}
