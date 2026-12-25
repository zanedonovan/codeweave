#include "callbacks.hpp"

void (*callbacks[2])(int) = {
    handle_alpha,
    /* 🧪 */ &handle_beta,
};

int main(void) { return 0; }
