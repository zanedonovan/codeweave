package views;
import model.Done;
import org.springframework.context.ApplicationListener;
public class Legacy implements ApplicationListener<Done> {
 @Override public void onApplicationEvent(Done event) {}
}
