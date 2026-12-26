#ifndef LAN_FREESTANDING_STRING_H
#define LAN_FREESTANDING_STRING_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

void *memcpy(void *dst, const void *src, size_t n);
void *memmove(void *dst, const void *src, size_t n);
void *memset(void *dst, int c, size_t n);
int memcmp(const void *lhs, const void *rhs, size_t n);
size_t strlen(const char *s);

#ifdef __cplusplus
}
#endif

#endif /* LAN_FREESTANDING_STRING_H */
