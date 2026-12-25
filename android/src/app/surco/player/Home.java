package app.surco.player;

import android.Manifest;
import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.*;
import android.text.*;
import android.view.*;
import android.view.inputmethod.EditorInfo;
import android.widget.*;
import java.io.*;
import java.util.*;

public final class Home extends Activity {
  static final int BG = 0xff111118,
      PANEL = 0xff201e2c,
      PURPLE = 0xff433058,
      LIGHT = 0xffd3b1ff,
      WHITE = 0xfffaf7ff,
      MUTED = 0xffb5afc3;
  final Handler ui = new Handler(Looper.getMainLooper());
  final ArrayList<Song> all = new ArrayList<>(), shown = new ArrayList<>();
  final TextView[] tabs = new TextView[4];
  final String[] tabNames = {"Teléfono", "Servidores", "Descargas", "Todo"};
  int tab, revision, viewRevision;
  boolean favorites, bound, dragging, busy;
  final Set<String> likes = new HashSet<>();
  ArrayList<Server> servers;
  final Map<String, String> status = new HashMap<>();
  int pending, ready;
  Playback service;
  LinearLayout root, empty, mini, sources;
  EditText search;
  TextView title,
      count,
      info,
      miniTitle,
      miniArtist,
      detailTitle,
      detailArtist,
      elapsed,
      total,
      detailLabel;
  ImageView miniImage, detailImage;
  SeekBar seek;
  ProgressBar line;
  ListView list;
  Rows adapter;
  Glyph miniPlay, detailPlay, refresh, heart, detailHeart, playAll, repeat, shuffle;
  Dialog detail;
  TextView folderChoice;
  String deviceFolder = "";
  Song last, detailSong;

  int dp(float n) {
    return Math.round(n * getResources().getDisplayMetrics().density);
  }

  LinearLayout box(boolean vertical) {
    LinearLayout v = new LinearLayout(this);
    v.setOrientation(vertical ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
    v.setGravity(vertical ? Gravity.START : Gravity.CENTER_VERTICAL);
    return v;
  }

  LinearLayout.LayoutParams lp(int w, int h) {
    return new LinearLayout.LayoutParams(w < 0 ? w : dp(w), h < 0 ? h : dp(h));
  }

  LinearLayout.LayoutParams flex() {
    return new LinearLayout.LayoutParams(0, -2, 1);
  }

  void margin(View v, int x, int y) {
    v.setPadding(dp(x), dp(y), dp(x), dp(y));
  }

  GradientDrawable rounded(int color, int radius) {
    GradientDrawable d = new GradientDrawable();
    d.setCornerRadius(dp(radius));
    d.setColor(color);
    return d;
  }

  GradientDrawable background() {
    return new GradientDrawable(
        GradientDrawable.Orientation.TOP_BOTTOM, new int[] {0xff2a203d, 0xff181622, BG, BG});
  }

  TextView label(String s, int size, int color, boolean bold) {
    TextView v = new TextView(this);
    v.setText(s);
    v.setTextColor(color);
    v.setTextSize(size);
    v.setTypeface(Typeface.create("sans-serif", bold ? Typeface.BOLD : Typeface.NORMAL));
    v.setIncludeFontPadding(false);
    return v;
  }

  void single(TextView v) {
    v.setSingleLine();
    v.setEllipsize(TextUtils.TruncateAt.END);
  }

  TextView chip(String s, boolean primary, View.OnClickListener action) {
    TextView b = label(s, 14, primary ? BG : WHITE, true);
    b.setGravity(Gravity.CENTER);
    b.setBackground(rounded(primary ? LIGHT : PURPLE, 24));
    margin(b, 18, 12);
    b.setOnClickListener(action);
    return b;
  }

  ImageView art(int radius) {
    ImageView v = new ImageView(this);
    v.setBackground(rounded(PURPLE, radius));
    v.setClipToOutline(true);
    v.setImageResource(R.drawable.icon);
    v.setScaleType(ImageView.ScaleType.CENTER_CROP);
    return v;
  }

  View gap(int n) {
    View v = new View(this);
    v.setLayoutParams(lp(n, n));
    return v;
  }

  void toast(String s) {
    Toast.makeText(this, s, Toast.LENGTH_LONG).show();
  }

  String clock(long ms) {
    long n = Math.max(0, ms / 1000);
    return String.format(Locale.ROOT, "%d:%02d", n / 60, n % 60);
  }

  Glyph glyph(String type, String name, View.OnClickListener action) {
    Glyph g = new Glyph(type);
    g.setContentDescription(name);
    if (action != null) g.setOnClickListener(action);
    return g;
  }

  class Glyph extends View {
    String type;
    int color = WHITE;

    Glyph(String type) {
      super(Home.this);
      this.type = type;
      setFocusable(true);
    }

    void set(String kind, int tint) {
      type = kind;
      color = tint;
      invalidate();
    }

    protected void onDraw(Canvas c) {
      super.onDraw(c);
      float edge = Math.min(getWidth(), getHeight()) * .55f;
      c.save();
      c.translate(getWidth() / 2f - edge / 2, getHeight() / 2f - edge / 2);
      c.scale(edge / 24f, edge / 24f);
      Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
      p.setColor(color);
      p.setStrokeCap(Paint.Cap.ROUND);
      p.setStrokeJoin(Paint.Join.ROUND);
      p.setStrokeWidth(1.9f);
      p.setStyle(Paint.Style.STROKE);
      Path path = new Path();
      switch (type) {
        case "prev":
          c.rotate(180, 12, 12);
        case "next":
          c.drawLine(18, 5, 18, 19, p);
          path.moveTo(5, 5);
          path.lineTo(15, 12);
          path.lineTo(5, 19);
          path.close();
          p.setStyle(Paint.Style.FILL);
          c.drawPath(path, p);
          break;
        case "pause":
          p.setStrokeWidth(4);
          c.drawLine(8, 5, 8, 19, p);
          c.drawLine(16, 5, 16, 19, p);
          break;
        case "play":
        case "start":
          path.moveTo(6, 4);
          path.lineTo(20, 12);
          path.lineTo(6, 20);
          path.close();
          p.setStyle(Paint.Style.FILL);
          c.drawPath(path, p);
          break;
        case "more":
          p.setStyle(Paint.Style.FILL);
          for (int y = 5; y < 21; y += 7) c.drawCircle(12, y, 1.8f, p);
          break;
        case "search":
          c.drawCircle(10, 10, 7, p);
          c.drawLine(15, 15, 21, 21, p);
          break;
        case "refresh":
          c.drawArc(new RectF(4, 4, 20, 20), -52, 294, false, p);
          c.drawLine(18, 3, 18, 8, p);
          c.drawLine(18, 8, 13, 8, p);
          break;
        case "down":
          c.drawLine(5, 9, 12, 16, p);
          c.drawLine(12, 16, 19, 9, p);
          break;
        case "heart":
        case "liked":
          path.moveTo(12, 21);
          path.cubicTo(-8, 8, 6, -2, 12, 7);
          path.cubicTo(18, -2, 32, 8, 12, 21);
          if (type.equals("liked")) p.setStyle(Paint.Style.FILL);
          c.drawPath(path, p);
          break;
        case "shuffle":
          c.drawLine(3, 6, 7, 6, p);
          c.drawLine(7, 6, 17, 18, p);
          c.drawLine(17, 18, 21, 18, p);
          c.drawLine(18, 15, 21, 18, p);
          c.drawLine(18, 21, 21, 18, p);
          c.drawLine(3, 18, 7, 18, p);
          c.drawLine(7, 18, 10, 14, p);
          c.drawLine(14, 10, 17, 6, p);
          c.drawLine(17, 6, 21, 6, p);
          c.drawLine(18, 3, 21, 6, p);
          c.drawLine(18, 9, 21, 6, p);
          break;
        case "repeat":
          c.drawRoundRect(new RectF(3, 6, 21, 18), 5, 5, p);
          c.drawLine(13, 3, 16, 6, p);
          c.drawLine(13, 9, 16, 6, p);
          c.drawLine(11, 15, 8, 18, p);
          c.drawLine(11, 21, 8, 18, p);
          break;
        case "download":
          c.drawLine(12, 3, 12, 16, p);
          c.drawLine(6, 10, 12, 16, p);
          c.drawLine(18, 10, 12, 16, p);
          c.drawLine(4, 21, 20, 21, p);
          break;
        case "check":
          c.drawLine(3, 12, 9, 18, p);
          c.drawLine(9, 18, 21, 5, p);
          break;
        case "x":
          c.drawLine(6, 6, 18, 18, p);
          c.drawLine(6, 18, 18, 6, p);
          break;
      }
      c.restore();
    }
  }

  final ServiceConnection connection =
      new ServiceConnection() {
        public void onServiceConnected(ComponentName name, IBinder b) {
          service = ((Playback.Link) b).get();
          service.listener = () -> syncPlayer();
          syncPlayer();
        }

        public void onServiceDisconnected(ComponentName name) {
          service = null;
          mini.setVisibility(View.GONE);
        }
      };

  void insets(View v) {
    v.setOnApplyWindowInsetsListener(
        (view, i) -> {
          view.setPadding(
              i.getSystemWindowInsetLeft(),
              i.getSystemWindowInsetTop(),
              i.getSystemWindowInsetRight(),
              i.getSystemWindowInsetBottom());
          return i;
        });
    if (Build.VERSION.SDK_INT < 35) v.setOnApplyWindowInsetsListener(null);
  }

  @Override
  public void onCreate(Bundle state) {
    super.onCreate(state);
    servers = Server.saved(this);
    deviceFolder = getSharedPreferences("prefs", 0).getString("device-folder", "");
    likes.addAll(getSharedPreferences("prefs", 0).getStringSet("likes", Collections.emptySet()));
    root = box(true);
    root.setBackground(background());
    insets(root);
    LinearLayout bar = box(false);
    margin(bar, 17, 6);
    bar.addView(art(12), lp(37, 37));
    bar.addView(gap(9));
    TextView brandTitle = label("Surco Beta", 22, WHITE, true);
    brandTitle.setContentDescription("Surco Beta 7.1.1 · Abrir guía");
    brandTitle.setOnClickListener(v -> betaGuide());
    bar.addView(brandTitle, flex());
    heart =
        glyph(
            "heart",
            "Ver favoritas",
            v -> {
              favorites = !favorites;
              filter();
            });
    refresh = glyph("refresh", "Actualizar biblioteca", v -> load(true));
    bar.addView(heart, lp(44, 44));
    bar.addView(refresh, lp(44, 44));
    root.addView(bar, lp(-1, 58));
    sources = box(false);
    margin(sources, 16, 3);
    for (int i : new int[] {3, 0, 1, 2}) {
      final int t = i;
      TextView v = tabs[i] = label(tabNames[i], 13, WHITE, true);
      single(v);
      v.setGravity(Gravity.CENTER);
      v.setOnClickListener(a -> choose(t));
      sources.addView(
          v, new LinearLayout.LayoutParams(0, dp(39), i == 3 ? 0.70f : i == 1 ? 1.22f : 1.08f));
    }
    root.addView(sources, lp(-1, 49));
    LinearLayout searchBox = box(false);
    searchBox.setBackground(rounded(0xff15131f, 25));
    margin(searchBox, 6, 0);
    Glyph mag = glyph("search", "Buscar", null);
    mag.color = MUTED;
    searchBox.addView(mag, lp(38, 38));
    search = new EditText(this);
    search.setBackground(null);
    search.setTextSize(15);
    search.setTextColor(WHITE);
    search.setHintTextColor(MUTED);
    search.setHint("Canción, artista o álbum");
    search.setSingleLine();
    search.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
    search.setPadding(0, 0, 0, 0);
    searchBox.addView(search, flex());
    Glyph clear = glyph("x", "Borrar búsqueda", v -> search.setText(""));
    clear.color = MUTED;
    clear.setVisibility(View.GONE);
    searchBox.addView(clear, lp(38, 38));
    search.addTextChangedListener(
        new TextWatcher() {
          public void beforeTextChanged(CharSequence s, int a, int b, int c) {}

          public void onTextChanged(CharSequence s, int a, int b, int c) {
            clear.setVisibility(s.length() > 0 ? View.VISIBLE : View.GONE);
            filter();
          }

          public void afterTextChanged(Editable s) {}
        });
    LinearLayout.LayoutParams q = lp(-1, 44);
    q.setMargins(dp(18), dp(13), dp(18), dp(7));
    root.addView(searchBox, q);
    LinearLayout head = box(false);
    margin(head, 20, 4);
    LinearLayout titles = box(true);
    title = label("Tu música", 25, WHITE, true);
    single(title);
    titles.addView(title);
    titles.addView(gap(4));
    count = label("", 13, MUTED, false);
    single(count);
    titles.addView(count);
    head.addView(titles, flex());
    playAll = glyph("play", "Reproducir lista", v -> start(0));
    playAll.color = BG;
    playAll.setBackground(rounded(LIGHT, 28));
    head.addView(playAll, lp(45, 45));
    root.addView(head, lp(-1, 76));
    info = label("", 13, LIGHT, true);
    margin(info, 20, 5);
    info.setOnClickListener(v -> serverOptions());
    root.addView(info, lp(-1, -2));
    folderChoice = label("", 13, LIGHT, true);
    margin(folderChoice, 20, 8);
    folderChoice.setOnClickListener(v -> chooseDeviceFolder());
    root.addView(folderChoice, lp(-1, -2));
    FrameLayout body = new FrameLayout(this);
    list = new ListView(this);
    list.setDivider(null);
    list.setVerticalScrollBarEnabled(false);
    list.setPadding(0, 0, 0, dp(8));
    list.setClipToPadding(false);
    adapter = new Rows();
    list.setAdapter(adapter);
    list.setOnItemClickListener((p, v, i, id) -> start(i));
    list.setOnItemLongClickListener(
        (p, v, i, id) -> {
          options(shown.get(i));
          return true;
        });
    body.addView(list, new FrameLayout.LayoutParams(-1, -1));
    ScrollView scroll = new ScrollView(this);
    empty = box(true);
    empty.setGravity(Gravity.CENTER_HORIZONTAL);
    margin(empty, 22, 16);
    scroll.addView(empty);
    body.addView(scroll, new FrameLayout.LayoutParams(-1, -1));
    list.setEmptyView(scroll);
    root.addView(body, new LinearLayout.LayoutParams(-1, 0, 1));
    mini = box(true);
    mini.setBackground(rounded(0xff352844, 16));
    mini.setVisibility(View.GONE);
    LinearLayout strip = box(false);
    margin(strip, 10, 7);
    miniImage = art(7);
    strip.addView(miniImage, lp(46, 46));
    strip.addView(gap(11));
    LinearLayout now = box(true);
    miniTitle = label("", 15, WHITE, true);
    single(miniTitle);
    miniArtist = label("", 13, MUTED, false);
    single(miniArtist);
    now.addView(miniTitle);
    now.addView(gap(4));
    now.addView(miniArtist);
    strip.addView(now, flex());
    miniPlay = glyph("play", "Reproducir o pausar", v -> service.toggle());
    strip.addView(miniPlay, lp(44, 44));
    strip.addView(glyph("next", "Siguiente", v -> service.next()), lp(43, 43));
    mini.addView(strip, lp(-1, 63));
    line = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
    line.setMax(1000);
    LinearLayout.LayoutParams lineSize = lp(-1, 5);
    lineSize.setMargins(dp(10), 0, dp(10), dp(4));
    mini.addView(line, lineSize);
    mini.setOnClickListener(v -> details());
    LinearLayout.LayoutParams m = lp(-1, -2);
    m.setMargins(dp(10), 0, dp(10), dp(10));
    root.addView(mini, m);
    setContentView(root);
    if (!getSharedPreferences("prefs",0).getBoolean("beta71-guide",false)) root.post(() -> betaGuide());
    bound = bindService(new Intent(this, Playback.class), connection, BIND_AUTO_CREATE);
    choose(state == null ? getSharedPreferences("prefs", 0).getInt("tab", 3) : state.getInt("tab"));
  }

  protected void onSaveInstanceState(Bundle b) {
    super.onSaveInstanceState(b);
    b.putInt("tab", tab);
  }

  protected void onStart() {
    super.onStart();
    ui.post(tick);
  }

  private boolean permissionBefore;

  protected void onPause() {
    permissionBefore = checkSelfPermission(musicPermission()) == PackageManager.PERMISSION_GRANTED;
    super.onPause();
  }

  protected void onResume() {
    super.onResume();
    if ((tab == 0 || tab == 3)
        && !busy
        && permissionBefore
            != (checkSelfPermission(musicPermission()) == PackageManager.PERMISSION_GRANTED))
      load(false);
    if (tab == 2 && !busy) load(false);
  }

  protected void onStop() {
    ui.removeCallbacks(tick);
    super.onStop();
  }

  protected void onDestroy() {
    revision++;
    viewRevision++;
    if (service != null) service.listener = null;
    if (bound) unbindService(connection);
    if (detail != null) detail.dismiss();
    super.onDestroy();
  }

  private String musicPermission() {
    return Build.VERSION.SDK_INT >= 33
        ? Manifest.permission.READ_MEDIA_AUDIO
        : Manifest.permission.READ_EXTERNAL_STORAGE;
  }

  void choose(int t) {
    choose(t, null, null);
  }

  void choose(int t, Server connected, ArrayList<Song> catalog) {
    tab = t;
    favorites = false;
    getSharedPreferences("prefs", 0).edit().putInt("tab", tab).apply();
    for (int i = 0; i < tabs.length; i++) {
      tabs[i].setTextColor(i == tab ? LIGHT : MUTED);
      tabs[i].setBackground(i == tab ? rounded(PURPLE, 22) : null);
    }
    search.setText("");
    search.clearFocus();
    load(false, connected, catalog);
  }

  String problem = "";

  void load(boolean refreshServer) {
    load(refreshServer, null, null);
  }

  void load(boolean refreshServer, Server connected, ArrayList<Song> catalog) {
    int id = ++revision;
    busy = false;
    problem = "";
    all.clear();
    list.setSelection(0);
    if (tab == 0 && checkSelfPermission(musicPermission()) != PackageManager.PERMISSION_GRANTED
        || tab == 1 && servers.isEmpty()) {
      filter();
      return;
    }
    busy = true;
    int source = tab;
    status.clear();
    ready = 0;
    boolean device = checkSelfPermission(musicPermission()) == PackageManager.PERMISSION_GRANTED;
    pending =
        source == 3 ? servers.size() + 1 + (device ? 1 : 0) : source == 1 ? servers.size() : 1;
    filter();
    if (source == 1 || source == 3) {
      if (source == 3) {
        if (device) fetch(id, 0, null, false);
        fetch(id, 2, null, false);
      }
      for (Server endpoint : servers) {
        if (endpoint == connected) finishLoad(id, connected, catalog, "");
        else fetch(id, 1, endpoint, refreshServer);
      }
    } else fetch(id, source, null, false);
  }

  void fetch(int id, int source, Server endpoint, boolean refreshServer) {
    Library.work.execute(
        () -> {
          try {
            ArrayList<Song> result =
                source == 0
                    ? Library.device(this)
                    : source == 1 ? endpoint.library(refreshServer) : Library.downloads(this);
            runOnUiThread(() -> finishLoad(id, endpoint, result, ""));
          } catch (Exception e) {
            String message = source == 1 ? Server.error(e) : "No se pudo leer la música.";
            runOnUiThread(() -> finishLoad(id, endpoint, null, message));
          }
        });
  }

  void finishLoad(int id, Server endpoint, ArrayList<Song> result, String error) {
    if (id != revision || isDestroyed()) return;
    pending--;
    if (endpoint != null)
      status.put(endpoint.name, result == null ? "sin conexión" : Integer.toString(result.size()));
    if (result != null) {
      ready++;
      if (tab == 3) {
        // Prefer the online entry for its source and permissions. Playback uses a saved file first.
        Map<String, Song> merged = new LinkedHashMap<>();
        for (Song s : all) merged.put(s.id, s);
        for (Song s : result) if (!s.downloaded() || !merged.containsKey(s.id)) merged.put(s.id, s);
        all.clear();
        all.addAll(merged.values());
      } else all.addAll(result);
      if (tab == 3 || servers.size() > 1 && endpoint != null)
        all.sort(
            Comparator.comparing((Song s) -> s.title, String.CASE_INSENSITIVE_ORDER)
                .thenComparing(s -> s.remote() ? s.server.name : ""));
    }
    busy = pending > 0 && all.isEmpty();
    problem = pending == 0 && ready == 0 ? error : "";
    filter();
  }

  void filter() {
    if (adapter == null) return;
    int id = ++viewRevision;
    title.setText(
        favorites
            ? "Favoritas"
            : tab == 0
                ? "Tu música"
                : tab == 1 ? "Mis servidores" : tab == 3 ? "Tu biblioteca" : "Sin conexión");
    heart.set(favorites ? "liked" : "heart", favorites ? LIGHT : WHITE);
    info.setVisibility(tab == 3 || tab == 1 && !servers.isEmpty() ? View.VISIBLE : View.GONE);
    if (tab == 1 || tab == 3) {
      int count = 0;
      boolean metered = false;
      for (Server item : servers) {
        String state = status.get(item.name);
        if (state != null && !state.equals("sin conexión")) count++;
        metered |= item.metered();
      }
      info.setText(
          servers.isEmpty()
              ? "+ Añadir servidor"
              : ("Servidores  "
                  + count
                  + "/"
                  + servers.size()
                  + (metered ? "   ·   Datos móviles" : "")
                  + "    + Añadir   ›"));
    }
    folderChoice.setVisibility(tab == 0 && !busy ? View.VISIBLE : View.GONE);
    folderChoice.setText(deviceFolder.isEmpty() ? "Carpetas · Toda la música ›" : "Carpeta · " + deviceFolder + " ›");
    String query = search.getText().toString().trim();
    ArrayList<Song> pool = new ArrayList<>();
    for (Song s : all) {
      boolean deviceTrack = !s.remote() && !s.downloaded();
      boolean inFolder = !deviceTrack || deviceFolder.isEmpty() || s.folder.equals(deviceFolder);
      if (inFolder && (!favorites || likes.contains(s.id))) pool.add(s);
    }
    if (query.isEmpty() || pool.isEmpty()) {
      show(pool);
      return;
    }
    Library.work.execute(
        () -> {
          StringBuilder text = new StringBuilder();
          for (Song s : pool) text.append(s.label()).append('\n');
          int[] matches = Core.filter(text.toString(), query);
          ArrayList<Song> result = new ArrayList<>();
          if (matches != null) for (int n : matches) if (n < pool.size()) result.add(pool.get(n));
          runOnUiThread(
              () -> {
                if (id == viewRevision) show(result);
              });
        });
  }

  void chooseDeviceFolder() {
    if (checkSelfPermission(musicPermission()) != PackageManager.PERMISSION_GRANTED) {
      requestPermissions(new String[] {musicPermission()}, 1);
      return;
    }
    TreeSet<String> available = new TreeSet<>();
    for (Song song : all)
      if (!song.remote() && !song.downloaded() && !song.folder.isEmpty()) available.add(song.folder);
    ArrayList<String> choices = new ArrayList<>();
    choices.add("");
    choices.addAll(available);
    String[] labels = choices.toArray(new String[0]);
    labels[0] = "Toda la música del teléfono";
    new AlertDialog.Builder(this).setTitle("Carpetas de música")
        .setSingleChoiceItems(labels, choices.indexOf(deviceFolder), (dialog, which) -> {
          deviceFolder = choices.get(which);
          getSharedPreferences("prefs", 0).edit().putString("device-folder", deviceFolder).apply();
          filter();
          dialog.dismiss();
        }).setNegativeButton("Cancelar", null).show();
  }

  void show(List<Song> songs) {
    shown.clear();
    shown.addAll(songs);
    adapter.notifyDataSetChanged();
    count.setText(
        busy ? "Cargando…" : shown.size() == 1 ? "1 canción" : shown.size() + " canciones");
    playAll.setVisibility(shown.isEmpty() ? View.GONE : View.VISIBLE);
    if (!shown.isEmpty()) return;
    empty.removeAllViews();
    if (busy) {
      empty.addView(new ProgressBar(this), lp(38, 38));
      return;
    }
    if (tab == 0 && checkSelfPermission(musicPermission()) != PackageManager.PERMISSION_GRANTED) {
      intro(
          "Música del teléfono",
          "Permite el acceso al audio para escuchar las canciones guardadas en tu dispositivo.");
      empty.addView(
          chip(
              "Buscar mi música",
              true,
              v -> requestPermissions(new String[] {musicPermission()}, 1)));
    } else if (tab == 3 && all.isEmpty()) {
      intro(
          "Tu biblioteca",
          "Añade un servidor o busca música en este teléfono. Aquí también aparecerán tus"
              + " descargas.");
      empty.addView(chip("Buscar mi música", true, v -> choose(0)));
      empty.addView(chip("Ir a Servidores", false, v -> choose(1)));
    } else if (tab == 1 && (servers.isEmpty() || !problem.isEmpty())) {
      intro(
          servers.isEmpty() ? "Vincula un servidor" : "No hay conexión",
          problem.isEmpty()
              ? "En la PC, abre Surco → Servidor. Escanea el QR de la PC o de Termux. Después"
                  + " puedes añadir más servidores."
              : problem);
      if (!servers.isEmpty()) {
        empty.addView(chip("Reintentar", true, v -> load(false)));
        empty.addView(gap(9));
      }
      connectButtons(empty);
    } else if (!problem.isEmpty()) {
      intro("Sin acceso", problem);
    } else if (!search.getText().toString().trim().isEmpty()) {
      intro("Sin resultados", "Prueba con otro título, artista o álbum.");
    } else if (favorites) {
      intro("Aún no hay favoritas", "Abre el menú de una canción para marcarla como favorita.");
    } else if (tab == 0 && !deviceFolder.isEmpty()) {
      intro("Sin canciones en esta carpeta", "Prueba otra carpeta o vuelve a mostrar toda tu música.");
      empty.addView(chip("Cambiar carpeta", true, v -> chooseDeviceFolder()));
    } else if (tab == 2) {
      intro(
          "Lleva tu música contigo",
          "En Servidores, abre el menú de una canción y elige Descargar. Podrás escucharla cuando"
              + " la PC esté apagada.");
      empty.addView(chip("Ir a Servidores", true, v -> choose(1)));
    } else
      intro(
          "Sin canciones",
          tab == 0
              ? "Añade archivos a la carpeta Música del teléfono y pulsa actualizar."
              : "Añade canciones a la carpeta del servidor y pulsa actualizar.");
  }

  void intro(String heading, String message) {
    ImageView logo = art(36);
    empty.addView(logo, lp(78, 78));
    empty.addView(gap(17));
    TextView h = label(heading, 20, WHITE, true);
    h.setGravity(Gravity.CENTER);
    empty.addView(h);
    empty.addView(gap(10));
    TextView p = label(message, 15, MUTED, false);
    p.setGravity(Gravity.CENTER);
    p.setLineSpacing(dp(3), 1);
    empty.addView(p);
    empty.addView(gap(18));
  }

  void connectButtons(LinearLayout dest) {
    dest.addView(chip("Escanear QR", servers.isEmpty(), v -> scan()));
    dest.addView(gap(9));
    dest.addView(chip("Introducir código", false, v -> manual()));
    dest.addView(gap(9));
    dest.addView(chip("Leer QR de una foto", false, v -> photo()));
  }

  void scan() {
    if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED)
      requestPermissions(new String[] {Manifest.permission.CAMERA}, 2);
    else startActivityForResult(new Intent(this, Scanner.class), 3);
  }

  public void onRequestPermissionsResult(int req, String[] p, int[] results) {
    super.onRequestPermissionsResult(req, p, results);
    if (results.length == 0) return;
    if (results[0] == PackageManager.PERMISSION_GRANTED) {
      if (req == 1) load(false);
      else if (req == 2) scan();
    } else if (req == 1) {
      new AlertDialog.Builder(this)
          .setTitle("Acceso a la música")
          .setMessage(
              "Puedes usar Servidores sin este permiso. Para leer música del teléfono, permite el"
                  + " acceso al audio en Ajustes.")
          .setPositiveButton(
              "Ajustes",
              (d, w) ->
                  startActivity(
                      new Intent(
                          android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                          android.net.Uri.parse("package:" + getPackageName()))))
          .setNegativeButton("Cerrar", null)
          .show();
    } else {
      new AlertDialog.Builder(this)
          .setTitle("Acceso a la cámara")
          .setMessage(
              "Puedes activar la cámara en Ajustes, leer una foto del QR o usar el código de la"
                  + " PC.")
          .setPositiveButton(
              "Ajustes",
              (d, w) ->
                  startActivity(
                      new Intent(
                          android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                          android.net.Uri.parse("package:" + getPackageName()))))
          .setNegativeButton("Código", (d, w) -> manual())
          .setNeutralButton("Foto", (d, w) -> photo())
          .show();
    }
  }

  void photo() {
    try {
      startActivityForResult(
          new Intent(Intent.ACTION_OPEN_DOCUMENT)
              .addCategory(Intent.CATEGORY_OPENABLE)
              .setType("image/*"),
          4);
    } catch (ActivityNotFoundException e) {
      toast("No hay un selector de imágenes. Usa Introducir código.");
    }
  }

  String readPhoto(android.net.Uri uri) throws Exception {
    BitmapFactory.Options opt = new BitmapFactory.Options();
    opt.inJustDecodeBounds = true;
    try (InputStream in = getContentResolver().openInputStream(uri)) {
      BitmapFactory.decodeStream(in, null, opt);
    }
    if (opt.outWidth <= 0 || opt.outHeight <= 0) return null;
    opt.inJustDecodeBounds = false;
    opt.inSampleSize = 1;
    while (Math.max(opt.outWidth, opt.outHeight) / opt.inSampleSize > 2240) opt.inSampleSize *= 2;
    Bitmap image;
    try (InputStream in = getContentResolver().openInputStream(uri)) {
      image = BitmapFactory.decodeStream(in, null, opt);
    }
    if (image == null) return null;
    int w = image.getWidth(), h = image.getHeight();
    int[] pixels = new int[w * h];
    image.getPixels(pixels, 0, w, 0, 0, w, h);
    image.recycle();
    return QrReader.read(new com.google.zxing.RGBLuminanceSource(w, h, pixels));
  }

  protected void onActivityResult(int req, int result, Intent data) {
    super.onActivityResult(req, result, data);
    if (req == 3 && result == Scanner.MANUAL) {
      manual();
      return;
    }
    if (req == 3 && result == Scanner.PHOTO) {
      photo();
      return;
    }
    if (result != RESULT_OK || data == null) return;
    if (req == 3) connect(data.getStringExtra("code"), "", false);
    if (req == 4 && data.getData() != null) {
      int id = ++revision;
      busy = true;
      problem = "";
      filter();
      Library.work.execute(
          () -> {
            String code;
            try {
              code = readPhoto(data.getData());
            } catch (Exception e) {
              code = null;
            }
            String value = code;
            runOnUiThread(
                () -> {
                  if (revision != id || isDestroyed()) return;
                  if (value != null) connect(value, "", false);
                  else {
                    busy = false;
                    if (!servers.isEmpty()) {
                      toast("No se pudo leer el QR.");
                      load(false);
                      return;
                    }
                    problem =
                        "No pude leer el QR de Surco. Usa una foto nítida del código completo o"
                            + " elige Introducir código.";
                    filter();
                  }
                });
          });
    }
  }

  EditText field(String hint, boolean secret) {
    EditText text = new EditText(this);
    text.setSingleLine();
    text.setHint(hint);
    text.setTextSize(15);
    text.setInputType(
        InputType.TYPE_CLASS_TEXT
            | (secret
                ? InputType.TYPE_TEXT_VARIATION_PASSWORD
                : InputType.TYPE_TEXT_VARIATION_URI));
    text.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
    text.setImeOptions(EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING | EditorInfo.IME_ACTION_DONE);
    return text;
  }

  void legacyManual() {
    LinearLayout form = box(true);
    margin(form, 22, 4);
    form.addView(
        label(
            "En la PC, pulsa «Vincular sin cámara». Con el teléfono en el mismo Wi-Fi, escribe los"
                + " seis grupos, con o sin espacios. También puedes pegar el código completo. No"
                + " necesitas otra clave.",
            14,
            MUTED,
            false));
    EditText code = field("Código del servidor", true);
    form.addView(code, lp(-1, 57));
    CheckBox show = new CheckBox(this);
    show.setText("Mostrar código");
    show.setOnCheckedChangeListener(
        (button, enabled) -> {
          code.setTransformationMethod(
              enabled ? null : android.text.method.PasswordTransformationMethod.getInstance());
          code.setSelection(code.length());
        });
    form.addView(show);
    AlertDialog dialog =
        new AlertDialog.Builder(this)
            .setTitle("Introducir código")
            .setView(form)
            .setPositiveButton("Conectar", null)
            .setNegativeButton("Cancelar", null)
            .setNeutralButton("Usuario y contraseña", (d, w) -> https())
            .create();
    dialog.show();
    dialog
        .getButton(AlertDialog.BUTTON_POSITIVE)
        .setOnClickListener(
            v -> {
              String value = Pairing.clean(code.getText().toString());
              if (!Pairing.invitation(value) && !Pairing.accountAddress(value)) {
                try {
                  Pairing.token(value);
                } catch (IOException e) {
                  code.setError(e.getMessage());
                  return;
                }
              }
              dialog.dismiss();
              connect(value, "", false);
            });
    code.setOnEditorActionListener(
        (v, a, e) -> {
          dialog.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
          return true;
        });
  }

  void manual() { accountLogin(""); }
  void https() { accountLogin(""); }

  void betaGuide() {
    new AlertDialog.Builder(this).setTitle("Surco Beta 7.1.1 · Android")
      .setMessage("Esta edición ligera reproduce música del teléfono y de tus servidores. No incluye Spotify ni YouTube Music.\n\n"
        + "1. En Teléfono pulsa Buscar mi música y permite leer audio. El permiso no es necesario para escuchar servidores.\n\n"
        + "2. En Servidores añade la dirección completa, usuario y contraseña que configuraste en la PC o Termux. Para una invitación antigua usa Código o QR.\n\n"
        + "3. Todo reúne las bibliotecas. Puedes añadir varios servidores y buscar por canción, artista o álbum.\n\n"
        + "4. En el reproductor puedes usar aleatorio, repetición, cola y ecualizador (si el equipo lo admite). En Teléfono puedes filtrar por carpeta.\n\n5. Descarga las canciones permitidas y escúchalas en Descargas sin conexión. Fuera de casa usa la dirección remota: el servidor debe seguir encendido.\n\n"
        + "Guarda bien tus credenciales; no publiques tu acceso de administrador. Las favoritas de esta app son locales. Android actúa como receptor; para servir música usa Termux.\n\n"
        + "La Beta tiene sus propios datos y no sustituye Surco estable. Vuelve a esta guía tocando Surco Beta arriba. Creador: edgar lopez.")
      .setPositiveButton("Empezar",(d,w)->getSharedPreferences("prefs",0).edit().putBoolean("beta71-guide",true).apply()).show();
  }

  void accountLogin(String initial) {
    LinearLayout form = box(true);
    margin(form,22,4);
    form.addView(label("Copia la dirección completa de acceso desde tu servidor. En la misma red puede ser HTTPS; fuera de casa usa la dirección remota. Guarda bien tus credenciales.",14,MUTED,false));
    EditText address=field("Dirección completa del servidor",false), user=field("Usuario",false), password=field("Contraseña",true);
    address.setText(initial);
    user.setInputType(InputType.TYPE_CLASS_TEXT);
    form.addView(address,lp(-1,57));form.addView(user,lp(-1,57));form.addView(password,lp(-1,57));
    AlertDialog dialog=new AlertDialog.Builder(this).setTitle("Acceder al servidor").setView(form)
      .setPositiveButton("Conectar",null).setNegativeButton("Cancelar",null)
      .setNeutralButton("Invitación o código",(d,w)->legacyManual()).create();
    dialog.show();
    dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
      String target=address.getText().toString().trim(), name=user.getText().toString().trim();
      if(target.isEmpty() || name.isEmpty() || password.length()==0){password.setError("Completa los tres campos");return;}
      char[] secret=new char[password.length()];password.getText().getChars(0,password.length(),secret,0);password.setText("");
      dialog.dismiss();toast("Conectando al servidor…");
      Library.work.execute(()->{
        try {
          String code=Pairing.account(target,name,secret);
          runOnUiThread(()->{if(!isDestroyed())connect(code,"",false);});
        } catch(Exception error){runOnUiThread(()->{if(!isDestroyed())toast("No se pudo acceder. Revisa la dirección completa y tus credenciales.");});}
      });
    });
  }

  void connect(String code, String pass, boolean https) {
    if (Pairing.accountAddress(code)) { accountLogin(code); return; }
    int id = ++revision;
    busy = true;
    problem = "";
    filter();
    Library.work.execute(
        () -> {
          try {
            Server candidate = Server.connect(this, https ? code : Pairing.resolve(code), pass);
            ArrayList<Song> catalog = candidate.library(false);
            runOnUiThread(
                () -> {
                  if (id != revision || isDestroyed()) return;
                  candidate.remember(this);
                  servers.removeIf(s -> s.key().equals(candidate.key()));
                  servers.add(candidate);
                  choose(3, candidate, catalog);
                  toast("Biblioteca conectada · " + candidate.name);
                });
          } catch (Exception e) {
            runOnUiThread(
                () -> {
                  if (id != revision || isDestroyed()) return;
                  busy = false;
                  if (servers.isEmpty() && tab == 1) {
                    problem = Server.error(e);
                    filter();
                  } else {
                    toast(Server.error(e));
                    load(false);
                  }
                });
          }
        });
  }

  void renameServer(Server item) {
    EditText name = field("Nombre del servidor", false);
    name.setInputType(InputType.TYPE_CLASS_TEXT);
    name.setFilters(new InputFilter[] {new InputFilter.LengthFilter(24)});
    name.setText(item.name);
    new AlertDialog.Builder(this)
        .setTitle("Nombre de la biblioteca")
        .setView(name)
        .setNegativeButton("Cancelar", null)
        .setPositiveButton(
            "Guardar",
            (d, w) -> {
              String value = name.getText().toString().trim();
              if (value.isEmpty()) return;
              for (Server other : servers)
                if (other != item && other.name.equalsIgnoreCase(value)) {
                  toast("Ya hay un servidor con ese nombre.");
                  return;
                }
              item.name = value;
              Server.store(this, servers);
              load(false);
            })
        .show();
  }

  void serverOptions() {
    ArrayList<String> options =
        new ArrayList<>(
            Arrays.asList(
                "Escanear otro QR",
                "Introducir código",
                "Leer QR de una foto",
                "Actualizar bibliotecas"));
    for (Server item : servers)
      options.add(item.name + "  ·  " + status.getOrDefault(item.name, "Conectando…"));

    new AlertDialog.Builder(this)
        .setTitle("Mis servidores")
        .setItems(
            options.toArray(new String[0]),
            (d, w) -> {
              if (w == 0) scan();
              else if (w == 1) manual();
              else if (w == 2) photo();
              else if (w == 3) load(true);
              else {
                Server item = servers.get(w - 4);
                new AlertDialog.Builder(this)
                    .setTitle(item.name)
                    .setItems(
                        new String[] {"Cambiar nombre", "Olvidar servidor"},
                        (dialog, action) -> {
                          if (action == 0) renameServer(item);
                          else forgetServer(item);
                        })
                    .show();
              }
            })
        .show();
  }

  void forgetServer(Server item) {
    new AlertDialog.Builder(this)
        .setTitle("¿Olvidar " + item.name + "?")
        .setMessage(
            "Conservarás las descargas. Para volver a conectarte necesitarás el código"
                + " de ese servidor.")
        .setNegativeButton("Cancelar", null)
        .setPositiveButton(
            "Olvidar",
            (dialog, which) -> {
              if (service != null) service.forget(item);
              item.forget(this);
              servers = Server.saved(this);
              if (servers.isEmpty() && item.outside()) Remote.stop();
              load(false);
            })
        .show();
  }

  void start(int i) {
    if (service == null || shown.isEmpty() || i < 0 || i >= shown.size()) return;
    service.play(shown, i);
  }

  void like(Song s) {
    if (!likes.add(s.id)) likes.remove(s.id);
    getSharedPreferences("prefs", 0).edit().putStringSet("likes", new HashSet<>(likes)).apply();
    filter();
    syncPlayer();
  }

  void options(Song s) {
    ArrayList<String> items = new ArrayList<>();
    items.add(likes.contains(s.id) ? "Quitar de favoritas" : "Añadir a favoritas");
    if (s.downloaded() || (s.remote() && (s.server.mayDownload || Library.saved(this, s))))
      items.add(
          s.downloaded() || Library.saved(this, s)
              ? "Eliminar descarga"
              : "Descargar  ·  "
                  + String.format(Locale.getDefault(), "%.1f MB", s.size / 1000000.));
    items.add("Información");
    new AlertDialog.Builder(this)
        .setTitle(s.title)
        .setItems(
            items.toArray(new String[0]),
            (d, i) -> {
              if (i == 0) like(s);
              else if (i == items.size() - 1)
                new AlertDialog.Builder(this)
                    .setTitle(s.title)
                    .setMessage(
                        s.artist
                            + "\n"
                            + s.album
                            + "\n"
                            + clock(s.duration)
                            + "  ·  "
                            + String.format(Locale.ROOT, "%.1f MB", s.size / 1000000.)
                            + "\n"
                            + (s.remote()
                                ? s.server.name
                                : s.downloaded() ? "Descargas" : "Teléfono"))
                    .setPositiveButton("Cerrar", null)
                    .show();
              else if (s.downloaded() || Library.saved(this, s)) {
                new AlertDialog.Builder(this)
                    .setTitle("Eliminar descarga")
                    .setMessage(
                        "Se eliminará la copia de Surco en este teléfono. El archivo del servidor"
                            + " se conserva.")
                    .setPositiveButton(
                        "Eliminar",
                        (a, b) -> {
                          if (Library.audio(this, s.id).delete()) {
                            Library.info(this, s.id).delete();
                            if (tab == 2 || tab == 3) load(false);
                            else adapter.notifyDataSetChanged();
                          } else toast("No se pudo eliminar la descarga.");
                        })
                    .setNegativeButton("Cancelar", null)
                    .show();
              } else download(s);
            })
        .show();
  }

  void download(Song song) {
    if (!Library.busy.add(song.id)) {
      toast("Descarga en curso.");
      return;
    }
    adapter.notifyDataSetChanged();
    toast("Descargando " + song.title);
    Context app = getApplicationContext();
    Library.work.execute(
        () -> {
          String status;
          try {
            Library.download(app, song);
            status = "Guardada en Descargas";
          } catch (Exception e) {
            status = Server.error(e);
          }
          Library.busy.remove(song.id);
          String result = status;
          runOnUiThread(
              () -> {
                Toast.makeText(app, result, Toast.LENGTH_SHORT).show();
                if (!isDestroyed()) {
                  if (tab == 2 || tab == 3) load(false);
                  else adapter.notifyDataSetChanged();
                }
              });
        });
  }

  class Holder {
    ImageView cover = art(8);
    TextView name = label("", 16, WHITE, true),
        by = label("", 13, MUTED, false),
        time = label("", 12, MUTED, false);
    Glyph more = glyph("more", "Opciones", null);
    Glyph badge = glyph("check", "Guardada", null);
    LinearLayout row = box(false);

    Holder() {
      margin(row, 17, 8);
      single(name);
      single(by);
      row.addView(cover, lp(51, 51));
      row.addView(gap(13));
      LinearLayout meta = box(true);
      meta.addView(name);
      meta.addView(gap(5));
      meta.addView(by);
      row.addView(meta, flex());
      badge.setFocusable(false);
      row.addView(badge, lp(31, 31));
      time.setGravity(Gravity.END | Gravity.CENTER_VERTICAL);
      row.addView(time, lp(43, 44));
      more.setFocusable(false);
      more.color = MUTED;
      row.addView(more, lp(36, 46));
      row.setTag(this);
    }

    void bind(Song s) {
      name.setText(s.title);
      name.setTextColor(
          service != null && service.current() != null && s.id.equals(service.current().id)
              ? LIGHT
              : WHITE);
      by.setText((s.remote() ? s.server.name + "  ·  " : "") + s.artist + "  ·  " + s.album);
      time.setText(clock(s.duration));
      boolean saved = Library.saved(Home.this, s);
      badge.setVisibility(
          likes.contains(s.id) || saved || Library.busy.contains(s.id) ? View.VISIBLE : View.GONE);
      badge.set(likes.contains(s.id) ? "liked" : saved ? "check" : "download", LIGHT);
      more.setContentDescription("Opciones de " + s.title);
      more.setOnClickListener(v -> options(s));
      Library.cover(cover, s, false);
    }
  }

  class Rows extends BaseAdapter {
    public int getCount() {
      return shown.size();
    }

    public Song getItem(int i) {
      return shown.get(i);
    }

    public long getItemId(int i) {
      return i;
    }

    public View getView(int i, View old, ViewGroup parent) {
      Holder row = old == null ? new Holder() : (Holder) old.getTag();
      row.bind(shown.get(i));
      return row.row;
    }
  }

  void syncPlayer() {
    if (service == null) return;
    if (service.error != null) {
      toast(service.error);
      service.error = null;
    }
    Song s = service.current();
    if (s == null) {
      mini.setVisibility(View.GONE);
      last = null;
      if (detail != null) detail.dismiss();
      adapter.notifyDataSetChanged();
      return;
    }
    mini.setVisibility(View.VISIBLE);
    if (last != s) {
      last = s;
      Library.cover(miniImage, s, false);
      miniTitle.setText(s.title);
      adapter.notifyDataSetChanged();
      line.setProgress(0);
    }
    miniArtist.setText(service.loading ? "Cargando…" : s.artist);
    String kind = service.playing || service.loading ? "pause" : "play";
    miniPlay.set(kind, WHITE);
    if (detail != null) {
      if (detailSong != s) {
        detailSong = s;
        Library.cover(detailImage, s, true);
        detailLabel.setText(
            s.remote()
                ? s.server.name.toUpperCase(Locale.ROOT)
                : s.downloaded() ? "SIN CONEXIÓN" : "TELÉFONO");
        detailTitle.setText(s.title);
        detailArtist.setText(s.artist + "  ·  " + s.album);
      }
      detailPlay.set(kind, BG);
      detailHeart.set(
          likes.contains(s.id) ? "liked" : "heart", likes.contains(s.id) ? LIGHT : WHITE);
      repeat.set("repeat", service.repeat ? LIGHT : MUTED);
      repeat.setContentDescription(service.repeat ? "Desactivar repetición" : "Activar repetición");
      shuffle.set("shuffle", service.shuffle ? LIGHT : MUTED);
      shuffle.setContentDescription(service.shuffle ? "Desactivar aleatorio" : "Activar aleatorio");
    }
    updateTime();
  }

  void updateTime() {
    if (service == null || service.current() == null) return;
    int duration = service.length();
    int pos = service.position();
    if (duration <= 0) duration = (int) Math.min(Integer.MAX_VALUE, service.current().duration);
    line.setProgress((int) (1000L * pos / Math.max(1, duration)));
    if (detail != null && !dragging) {
      elapsed.setText(clock(pos));
      total.setText(clock(duration));
      seek.setMax(Math.max(1, duration));
      seek.setProgress(pos);
    }
  }

  final Runnable tick =
      new Runnable() {
        public void run() {
          updateTime();
          ui.postDelayed(this, 450);
        }
      };

  void showQueue() {
    if (service == null) return;
    List<Song> tracks = service.queueSnapshot();
    int current = service.queueIndex();
    String[] names = new String[tracks.size()];
    for (int i = 0; i < names.length; i++)
      names[i] = (i == current ? "▶ " : "") + tracks.get(i).title + " · " + tracks.get(i).artist;
    new AlertDialog.Builder(this).setTitle("Cola de reproducción")
        .setSingleChoiceItems(names, current, (dialog, which) -> {
          if (service != null) service.playFromQueue(which, tracks.get(which));
          dialog.dismiss();
        }).setNegativeButton("Cerrar", null).show();
  }

  void showEqualizer() {
    if (service == null || !service.eqAvailable()) {
      toast("Reproduce una canción primero. El ecualizador depende del dispositivo.");
      return;
    }
    LinearLayout form = box(true);
    margin(form, 22, 12);
    ScrollView scroll = new ScrollView(this);
    scroll.addView(form);
    Switch enabled = new Switch(this);
    enabled.setText("Activar ecualizador");
    enabled.setChecked(service.eqEnabled());
    enabled.setOnCheckedChangeListener((button, checked) -> {
      if (service == null || !service.enableEq(checked)) toast("No se pudo cambiar el ecualizador.");
    });
    form.addView(enabled);
    try {
      short[] limits = service.eqRange();
      ArrayList<SeekBar> sliders = new ArrayList<>();
      for (short i = 0; i < service.eqBands(); i++) {
        final short band = i;
        final int freq = service.eqFrequency(i);
        TextView level = label("", 14, WHITE, false);
        level.setText(String.format(Locale.ROOT, "%g Hz   ·   %+.1f dB", freq / 1000.0, service.eqLevel(i) / 100.0));
        form.addView(level);
        SeekBar bar = new SeekBar(this);
        bar.setMax(limits[1] - limits[0]);
        bar.setProgress(service.eqLevel(i) - limits[0]);
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
          public void onProgressChanged(SeekBar b, int progress, boolean fromUser) {
            int value = progress + limits[0];
            level.setText(String.format(Locale.ROOT, "%g Hz   ·   %+.1f dB", freq / 1000.0, value / 100.0));
            if (fromUser && service != null) service.setEqLevel(band, freq, value);
          }
          public void onStartTrackingTouch(SeekBar b) {}
          public void onStopTrackingTouch(SeekBar b) {}
        });
        form.addView(bar, lp(-1, 40));
        sliders.add(bar);
      }
      form.addView(chip("Restablecer", false, v -> {
        if (service == null || !service.eqAvailable()) return;
        try {
          for (short i = 0; i < sliders.size() && i < service.eqBands(); i++) {
            if (service.setEqLevel(i, service.eqFrequency(i), 0)) sliders.get(i).setProgress(-limits[0]);
          }
        } catch (RuntimeException e) { toast("El ecualizador ya no está disponible."); }
      }));
    } catch (RuntimeException e) {
      toast("El ecualizador no está disponible en este dispositivo.");
      return;
    }
    new AlertDialog.Builder(this).setTitle("Ecualizador").setView(scroll)
        .setPositiveButton("Cerrar", null).show();
  }

  void details() {
    if (service == null || service.current() == null) return;
    detail = new Dialog(this, android.R.style.Theme_Material_NoActionBar);
    LinearLayout panel = box(true);
    panel.setBackground(background());
    insets(panel);
    LinearLayout top = box(false);
    margin(top, 12, 0);
    top.addView(glyph("down", "Cerrar reproductor", v -> detail.dismiss()), lp(48, 48));
    detailLabel = label("", 13, LIGHT, true);
    detailLabel.setGravity(Gravity.CENTER);
    detailLabel.setLetterSpacing(.16f);
    top.addView(detailLabel, flex());
    top.addView(glyph("more", "Opciones de la pista", v -> options(service.current())), lp(48, 48));
    panel.addView(top, lp(-1, 62));
    FrameLayout frame = new FrameLayout(this);
    detailImage = art(19);
    frame.addView(detailImage, new FrameLayout.LayoutParams(1, 1, Gravity.CENTER));
    frame.addOnLayoutChangeListener(
        (v, l, t, r, b, ol, ot, or, ob) -> {
          int edge = Math.max(1, Math.min(r - l - dp(52), b - t - dp(22)));
          if (detailImage.getLayoutParams().width != edge)
            detailImage.setLayoutParams(new FrameLayout.LayoutParams(edge, edge, Gravity.CENTER));
        });
    panel.addView(frame, new LinearLayout.LayoutParams(-1, 0, 1));
    LinearLayout desc = box(false);
    margin(desc, 26, 12);
    LinearLayout titles = box(true);
    detailTitle = label("", 25, WHITE, true);
    detailArtist = label("", 15, MUTED, false);
    single(detailTitle);
    single(detailArtist);
    titles.addView(detailTitle);
    titles.addView(gap(6));
    titles.addView(detailArtist);
    desc.addView(titles, flex());
    detailHeart = glyph("heart", "Favorita", v -> like(service.current()));
    desc.addView(detailHeart, lp(48, 48));
    panel.addView(desc, lp(-1, 89));
    seek = new SeekBar(this);
    seek.setProgressTintList(android.content.res.ColorStateList.valueOf(LIGHT));
    seek.setThumbTintList(android.content.res.ColorStateList.valueOf(LIGHT));
    seek.setPadding(dp(26), 0, dp(26), 0);
    seek.setOnSeekBarChangeListener(
        new SeekBar.OnSeekBarChangeListener() {
          public void onProgressChanged(SeekBar bar, int value, boolean user) {
            if (user) elapsed.setText(clock(value));
          }

          public void onStartTrackingTouch(SeekBar bar) {
            dragging = true;
          }

          public void onStopTrackingTouch(SeekBar bar) {
            dragging = false;
            service.seek(bar.getProgress());
          }
        });
    panel.addView(seek, lp(-1, 32));
    LinearLayout times = box(false);
    margin(times, 26, 0);
    elapsed = label("0:00", 13, MUTED, false);
    total = label("0:00", 13, MUTED, false);
    times.addView(elapsed, flex());
    times.addView(total);
    panel.addView(times, lp(-1, 20));
    LinearLayout controls = box(false);
    controls.setGravity(Gravity.CENTER);
    repeat =
        glyph(
            "repeat",
            "Repetir canción",
            v -> {
              service.toggleRepeat();
            });
    controls.addView(repeat, lp(42, 42));
    controls.addView(gap(8));
    controls.addView(glyph("prev", "Anterior", v -> service.previous()), lp(51, 51));
    controls.addView(gap(12));
    detailPlay = glyph("play", "Pausar o reproducir", v -> service.toggle());
    detailPlay.setBackground(rounded(LIGHT, 40));
    controls.addView(detailPlay, lp(70, 70));
    controls.addView(gap(12));
    controls.addView(glyph("next", "Siguiente", v -> service.next()), lp(51, 51));
    controls.addView(gap(8));
    shuffle = glyph("shuffle", "Aleatorio", v -> service.setShuffle(!service.shuffle));
    controls.addView(shuffle, lp(42, 42));
    panel.addView(controls, lp(-1, 97));
    LinearLayout actions = box(false);
    margin(actions, 16, 4);
    actions.addView(chip("Cola", false, v -> showQueue()), flex());
    actions.addView(gap(6));
    actions.addView(chip("Ecualizador", false, v -> showEqualizer()), flex());
    actions.addView(gap(6));
    actions.addView(chip("Detener", false, v -> service.finishPlayback()), flex());
    panel.addView(actions, lp(-1, 52));
    panel.addView(gap(12));
    detail.setContentView(panel);
    detail.setOnDismissListener(
        d -> {
          detail = null;
          detailSong = null;
          dragging = false;
        });
    detail.show();
    syncPlayer();
  }
}
