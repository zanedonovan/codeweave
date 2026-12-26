package model;
import org.springframework.context.ApplicationEvent;
public final class Done extends ApplicationEvent {
 public Done(){ super("source"); }
}
