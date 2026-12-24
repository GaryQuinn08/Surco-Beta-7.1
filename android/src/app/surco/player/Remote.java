package app.surco.player;

import android.content.Context;
import android.net.ConnectivityManager;
import android.net.Network;
import java.io.IOException;

final class Remote {
  static {
    System.loadLibrary("surco_link");
  }

  private static native void init(Context application);

  private static native int open(String route, long network);

  static String localAddress(Context app, String route) throws IOException {
    init(app);
    ConnectivityManager cm = app.getSystemService(ConnectivityManager.class);
    Network net = cm.getActiveNetwork();
    if (net == null) throw new IOException("Sin Internet. Puedes escuchar tu música en Descargas.");
    int port = open(route, net.getNetworkHandle());
    if (port <= 0) throw new IOException("Enlace de PC inválido. Escanea el QR de Fuera de casa.");
    return "https://127.0.0.1:" + port;
  }

  static void stop() {
    open("", 0);
  }
}
