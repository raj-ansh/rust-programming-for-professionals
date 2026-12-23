#include <stdio.h>
#include "acme.h"

int main(void) {
    printf("GST: %lld\n", (long long)acme_gst_paise(19999, 18));
    printf("valid: %d %d %d\n",
           acme_sku_is_valid("MUG-1"),
           acme_sku_is_valid("mug 1"),
           acme_sku_is_valid(NULL));
    return 0;
}
