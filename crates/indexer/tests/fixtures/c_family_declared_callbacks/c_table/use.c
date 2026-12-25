#include "callbacks.h"
struct command { const char *name; void (*proc)(int); };
static struct command table[2] = {
    { "get", handle_get },
    { "set", /* 🧪 */ &handle_set },
};
int main(void) { return table[0].name[0] == 'g' ? 0 : 1; }
