package app;
import model.Done;
import org.springframework.context.ApplicationEventPublisher;
interface SenderHolder { interface ApplicationEventPublisher { void publishEvent(Object event); } }
public class InheritedSender implements SenderHolder {
 public void inheritedSender(ApplicationEventPublisher sender, Done event){ sender.publishEvent(event); }
}
