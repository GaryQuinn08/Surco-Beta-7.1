package app.surco.player;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.util.*;
import javax.crypto.*;
import javax.crypto.spec.*;

final class Pairing {
  private static final String ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
  private static final byte[] LABEL = "Surco-Pair-1".getBytes(StandardCharsets.US_ASCII);

  static String clean(String s) {
    if (s == null || s.length() > 1600) return "";
    return s.replaceAll("[\\s\\u00a0\\u200b\\ufeff]+", "");
  }

  static boolean invitation(String code) {
    return code.length() <= 512
        && (code.startsWith("surco-pc1|")
            || code.startsWith("surco-pc2|")
            || code.startsWith("SURCO3:"));
  }

  static boolean accountAddress(String address) {
    return address.contains("/#surco=") || address.contains("|cuenta-");
  }

  // Interoperable with the existing server account format; no password is saved.
  static String account(String address, String user, char[] password) throws Exception {
    address = address.trim();
    try {
      if (address.length() > 1024 || user.trim().isEmpty() || password.length == 0)
        throw new IOException("Escribe la dirección, el usuario y la contraseña del servidor.");
      if (address.contains("/#surco=")) {
        String[] pair = address.split("/#surco=", -1);
        if (pair.length != 2) throw invalid();
        String[] metadata = pair[1].split("\\.", -1);
        URI uri = new URI(pair[0]);
        String host = uri.getHost();
        if (metadata.length != 2 || !"https".equals(uri.getScheme()) || host == null
            || !host.matches("[0-9.]+") || uri.getPort() < 1 || uri.getUserInfo() != null
            || uri.getQuery() != null || !uri.getPath().isEmpty()
            || !InetAddress.getByName(host).isSiteLocalAddress()) throw invalid();
        address = "surco-pc1|" + pair[0] + "|" + metadata[0] + "|cuenta-" + metadata[1];
      }
      String[] fields = address.split("\\|", -1);
      int n = fields.length;
      if (!((n == 4 && fields[0].equals("surco-pc1")) || (n == 6 && fields[0].equals("surco-pc2")))
          || !fields[n-2].matches("[a-f0-9]{64}") || !fields[n-1].matches("cuenta-[a-f0-9]{32}"))
        throw new IOException("Copia la dirección completa de acceso que muestra el servidor.");
      String salt = fields[n-1].substring(7);
      byte[] scope = ("surco-access-v1|" + salt + "|" + user.trim()).getBytes(StandardCharsets.UTF_8);
      PBEKeySpec spec = new PBEKeySpec(password, scope, 600000, 192);
      byte[] key;
      try { key = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded(); }
      finally { spec.clearPassword(); }
      String result = address.substring(0,address.lastIndexOf('|')+1) + hex(key,0,key.length);
      Arrays.fill(key,(byte)0);
      return result;
    } finally { Arrays.fill(password,'\0'); }
  }

  private static byte[] decode(String s) throws IOException {
    s = s.toUpperCase(Locale.ROOT).replace('O', '0').replace('I', '1').replace('L', '1');
    ByteArrayOutputStream data = new ByteArrayOutputStream();
    int bits = 0, n = 0;
    for (char ch : s.toCharArray()) {
      int v = ALPHABET.indexOf(ch);
      if (v < 0) throw invalid();
      bits = (bits << 5) | v;
      n += 5;
      if (n >= 8) {
        n -= 8;
        data.write(bits >>> n);
      }
    }
    if (n >= 5 || (bits & ((1 << n) - 1)) != 0) throw invalid();
    return data.toByteArray();
  }

  private static String hex(byte[] bytes, int start, int count) {
    char[] digits = "0123456789abcdef".toCharArray();
    char[] out = new char[count * 2];
    for (int i = 0; i < count; i++) {
      int b = bytes[start + i] & 255;
      out[2 * i] = digits[b >>> 4];
      out[2 * i + 1] = digits[b & 15];
    }
    return new String(out);
  }

  static String expand(String code) throws IOException {
    if (!code.startsWith("SURCO3:")) return code;
    if (code.length() > 512) throw invalid();
    byte[] raw = decode(code.substring(7));
    if (raw.length < 63) throw invalid();
    int relay = raw[0] & 255;
    String tail = "|" + hex(raw, raw.length - 56, 32) + "|" + hex(raw, raw.length - 24, 24);
    if (relay == 0 && raw.length == 63) {
      String ip = InetAddress.getByAddress(Arrays.copyOfRange(raw, 1, 5)).getHostAddress();
      return "surco-pc1|https://" + ip + ":" + port(raw, 5) + tail;
    }
    if (relay == 0 || raw.length != relay + 113) throw invalid();
    return "surco-pc2|"
        + hex(raw, 1 + relay, 32)
        + "|"
        + new String(raw, 1, relay, StandardCharsets.US_ASCII)
        + "|"
        + hex(raw, 33 + relay, 24)
        + tail;
  }

  static IOException invalid() {
    return new IOException("Revisa los seis grupos de la PC o pega el código completo.");
  }

  private static int port(byte[] raw, int offset) {
    return (raw[offset] & 255) * 256 + (raw[offset + 1] & 255);
  }

  static byte[] token(String value) throws IOException {
    String s = clean(value).replace("-", "");
    if (s.length() != 24) throw invalid();
    byte[] raw = decode(s);
    try {
      if (MessageDigest.getInstance("SHA-256").digest(Arrays.copyOf(raw, 14))[0] != raw[14])
        throw invalid();
    } catch (NoSuchAlgorithmException e) {
      throw new IOException(e);
    }
    if (!InetAddress.getByAddress(Arrays.copyOf(raw, 4)).isSiteLocalAddress()
        || port(raw, 4) < 1024) throw invalid();
    return raw;
  }

  // A temporary local socket exchanges only an AES-GCM envelope and a receipt.
  // Neither the user-entered secret nor the Surco password is sent in clear.
  static String resolve(String value) throws IOException {
    String code = clean(value);
    if (invitation(code)) return expand(code);
    byte[] raw = token(code);
    InetAddress ip = InetAddress.getByAddress(Arrays.copyOf(raw, 4));
    try (Socket socket = new Socket(Proxy.NO_PROXY)) {
      socket.connect(new InetSocketAddress(ip, port(raw, 4)), 5500);
      socket.setSoTimeout(5500);
      OutputStream out = socket.getOutputStream();
      out.write(LABEL);
      DataInputStream in = new DataInputStream(socket.getInputStream());
      byte[] salt = new byte[16], iv = new byte[12];
      in.readFully(salt);
      in.readFully(iv);
      int length = in.readUnsignedShort();
      if (length < 33 || length > 544) throw invalid();
      byte[] body = new byte[length];
      in.readFully(body);
      PBEKeySpec spec = new PBEKeySpec(hex(raw, 0, 14).toCharArray(), salt, 150000, 256);
      byte[] key =
          SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded();
      spec.clearPassword();
      Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
      cipher.init(
          Cipher.DECRYPT_MODE, new SecretKeySpec(key, "AES"), new GCMParameterSpec(128, iv));
      cipher.updateAAD(LABEL);
      byte[] plain = cipher.doFinal(body);
      String result = new String(plain, 16, plain.length - 16, StandardCharsets.US_ASCII);
      if (!invitation(result)) throw invalid();
      out.write(plain, 0, 16);
      return result;
    } catch (GeneralSecurityException ex) {
      throw invalid();
    } catch (IOException e) {
      throw new IOException(
          "Comprueba que estés en el Wi-Fi de la PC y que el código siga activo. También puedes"
              + " pegar el código completo.",
          e);
    }
  }
}
