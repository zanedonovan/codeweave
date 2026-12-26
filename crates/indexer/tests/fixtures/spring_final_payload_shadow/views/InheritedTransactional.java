package views;
import model.Done;
import org.springframework.transaction.event.TransactionalEventListener;
public class InheritedTransactional implements ListenerHolder {
 @TransactionalEventListener public void inheritedTransactional(Done event) {}
}
