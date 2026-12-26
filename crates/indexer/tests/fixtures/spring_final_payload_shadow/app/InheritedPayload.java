package app;
import model.Done;
import org.springframework.context.ApplicationEventPublisher;
interface EventHolder { final class Done {} }
public class InheritedPayload implements EventHolder {
 public void inheritedPayload(ApplicationEventPublisher sender, Done event){ sender.publishEvent(event); }
}
