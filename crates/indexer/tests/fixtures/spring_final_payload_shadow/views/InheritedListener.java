package views;
import model.Done;
import org.springframework.context.event.EventListener;
interface ListenerHolder { final class Done {} }
public class InheritedListener implements ListenerHolder {
 @EventListener public void inheritedListener(Done event) {}
}
