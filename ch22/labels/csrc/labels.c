#include <stddef.h>
#include <stdint.h>

/* Fletcher-16 checksum of `len` bytes at `data`.
   `data` may be dangling only when `len` is 0. */
uint16_t fletcher16(const uint8_t *data, size_t len) {
    uint16_t sum1 = 0, sum2 = 0;
    for (size_t i = 0; i < len; i++) {
        sum1 = (uint16_t)((sum1 + data[i]) % 255);
        sum2 = (uint16_t)((sum2 + sum1) % 255);
    }
    return (uint16_t)((sum2 << 8) | sum1);
}

/* Writes the lowercase hex of `data` plus a NUL into `out`.
   Returns the number of hex characters written, or 0 if `out_cap`
   is smaller than 2 * len + 1. */
size_t hex_encode(const uint8_t *data, size_t len, char *out, size_t out_cap) {
    static const char digits[] = "0123456789abcdef";
    if (out_cap < 2 * len + 1) {
        return 0;
    }
    for (size_t i = 0; i < len; i++) {
        out[2 * i] = digits[data[i] >> 4];
        out[2 * i + 1] = digits[data[i] & 0x0f];
    }
    out[2 * len] = '\0';
    return 2 * len;
}
