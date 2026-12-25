package app;
import api.Handlers;
import java.util.function.IntConsumer;
public final class Use {
    static void register(IntConsumer cb) {}
    void wire() { register(Handlers::onMessage); }
    void assign() { Runnable cb = Handlers::reset; }
}
