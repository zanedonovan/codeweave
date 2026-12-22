class Config {}
class Foo {
    internal static Foo Make(Config c) { return new Foo(); }
    internal void Build() {}
}
class Caller {
    void Run() { Foo.Make(new Config()).Build(); }
}
