package app.surco.player;

import android.app.*;
import android.content.*;
import android.graphics.drawable.Icon;
import android.media.*;
import android.media.session.*;
import android.media.audiofx.Equalizer;
import android.os.*;
import java.util.*;

public final class Playback extends Service {
  static final String CHANNEL = "playback";
  static final int ID = 4;

  public class Link extends Binder {
    Playback get() {
      return Playback.this;
    }
  }

  final Link binder = new Link();
  private MediaPlayer player;
  private Server.Stream stream;
  private final ArrayList<Song> queue = new ArrayList<>();
  private final ArrayList<Song> originalQueue = new ArrayList<>();
  private final Random random = new Random();
  private int index;
  boolean shuffle;
  private Equalizer equalizer;
  private MediaSession session;
  private AudioManager audio;
  private AudioFocusRequest focus;
  private boolean resumeAfterFocus, wantsPlay, foreground;
  boolean ready, playing, loading;
  boolean repeat;
  String error;
  Runnable listener;

  void forget(Server removed) {
    Song now = current();
    boolean currentRemoved = now != null && now.remote() && now.server.key().equals(removed.key());
    queue.removeIf(s -> s.remote() && s.server.key().equals(removed.key()));
    originalQueue.removeIf(s -> s.remote() && s.server.key().equals(removed.key()));
    if (currentRemoved) {
      if (queue.isEmpty() || !wantsPlay) finishPlayback();
      else {
        index = Math.min(index, queue.size() - 1);
        play(new ArrayList<>(queue), index);
      }
    } else if (now != null) index = queue.indexOf(now);
  }

  Song current() {
    return index >= 0 && index < queue.size() ? queue.get(index) : null;
  }

  int position() {
    try {
      return ready ? player.getCurrentPosition() : 0;
    } catch (RuntimeException ex) {
      return 0;
    }
  }

  int length() {
    try {
      return ready ? Math.max(0, player.getDuration()) : 0;
    } catch (RuntimeException ex) {
      return 0;
    }
  }

  public IBinder onBind(Intent intent) {
    return binder;
  }

  private final BroadcastReceiver noisy =
      new BroadcastReceiver() {
        public void onReceive(Context c, Intent i) {
          if (playing || loading) pause();
        }
      };

  public void onCreate() {
    super.onCreate();
    audio = getSystemService(AudioManager.class);
    AudioAttributes attr =
        new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build();
    focus =
        new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attr)
            .setOnAudioFocusChangeListener(
                change -> {
                  if (change == AudioManager.AUDIOFOCUS_GAIN) {
                    if (resumeAfterFocus) resume();
                  } else if (playing || loading) {
                    pause();
                    resumeAfterFocus = change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT;
                  }
                })
            .build();
    getSystemService(NotificationManager.class)
        .createNotificationChannel(
            new NotificationChannel(CHANNEL, "Reproducción", NotificationManager.IMPORTANCE_LOW));
    shuffle = getSharedPreferences("prefs", MODE_PRIVATE).getBoolean("shuffle", false);
    repeat = getSharedPreferences("prefs", MODE_PRIVATE).getBoolean("repeat", false);
    session = new MediaSession(this, "Surco");
    session.setCallback(
        new MediaSession.Callback() {
          public void onPlay() {
            resume();
          }

          public void onPause() {
            pause();
          }

          public void onStop() {
            finishPlayback();
          }

          public void onSkipToNext() {
            next();
          }

          public void onSkipToPrevious() {
            previous();
          }

          public void onSeekTo(long ms) {
            seek((int) ms);
          }
        });
    if (Build.VERSION.SDK_INT >= 33)
      registerReceiver(
          noisy, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), RECEIVER_NOT_EXPORTED);
    else registerReceiver(noisy, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
  }

  public int onStartCommand(Intent i, int flags, int id) {
    String action = i == null ? null : i.getAction();
    if ("toggle".equals(action)) toggle();
    if ("next".equals(action)) next();
    if ("prev".equals(action)) previous();
    if ("stop".equals(action)) finishPlayback();
    return START_NOT_STICKY;
  }

  void play(List<Song> tracks, int at) {
    if (at < 0 || at >= tracks.size()) return;
    queue.clear();
    queue.addAll(tracks);
    originalQueue.clear();
    originalQueue.addAll(tracks);
    index = at;
    if (shuffle) {
      QueueOrder.startShuffled(queue, index, random);
      index = 0;
    }
    prepare();
  }

  void setShuffle(boolean enabled) {
    if (enabled == shuffle) return;
    shuffle = enabled;
    if (enabled) QueueOrder.shuffle(queue, index, random);
    else QueueOrder.restore(queue, index, originalQueue);
    getSharedPreferences("prefs", MODE_PRIVATE).edit().putBoolean("shuffle", shuffle).apply();
    state();
  }

  void toggleRepeat() {
    repeat = !repeat;
    getSharedPreferences("prefs", MODE_PRIVATE).edit().putBoolean("repeat", repeat).apply();
    state();
  }

  List<Song> queueSnapshot() { return new ArrayList<>(queue); }
  int queueIndex() { return index; }
  void playFromQueue(int at, Song expected) {
    if (at >= 0 && at < queue.size() && queue.get(at) == expected) {
      index = at;
      prepare();
    }
  }

  private void attachEqualizer(MediaPlayer p) {
    try {
      equalizer = new Equalizer(0, p.getAudioSessionId());
      SharedPreferences prefs = getSharedPreferences("prefs", MODE_PRIVATE);
      short[] limits = equalizer.getBandLevelRange();
      for (short b = 0; b < equalizer.getNumberOfBands(); b++) {
        int freq = equalizer.getCenterFreq(b);
        int gain = prefs.getInt("eq-" + freq, 0);
        equalizer.setBandLevel(b, (short) Math.max(limits[0], Math.min(limits[1], gain)));
      }
      equalizer.setEnabled(prefs.getBoolean("eq-enabled", false));
    } catch (RuntimeException e) {
      releaseEqualizer();
    }
  }

  private void releaseEqualizer() {
    if (equalizer != null) {
      try { equalizer.release(); } catch (RuntimeException ignored) {}
      equalizer = null;
    }
  }

  boolean eqAvailable() { return equalizer != null; }
  boolean eqEnabled() {
    try { return equalizer != null && equalizer.getEnabled(); }
    catch (RuntimeException e) { return false; }
  }
  short eqBands() { return equalizer == null ? 0 : equalizer.getNumberOfBands(); }
  short[] eqRange() { return equalizer.getBandLevelRange(); }
  int eqFrequency(short band) { return equalizer.getCenterFreq(band); }
  int eqLevel(short band) { return equalizer.getBandLevel(band); }
  boolean enableEq(boolean enabled) {
    if (equalizer == null) return false;
    try {
      if (equalizer.setEnabled(enabled) != 0) return false;
      getSharedPreferences("prefs", MODE_PRIVATE).edit().putBoolean("eq-enabled", enabled).apply();
      return true;
    } catch (RuntimeException e) { return false; }
  }
  boolean setEqLevel(short band, int frequency, int level) {
    if (equalizer == null) return false;
    try {
      if (band >= equalizer.getNumberOfBands() || equalizer.getCenterFreq(band) != frequency) return false;
      short[] limits = equalizer.getBandLevelRange();
      level = Math.max(limits[0], Math.min(limits[1], level));
      equalizer.setBandLevel(band, (short) level);
      getSharedPreferences("prefs", MODE_PRIVATE).edit().putInt("eq-" + frequency, level).apply();
      return true;
    } catch (RuntimeException e) { return false; }
  }

  void next() {
    if (!queue.isEmpty()) {
      index = (index + 1) % queue.size();
      prepare();
    }
  }

  void previous() {
    if (position() > 3000) seek(0);
    else if (!queue.isEmpty()) {
      index = (index + queue.size() - 1) % queue.size();
      prepare();
    }
  }

  void seek(int ms) {
    if (ready) {
      player.seekTo(Math.max(0, ms), MediaPlayer.SEEK_CLOSEST);
      state();
    }
  }

  void toggle() {
    if (playing || loading && wantsPlay) pause();
    else resume();
  }

  void pause() {
    wantsPlay = false;
    resumeAfterFocus = false;
    if (playing && ready) player.pause();
    playing = false;
    state();
  }

  void resume() {
    if (current() == null) return;
    wantsPlay = true;
    resumeAfterFocus = false;
    if (loading) {
      state();
      return;
    }
    if (!ready) {
      prepare();
      return;
    }
    if (!foreground) promote();
    if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
      fail("Otra aplicación está usando el audio.");
      return;
    }
    try {
      player.start();
      playing = true;
      state();
    } catch (RuntimeException e) {
      fail("No se pudo iniciar la canción.");
    }
  }

  private void promote() {
    startForegroundService(new Intent(this, Playback.class));
    startForeground(ID, notification());
    foreground = true;
  }

  private void prepare() {
    releasePlayer();
    error = null;
    Song song = current();
    if (song == null) return;
    wantsPlay = true;
    loading = true;
    session.setActive(true);
    session.setMetadata(
        new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, song.title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, song.artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, song.album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, song.duration)
            .build());
    if (!foreground) promote();
    state();
    try {
      MediaPlayer p = new MediaPlayer();
      player = p;
      p.setWakeMode(this, PowerManager.PARTIAL_WAKE_LOCK);
      p.setAudioAttributes(focus.getAudioAttributes());
      p.setOnPreparedListener(
          mp -> {
            if (mp != player) return;
            loading = false;
            ready = true;
            attachEqualizer(mp);
            if (wantsPlay) resume();
            else state();
          });
      p.setOnCompletionListener(
          mp -> {
            if (mp != player) return;
            if (repeat) {
              seek(0);
              resume();
            } else if (index + 1 < queue.size()) next();
            else {
              playing = false;
              wantsPlay = false;
              seek(0);
              state();
              audio.abandonAudioFocusRequest(focus);
            }
          });
      p.setOnErrorListener(
          (mp, what, extra) -> {
            if (mp == player)
              fail(
                  song.remote()
                      ? "No se pudo escuchar la pista. Comprueba la conexión con el servidor."
                      : "No se pudo abrir el audio. Comprueba el archivo o el formato.");
            return true;
          });
      if (Library.saved(this, song)) {
        p.setDataSource(Library.audio(this, song.id).getAbsolutePath());
      } else if (song.remote()) {
        stream = new Server.Stream(song);
        p.setDataSource(stream);
      } else p.setDataSource(this, song.uri);
      p.prepareAsync();
    } catch (Exception ex) {
      fail("No se pudo abrir la pista. Comprueba los permisos y la conexión.");
    }
  }

  private void fail(String reason) {
    releasePlayer();
    error = reason;
    audio.abandonAudioFocusRequest(focus);
    state();
    if (foreground) {
      stopForeground(STOP_FOREGROUND_REMOVE);
      foreground = false;
      stopSelf();
    }
  }

  private void releasePlayer() {
    playing = false;
    ready = false;
    loading = false;
    wantsPlay = false;
    resumeAfterFocus = false;
    releaseEqualizer();
    MediaPlayer old = player;
    player = null;
    if (old != null) old.release();
    if (stream != null) {
      stream.close();
      stream = null;
    }
  }

  void finishPlayback() {
    releasePlayer();
    queue.clear();
    originalQueue.clear();
    index = 0;
    audio.abandonAudioFocusRequest(focus);
    session.setActive(false);
    stopForeground(STOP_FOREGROUND_REMOVE);
    foreground = false;
    stopSelf();
    state();
  }

  private Notification.Action action(int icon, String text, String op, int code) {
    PendingIntent intent =
        PendingIntent.getService(
            this,
            code,
            new Intent(this, Playback.class).setAction(op),
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    return new Notification.Action.Builder(Icon.createWithResource(this, icon), text, intent)
        .build();
  }

  private Notification notification() {
    Song song = current();
    PendingIntent home =
        PendingIntent.getActivity(
            this,
            0,
            new Intent(this, Home.class),
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    return new Notification.Builder(this, CHANNEL)
        .setContentTitle(song == null ? "Surco" : song.title)
        .setContentText(song == null ? "" : song.artist)
        .setSmallIcon(R.drawable.note)
        .setContentIntent(home)
        .setOngoing(playing)
        .setOnlyAlertOnce(true)
        .setStyle(
            new Notification.MediaStyle()
                .setMediaSession(session.getSessionToken())
                .setShowActionsInCompactView(0, 1, 2))
        .addAction(action(android.R.drawable.ic_media_previous, "Anterior", "prev", 1))
        .addAction(
            action(
                playing ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play,
                playing ? "Pausar" : "Reproducir",
                "toggle",
                2))
        .addAction(action(android.R.drawable.ic_media_next, "Siguiente", "next", 3))
        .addAction(action(android.R.drawable.ic_menu_close_clear_cancel, "Detener", "stop", 4))
        .build();
  }

  private void state() {
    long actions =
        PlaybackState.ACTION_PLAY_PAUSE
            | PlaybackState.ACTION_SKIP_TO_NEXT
            | PlaybackState.ACTION_SKIP_TO_PREVIOUS
            | PlaybackState.ACTION_PLAY
            | PlaybackState.ACTION_PAUSE
            | PlaybackState.ACTION_STOP
            | PlaybackState.ACTION_SEEK_TO;
    int status =
        loading
            ? PlaybackState.STATE_BUFFERING
            : playing
                ? PlaybackState.STATE_PLAYING
                : ready ? PlaybackState.STATE_PAUSED : PlaybackState.STATE_STOPPED;
    session.setPlaybackState(
        new PlaybackState.Builder()
            .setActions(actions)
            .setState(status, position(), playing ? 1f : 0f)
            .build());
    if (foreground) getSystemService(NotificationManager.class).notify(ID, notification());
    if (listener != null) listener.run();
  }

  public void onDestroy() {
    listener = null;
    releasePlayer();
    audio.abandonAudioFocusRequest(focus);
    session.release();
    unregisterReceiver(noisy);
    super.onDestroy();
  }
}
