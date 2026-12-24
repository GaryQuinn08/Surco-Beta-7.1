package app.surco.player;

final class Core {
  static {
    System.loadLibrary("surco_mobile");
  }

  static native String catalog(String json);

  static native int[] filter(String labels, String search);
}
