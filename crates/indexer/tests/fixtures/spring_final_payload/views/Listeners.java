package views;
import model.Done;
import model.Recorded;
import org.springframework.context.event.EventListener;
import org.springframework.transaction.event.TransactionalEventListener;
public class Listeners {
 @EventListener public void onDone(Done event) {}
 @TransactionalEventListener public void afterDone(Done event) {}
 @EventListener public void onRecord(Recorded event) {}
 @TransactionalEventListener public void afterRecord(Recorded event) {}
}
