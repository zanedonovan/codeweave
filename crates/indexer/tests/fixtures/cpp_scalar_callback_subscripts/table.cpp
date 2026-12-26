typedef int Fn(int);
typedef int (*Ptr)(int);
static int left(int n) { return n; }
static int right(int n) { return -n; }
static int choose(int n) { return n < 0; }
static Fn *direct[2] = { &left, right };
static Ptr call_index[2] = { (Ptr)&right, left };
static const char *noise = "typedef int (*Fake)(int); fake[choose(n)](n);";
static const char *raw_noise = R"tag(/* typedef int Fake3(int); fake3[choose(n)](n); */ // \" )tag";
static const char quote = '"';
/* 🧪 typedef int Fake2(int); fake2[choose(n)](n); */
int by_literal(int n) { /* 🧪 */ return direct[0](n); }
int by_index(int i, int n) { return direct[i](n); }
int by_call(int n) { /* 🧪 */ return call_index[choose(n)](n); }
int by_octal(int n) { return direct[01](n); }
int by_hex(int n) { return direct[0x1](n); }
int by_binary(int n) { return direct[0+1](n); }
