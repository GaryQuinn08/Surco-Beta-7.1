package app.surco.player;

import java.util.*;

/** Changes only the upcoming tracks: the playing song and history stay in place. */
final class QueueOrder {
  private QueueOrder() {}
  static <T> void startShuffled(List<T> queue, int selected, Random random) {
    if (selected < 0 || selected >= queue.size()) return;
    T first = queue.remove(selected);
    Collections.shuffle(queue, random);
    queue.add(0, first);
  }

  static <T> void shuffle(List<T> queue, int current, Random random) {
    int start = Math.max(0, Math.min(queue.size(), current + 1));
    Collections.shuffle(queue.subList(start, queue.size()), random);
  }

  static <T> void restore(List<T> queue, int current, List<T> original) {
    int start = Math.max(0, Math.min(queue.size(), current + 1));
    Map<T, Integer> rank = new IdentityHashMap<>();
    for (int i = 0; i < original.size(); i++) rank.putIfAbsent(original.get(i), i);
    queue.subList(start, queue.size()).sort(
        Comparator.comparingInt(item -> rank.getOrDefault(item, Integer.MAX_VALUE)));
  }
}
