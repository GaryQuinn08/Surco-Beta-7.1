package app.surco.player;

import android.content.*;
import android.media.MediaDataSource;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.security.cert.*;
import java.util.*;
import javax.net.ssl.*;
import org.json.*;

final class Server {
  final String base, pin, route;
  String name = "PC";
  private final Context app;

  boolean outside() {
    return !route.isEmpty();
  }

  private volatile boolean metered, guest;
  volatile boolean mayDownload = true;

  boolean metered() {
    return metered;
  }

  private SSLSocketFactory factory;
  private String session;

  Server(Context context, String url, String pin, String session, String route) throws Exception {
    this.app = context.getApplicationContext();
    this.route = route;
    if (outside() && pin.isEmpty()) throw new IOException("Falta la huella de la PC.");
    URI u = new URI(url.trim());
    if (!"https".equalsIgnoreCase(u.getScheme())
        || u.getHost() == null
        || u.getUserInfo() != null
        || u.getQuery() != null
        || u.getFragment() != null
        || !(u.getPath().isEmpty() || u.getPath().equals("/")))
      throw new IOException("Indica una dirección HTTPS sin rutas adicionales.");
    this.base = "https://" + u.getRawAuthority();
    this.pin = pin;
    this.session = session;
    if (!pin.isEmpty() && !pin.matches("[0-9a-f]{64}")) throw new IOException("Código incompleto.");
  }

  // Local playback and app startup never need a TLS context.
  private synchronized SSLSocketFactory sockets() throws GeneralSecurityException {
    if (factory != null) return factory;
    SSLContext ssl = SSLContext.getInstance("TLS");
    ssl.init(
        null,
        new TrustManager[] {
          new X509TrustManager() {
            public void checkClientTrusted(X509Certificate[] chain, String type)
                throws CertificateException {
              throw new CertificateException();
            }

            public X509Certificate[] getAcceptedIssuers() {
              return new X509Certificate[0];
            }

            public void checkServerTrusted(X509Certificate[] chain, String type)
                throws CertificateException {
              if (chain == null || chain.length == 0) throw new CertificateException();
              try {
                chain[0].checkValidity();
                StringBuilder b = new StringBuilder();
                for (byte v : MessageDigest.getInstance("SHA-256").digest(chain[0].getEncoded()))
                  b.append(String.format(Locale.ROOT, "%02x", v & 255));
                if (!pin.equals(b.toString()))
                  throw new CertificateException("Cambió el certificado de la PC.");
              } catch (GeneralSecurityException ex) {
                throw new CertificateException(ex);
              }
            }
          }
        },
        null);
    factory = ssl.getSocketFactory();
    return factory;
  }

  private boolean legacy;

  String key() {
    return pin.isEmpty() ? base : pin;
  }

  String localId(String id) {
    if (legacy) return id;
    try {
      byte[] hash =
          MessageDigest.getInstance("SHA-256")
              .digest((key() + ":" + id).getBytes(StandardCharsets.UTF_8));
      char[] digits = "0123456789abcdef".toCharArray();
      StringBuilder result = new StringBuilder(64);
      for (byte b : hash) result.append(digits[(b & 255) >>> 4]).append(digits[b & 15]);
      return result.toString();
    } catch (NoSuchAlgorithmException e) {
      throw new AssertionError(e);
    }
  }

  static ArrayList<Server> saved(Context c) {
    ArrayList<Server> servers = new ArrayList<>();
    SharedPreferences prefs = c.getSharedPreferences("libraries", 0);
    if (prefs.contains("entries")) {
      try {
        JSONArray data = new JSONArray(prefs.getString("entries", "[]"));
        for (int i = 0; i < data.length(); i++) {
          try {
            JSONObject obj = data.getJSONObject(i);
            Server item =
                new Server(
                    c,
                    obj.getString("base"),
                    obj.getString("pin"),
                    obj.getString("session"),
                    obj.getString("route"));
            item.name = obj.getString("name");
            item.legacy = obj.optBoolean("legacy");
            servers.add(item);
          } catch (Exception ignored) {
          }
        }
      } catch (JSONException ignored) {
      }
      return servers;
    }
    // Earlier releases kept one personal session in each of two slots.
    for (String slot : new String[] {"server", "server_termux"}) {
      SharedPreferences p = c.getSharedPreferences(slot, 0);
      if (!p.contains("base")) continue;
      try {
        Server item =
            new Server(
                c,
                p.getString("base", ""),
                p.getString("pin", ""),
                p.getString("session", ""),
                p.getString("route", ""));
        item.name = slot.equals("server") ? "PC" : "Termux";
        item.legacy = true;
        servers.add(item);
      } catch (Exception ignored) {
      }
    }
    return servers;
  }

  static void store(Context c, List<Server> entries) {
    JSONArray array = new JSONArray();
    try {
      for (Server s : entries)
        array.put(
            new JSONObject()
                .put("name", s.name)
                .put("base", s.base)
                .put("pin", s.pin)
                .put("session", s.session)
                .put("route", s.route)
                .put("legacy", s.legacy));
    } catch (JSONException e) {
      throw new IllegalStateException(e);
    }
    c.getSharedPreferences("libraries", 0).edit().putString("entries", array.toString()).apply();
    for (String slot : new String[] {"server", "server_termux"})
      c.getSharedPreferences(slot, 0).edit().clear().apply();
  }

  void prepare(List<Server> entries) {
    Set<String> names = new HashSet<>();
    for (Server s : entries) {
      if (s.key().equals(key())) {
        name = s.name;
        legacy = s.legacy;
        return;
      }
      names.add(s.name.toLowerCase(Locale.ROOT));
    }
    String prefix = name;
    int n = 2;
    while (names.contains(name.toLowerCase(Locale.ROOT))) name = prefix + " " + n++;
  }

  void remember(Context c) {
    ArrayList<Server> entries = saved(c);
    entries.removeIf(s -> s.key().equals(key()));
    entries.add(this);
    store(c, entries);
  }

  void forget(Context c) {
    ArrayList<Server> entries = saved(c);
    entries.removeIf(s -> s.key().equals(key()));
    store(c, entries);
  }

  static Server connect(Context context, String address, String password) throws Exception {
    String[] parts = address.trim().split("\\|", -1);
    String pin = "", route = "";
    if (parts.length == 4 && parts[0].equals("surco-pc1")) {
      address = parts[1];
      pin = parts[2];
      password = parts[3];
      if (pin.isEmpty() || !password.matches("[0-9a-f]{48}"))
        throw new IOException("Código incorrecto.");
    } else if (parts.length == 6 && parts[0].equals("surco-pc2")) {
      if (!parts[1].matches("[a-f0-9]{64}")
          || !parts[3].matches("[a-f0-9]{48}")
          || !parts[5].matches("[a-f0-9]{48}")
          || address.length() > 512) throw new IOException("Código para datos móviles incorrecto.");
      route = parts[1] + "|" + parts[2] + "|" + parts[3];
      address = "https://pc-" + parts[1].substring(0, 24) + ".invalid";
      pin = parts[4];
      password = parts[5];
    }
    Server result = new Server(context, address, pin, "", route);
    HttpsURLConnection c = result.open("/api/login");
    try {
      post(c, new JSONObject().put("password", password).toString());
      check(c);
      if ("Termux".equals(c.getHeaderField("X-Surco-Source"))) result.name = "Termux";
      String header = c.getHeaderField("Set-Cookie");
      if (header == null || !header.split(";")[0].matches("__Host-surco=[a-f0-9]{64}"))
        throw new IOException("El servidor no devolvió una sesión de Surco.");
      result.session = header.split(";")[0];
      result.prepare(saved(context));
      return result;
    } finally {
      c.disconnect();
    }
  }

  HttpsURLConnection open(String path) throws Exception {
    URL url = new URL((outside() ? Remote.localAddress(app, route) : base) + path);
    HttpsURLConnection c =
        (HttpsURLConnection)
            (outside() ? url.openConnection(Proxy.NO_PROXY) : url.openConnection());
    if (!pin.isEmpty()) c.setSSLSocketFactory(sockets());
    c.setInstanceFollowRedirects(false);
    c.setUseCaches(false);
    c.setConnectTimeout(8500);
    c.setReadTimeout(outside() ? 30000 : 18000);
    c.setRequestProperty("Accept-Encoding", "identity");
    if (!session.isEmpty()) c.setRequestProperty("Cookie", session);
    return c;
  }

  private static void post(HttpsURLConnection c, String body) throws IOException {
    byte[] bytes = body.getBytes(StandardCharsets.UTF_8);
    c.setRequestMethod("POST");
    c.setDoOutput(true);
    c.setRequestProperty("Content-Type", "application/json");
    c.setFixedLengthStreamingMode(bytes.length);
    try (OutputStream out = c.getOutputStream()) {
      out.write(bytes);
    }
  }

  static void check(HttpsURLConnection c) throws IOException {
    int status = c.getResponseCode();
    if (status == 403) throw new IOException("Tu cuenta no tiene permiso para esta acción.");
    if (status == 401)
      throw new IOException("Clave o sesión inválida. Vuelve a vincular el servidor.");
    if (status < 200 || status >= 300)
      throw new IOException("Respuesta inesperada de Surco (" + status + ").");
  }

  byte[] get(String path, int limit, boolean rescan) throws Exception {
    HttpsURLConnection c = open(path);
    try {
      if (rescan) post(c, "{}");
      check(c);
      if (path.equals("/api/library") || path.equals("/api/rescan")) {
        guest = "1".equals(c.getHeaderField("X-Surco-Guest"));
        mayDownload = !guest || "1".equals(c.getHeaderField("X-Surco-Download"));
      }
      try (InputStream in = c.getInputStream();
          ByteArrayOutputStream out = new ByteArrayOutputStream()) {
        byte[] buffer = new byte[32768];
        for (int n; (n = in.read(buffer)) != -1; ) {
          if (out.size() + n > limit) throw new IOException("Archivo demasiado grande.");
          out.write(buffer, 0, n);
        }
        return out.toByteArray();
      }
    } finally {
      c.disconnect();
    }
  }

  ArrayList<Song> library(boolean rescan) throws Exception {
    if (outside()) {
      android.net.ConnectivityManager cm =
          app.getSystemService(android.net.ConnectivityManager.class);
      metered = cm != null && cm.getActiveNetwork() != null && cm.isActiveNetworkMetered();
    }
    String data =
        new String(
            get(rescan ? "/api/rescan" : "/api/library", 24 * 1024 * 1024, rescan),
            StandardCharsets.UTF_8);
    String clean = Core.catalog(data);
    if (clean == null) throw new IOException("La dirección no corresponde a un servidor Surco.");
    JSONArray array = new JSONArray(clean);
    ArrayList<Song> songs = new ArrayList<>();
    for (int i = 0; i < array.length(); i++)
      songs.add(Song.from(array.getJSONObject(i), this, null));
    return songs;
  }

  static String error(Exception e) {
    if (e instanceof SSLException)
      return "Comprueba que el servidor tenga Internet y vuelve a intentarlo.";
    if (e instanceof SocketException
        || e instanceof UnknownHostException
        || e instanceof SocketTimeoutException)
      return "Servidor sin conexión. Revisa la red y vuelve a intentarlo.";
    return e instanceof IOException && e.getMessage() != null
        ? e.getMessage()
        : "Comprueba la dirección y el código de Surco.";
  }

  // Android reads only the requested ranges. Each seek uses the same TLS and cookie policy as
  // login.
  static final class Stream extends MediaDataSource {
    private final Song song;
    private HttpsURLConnection connection;
    private InputStream in;
    private long position = -1, endExclusive = -1;
    // Android probes the same header repeatedly before it chooses a decoder.
    // Keep a bounded prefix rather than reconnecting for every short read.
    private final byte[] prefix = new byte[256 * 1024];
    private int cached;
    private boolean closed;

    Stream(Song song) {
      this.song = song;
    }

    public long getSize() {
      return song.size;
    }

    private void disconnect() {
      if (connection != null) connection.disconnect();
      if (in != null)
        try {
          in.close();
        } catch (Exception ignored) {
        }
      in = null;
      connection = null;
      position = -1;
    }

    public synchronized int readAt(long offset, byte[] b, int start, int count) throws IOException {
      try {
        return readRange(offset, b, start, count);
      } catch (IOException e) {
        if (!song.server.outside() || closed) throw e;
        // Resume at the requested byte after a transient interruption or Wi-Fi handoff.
        return readRange(offset, b, start, count);
      }
    }

    private int readRange(long offset, byte[] b, int start, int count) throws IOException {
      if (closed || offset >= song.size || offset < 0) return -1;
      if (count == 0) return 0;
      if (offset < cached) {
        int n = Math.min(count, cached - (int) offset);
        System.arraycopy(prefix, (int) offset, b, start, n);
        return n;
      }
      try {
        if (offset != position || in == null || offset >= endExclusive) {
          disconnect();
          connection =
              song.server.open((song.server.guest ? "/stream/" : "/audio/") + song.remoteId);
          // Bound read-ahead on Internet connections, including Android's metadata probes.
          endExclusive =
              song.server.outside()
                  ? offset + Math.min(1024L * 1024, song.size - offset)
                  : song.size;
          connection.setRequestProperty("Range", "bytes=" + offset + "-" + (endExclusive - 1));
          check(connection);
          if (connection.getResponseCode() != 206
              || !("bytes " + offset + "-" + (endExclusive - 1) + "/" + song.size)
                  .equals(connection.getHeaderField("Content-Range")))
            throw new IOException("La pista cambió. Actualiza la biblioteca.");
          in = new BufferedInputStream(connection.getInputStream(), 131072);
          position = offset;
        }
        if (offset == cached && cached < prefix.length) {
          int n =
              in.read(prefix, cached, (int) Math.min(prefix.length - cached, song.size - offset));
          if (n < 0) throw new EOFException();
          int copied = Math.min(count, n);
          System.arraycopy(prefix, cached, b, start, copied);
          cached += n;
          position += n;
          return copied;
        }
        int n = in.read(b, start, (int) Math.min(count, song.size - offset));
        if (n < 0) throw new EOFException();
        position += n;
        return n;
      } catch (Exception e) {
        disconnect();
        throw new IOException(e);
      }
    }

    public synchronized void close() {
      closed = true;
      disconnect();
    }
  }
}
