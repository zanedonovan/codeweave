package app;
import model.Done;
import model.Recorded;
import org.springframework.context.ApplicationEventPublisher;
public class Publisher {
 public void inline(ApplicationEventPublisher sender){ sender.publishEvent(new Done()); }
 public void parameter(ApplicationEventPublisher sender, Done event){ sender.publishEvent(event); }
 public void local(ApplicationEventPublisher sender){ final Done event = new Done(); sender.publishEvent(event); }
 public void qualified(ApplicationEventPublisher sender, model.Done event){ sender.publishEvent(event); }
 public void recordInline(ApplicationEventPublisher sender){ sender.publishEvent(new Recorded(1)); }
 public void recordParameter(ApplicationEventPublisher sender, Recorded event){ sender.publishEvent(event); }
 public void recordLocal(ApplicationEventPublisher sender){ final Recorded event = new Recorded(1); sender.publishEvent(event); }
 public void decoy(ApplicationEventPublisher sender, other.Done event){ sender.publishEvent(event); }
 public void broad(ApplicationEventPublisher sender, Object event){ sender.publishEvent(event); }
 public void shadow(ApplicationEventPublisher sender, Done payload){ final other.Done event = new other.Done(); sender.publishEvent(event); }
}
