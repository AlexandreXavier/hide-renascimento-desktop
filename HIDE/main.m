// The whole of the wrapper's own code: the app is hide_main, in crates/hide-app (ADR-0003).
extern int hide_main(void);

int main(int argc, const char *argv[]) {
    (void)argc;
    (void)argv;
    return hide_main();
}
