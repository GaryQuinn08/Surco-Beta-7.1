package app.surco.player;

import android.content.*;
import android.database.Cursor;
import android.graphics.*;
import android.media.MediaMetadataRetriever;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import android.util.LruCache;
import android.widget.ImageView;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import javax.net.ssl.HttpsURLConnection;
import org.json.*;

final class Library {
  static final ExecutorService work = Executors.newFixedThreadPool(3);
  static final ThreadPoolExecutor art =
      new ThreadPoolExecutor(
          2,
          2,
          15,
          TimeUnit.SECONDS,
          new LinkedBlockingQueue<>(40),
          new ThreadPoolExecutor.DiscardOldestPolicy());
  static final Set<String> busy = ConcurrentHashMap.newKeySet();
  static final LruCache<String, Bitmap> cache =
      new LruCache<String, Bitmap>(16 * 1024 * 1024) {
        protected int sizeOf(String k, Bitmap b) {
          return b.getByteCount();
        }
      };

  static ArrayList<Song> device(Context c) {
    ArrayList<Song> songs = new ArrayList<>();
    Uri collection = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI;
    String folderColumn = Build.VERSION.SDK_INT >= 29 ? "relative_path" : "_data";
    String[] fields = {"_id", "title", "artist", "album", "duration", "_size", folderColumn};
    try (Cursor cur =
        c.getContentResolver()
            .query(
                collection,
                fields,
                "is_music != 0 AND _size > 0",
                null,
                "title COLLATE NOCASE ASC")) {
      if (cur != null)
        while (cur.moveToNext()) {
          long id = cur.getLong(0);
          Song song = new Song(
                  "phone" + id,
                  cur.getString(1),
                  cur.getString(2),
                  cur.getString(3),
                  cur.getLong(4),
                  cur.getLong(5),
                  ContentUris.withAppendedId(collection, id),
                  null);
          String folder = cur.getString(6);
          if (folder != null && Build.VERSION.SDK_INT < 29)
            folder = new File(folder).getParent();
          song.folder = folder == null ? "" : folder;
          songs.add(song);
        }
    }
    return songs;
  }

  static File dir(Context c) {
    return new File(c.getFilesDir(), "offline");
  }

  static File audio(Context c, String id) {
    return new File(dir(c), id + ".audio");
  }

  static File info(Context c, String id) {
    return new File(dir(c), id + ".json");
  }

  static boolean saved(Context c, Song s) {
    return s.remote() && info(c, s.id).isFile() && audio(c, s.id).length() == s.size;
  }

  static ArrayList<Song> downloads(Context c) {
    ArrayList<Song> songs = new ArrayList<>();
    File[] files = dir(c).listFiles();
    if (files != null)
      for (File f : files)
        if (f.getName().matches("[0-9a-f]{64}\\.json")) {
          try {
            JSONObject obj =
                new JSONObject(new String(java.nio.file.Files.readAllBytes(f.toPath()), "UTF-8"));
            String id = obj.getString("id");
            if (!f.getName().equals(id + ".json")) continue;
            File a = audio(c, id);
            if (a.isFile() && a.length() == obj.getLong("bytes"))
              songs.add(Song.from(obj, null, a));
          } catch (Exception ignored) {
          }
        }
    Collections.sort(songs, (a, b) -> a.title.compareToIgnoreCase(b.title));
    return songs;
  }

  static void download(Context c, Song s) throws Exception {
    File root = dir(c);
    if (!root.isDirectory() && !root.mkdirs())
      throw new IOException("No se pudo crear la carpeta de descargas.");
    if (root.getUsableSpace() < s.size + 1024 * 1024)
      throw new IOException("Espacio insuficiente.");
    File tmp = new File(root, s.id + ".part"), meta = new File(root, s.id + ".tmp");
    try {
      // A dropped mobile connection can resume once. A retry must identify
      // the exact remaining range before we append anything to the partial file.
      for (int attempt = 0; ; attempt++) {
        long offset = attempt == 0 ? 0 : tmp.length();
        HttpsURLConnection con = null;
        try {
          con = s.server.open("/audio/" + s.remoteId);
          if (offset > 0) con.setRequestProperty("Range", "bytes=" + offset + "-");
          Server.check(con);
          if (offset > 0
              && (con.getResponseCode() != 206
                  || !("bytes " + offset + "-" + (s.size - 1) + "/" + s.size)
                      .equals(con.getHeaderField("Content-Range"))))
            throw new IOException("La canción cambió. Actualiza la biblioteca.");
          try (InputStream input = con.getInputStream();
              FileOutputStream out = new FileOutputStream(tmp, offset > 0)) {
            byte[] data = new byte[65536];
            long length = offset;
            for (int n; (n = input.read(data)) != -1; ) {
              length += n;
              if (length > s.size) throw new IOException("La canción cambió en el servidor.");
              out.write(data, 0, n);
            }
            if (length != s.size) throw new EOFException("Descarga incompleta.");
          }
          break;
        } catch (IOException ex) {
          if (attempt != 0
              || !s.server.outside()
              || tmp.length() >= s.size
              || !(ex instanceof java.net.SocketException
                  || ex instanceof java.net.SocketTimeoutException
                  || ex instanceof EOFException
                  || ex instanceof javax.net.ssl.SSLException)) throw ex;
          Thread.sleep(850);
        } finally {
          if (con != null) con.disconnect();
        }
      }
      try (FileOutputStream out = new FileOutputStream(meta)) {
        out.write(s.metadata().toString().getBytes("UTF-8"));
      }
      if (!tmp.renameTo(audio(c, s.id)) || !meta.renameTo(info(c, s.id)))
        throw new IOException("No se pudo guardar la canción.");
    } finally {
      tmp.delete();
      meta.delete();
    }
  }

  static void cover(ImageView view, Song song, boolean large) {
    Context context = view.getContext().getApplicationContext();
    int dim = large ? 900 : 200;
    String key = (song.remote() ? song.server.base : "") + song.id + "-" + dim;
    view.setTag(key);
    Bitmap cached = cache.get(key);
    if (cached != null) {
      view.setImageBitmap(cached);
      return;
    }
    view.setImageResource(R.drawable.icon);
    art.execute(
        () -> {
          if (!key.equals(view.getTag())) return;
          try {
            byte[] data;
            if (song.remote())
              data = song.server.get("/cover/" + song.remoteId, 8 * 1024 * 1024, false);
            else {
              MediaMetadataRetriever reader = new MediaMetadataRetriever();
              try {
                reader.setDataSource(context, song.uri);
                data = reader.getEmbeddedPicture();
              } finally {
                reader.release();
              }
            }
            if (data == null || data.length > 10 * 1024 * 1024) return;
            BitmapFactory.Options opts = new BitmapFactory.Options();
            opts.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(data, 0, data.length, opts);
            if (opts.outWidth <= 0
                || opts.outHeight <= 0
                || opts.outWidth > 12000
                || opts.outHeight > 12000) return;
            opts.inSampleSize = 1;
            while (Math.max(opts.outWidth, opts.outHeight) / opts.inSampleSize > dim * 1.4)
              opts.inSampleSize *= 2;
            opts.inJustDecodeBounds = false;
            Bitmap bitmap = BitmapFactory.decodeByteArray(data, 0, data.length, opts);
            if (bitmap == null) return;
            cache.put(key, bitmap);
            view.post(
                () -> {
                  if (key.equals(view.getTag())) view.setImageBitmap(bitmap);
                });
          } catch (Exception ignored) {
          }
        });
  }
}
