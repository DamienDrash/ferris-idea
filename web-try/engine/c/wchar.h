// What the C code of two grammars uses and the C library of tree-sitter-language 0.1.7 for wasm32 does
// not have. Given to every C file with -include (see build.sh).
#pragma once
#include <stddef.h>
typedef int wint_t;
// SQLite's own C parts also meet the <stdint.h> of the grammars, which lacks these four.
typedef __INTMAX_TYPE__ intmax_t;
typedef __UINTMAX_TYPE__ uintmax_t;
#define INT64_C(c) c##LL
#define UINT64_C(c) c##ULL
// Only for names of HTML tags in Markdown, which are ASCII.
static inline wint_t towlower(wint_t c) { return c >= 'A' && c <= 'Z' ? c + 32 : c; }
#ifndef strcmp // SQLite's C parts have this and an allocator under names of their own
static inline int strcmp(const char *a, const char *b) {
    while (*a && *a == *b) { a++; b++; }
    return (unsigned char)*a - (unsigned char)*b;
}
// The C library brings an allocator that takes the memory from address 0 on for itself, as if nothing else
// were in the module; it overwrote the engine's own data. Weak, its definitions yield to those of alloc.rs.
__attribute__((weak)) void *malloc(size_t size);
__attribute__((weak)) void *calloc(size_t count, size_t size);
__attribute__((weak)) void *realloc(void *at, size_t size);
__attribute__((weak)) void free(void *at);
#endif
