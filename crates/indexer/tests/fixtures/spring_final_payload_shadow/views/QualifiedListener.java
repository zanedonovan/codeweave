package views;
import org.springframework.context.event.EventListener;
class model { static final class Done {} }
public class QualifiedListener {
 @EventListener public void qualifiedDecoy(model.Done event) {}
}
