package app.surco.player;
import java.util.*;
public final class QueueOrderTest {
  static void check(boolean pass, String message) {
    if (!pass) throw new AssertionError(message);
  }
  public static void main(String[] args) {
    List<String> original = Arrays.asList("a", "b", "c", "d", "e", "f");
    ArrayList<String> queue = new ArrayList<>(original);
    QueueOrder.startShuffled(queue, 3, new Random(17));
    check(queue.get(0).equals("d"), "La pista elegida debe reproducirse primero");
    check(queue.size() == original.size() && queue.containsAll(original), "Sin pérdidas ni duplicados");
    QueueOrder.restore(queue, 0, original);
    check(queue.equals(Arrays.asList("d", "a", "b", "c", "e", "f")), "Restaurar solo el futuro");
    QueueOrder.shuffle(queue, 2, new Random(23));
    check(queue.subList(0, 3).equals(Arrays.asList("d", "a", "b")), "No modificar historial");
    QueueOrder.restore(queue, 2, original);
    check(queue.equals(Arrays.asList("d", "a", "b", "c", "e", "f")), "Restaurar tras cambiar modo");
    QueueOrder.shuffle(new ArrayList<String>(), 0, new Random(1));
    System.out.println("Pruebas de aleatorio y restauración de cola: correctas.");
  }
}
