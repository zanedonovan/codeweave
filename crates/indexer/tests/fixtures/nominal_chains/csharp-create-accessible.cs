class Aaa { void Bar() {} }
class Foo {
    public static Foo Create() { return new Foo(); }
    public void Bar() {}
}
class Caller {
    void Run() { Foo.Create().Bar(); }
}
