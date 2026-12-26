package views;
import model.Done;
import org.springframework.context.event.EventListener;
public class ArrayListener {
 @EventListener public void arrayDecoy(Done event[]) {}
}
