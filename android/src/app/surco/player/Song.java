package app.surco.player;

import android.net.Uri;
import java.io.File;
import org.json.JSONObject;

final class Song {
  final String id, remoteId, title, artist, album;
  final long duration, size;
  final Uri uri;
  final Server server;
  String folder = ""; // Indexed device folder; remote and offline tracks stay unrestricted.

  Song(
      String id,
      String title,
      String artist,
      String album,
      long duration,
      long size,
      Uri uri,
      Server server) {
    this.remoteId = id;
    this.id = server == null ? id : server.localId(id);
    this.title = title == null || title.trim().isEmpty() ? "Sin título" : title;
    this.artist = artist == null || artist.equals("<unknown>") ? "Artista desconocido" : artist;
    this.album = album == null || album.equals("<unknown>") ? "Sin álbum" : album;
    this.duration = duration;
    this.size = size;
    this.uri = uri;
    this.server = server;
  }

  static Song from(JSONObject j, Server server, File file) throws Exception {
    return new Song(
        j.getString("id"),
        j.getString("title"),
        j.optString("artist", ""),
        j.optString("album", ""),
        j.getLong("seconds") * 1000L,
        j.getLong("bytes"),
        file == null ? null : Uri.fromFile(file),
        server);
  }

  JSONObject metadata() throws Exception {
    return new JSONObject()
        .put("id", id)
        .put("title", title)
        .put("artist", artist)
        .put("album", album)
        .put("seconds", duration / 1000L)
        .put("bytes", size);
  }

  String label() {
    return ((remote() ? server.name + " " : "") + title + " " + artist + " " + album)
        .replace('\r', ' ')
        .replace('\n', ' ');
  }

  boolean remote() {
    return server != null;
  }

  boolean downloaded() {
    return uri != null && "file".equals(uri.getScheme());
  }
}
