using System;
class Decoy {
    public static void Stored() { }
}
class Signal {
    private Action Stored;
    private const int LIMIT = 3;
    private const int OTHER = LIMIT;
    public void Save(Action Stored) { this.Stored = Stored; }
    void Handle() { }
    void Add(Action a) { }
    void Invoke() { Add(Handle); }
    void Wire() {
        string marker = "🙂"; Action a = Handle;
        Add(Handle);
        Add(this.Handle);
        Add(a);
    }
    int Twice() { return LIMIT + LIMIT; }
    int ReadOther() { return OTHER; }
}
