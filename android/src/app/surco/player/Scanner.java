package app.surco.player;

import android.app.Activity;
import android.content.Intent;
import android.graphics.ImageFormat;
import android.hardware.Camera;
import android.os.*;
import android.view.*;
import android.widget.*;
import com.google.zxing.PlanarYUVLuminanceSource;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicBoolean;

@SuppressWarnings("deprecation")
public final class Scanner extends Activity implements SurfaceHolder.Callback {
  static final int MANUAL = RESULT_FIRST_USER, PHOTO = RESULT_FIRST_USER + 1;
  private Camera camera;
  private SurfaceView surface;
  private FrameLayout viewport;
  private TextView hint;
  private boolean resumed, closed, focusOnce;
  private long last;
  private final ExecutorService decoder = Executors.newSingleThreadExecutor();
  private final AtomicBoolean reading = new AtomicBoolean();

  public void onCreate(Bundle b) {
    super.onCreate(b);
    LinearLayout root = new LinearLayout(this);
    root.setOrientation(LinearLayout.VERTICAL);
    root.setBackgroundColor(0xff191822);
    root.setPadding(26, 60, 26, 70);
    hint = new TextView(this);
    hint.setTextSize(17);
    hint.setGravity(Gravity.CENTER);
    hint.setTextColor(0xfffaf7ff);
    hint.setPadding(8, 28, 8, 30);
    hint.setText("Centra el QR completo de Surco.\nToca la imagen para enfocar.");
    root.addView(hint);
    viewport = new FrameLayout(this);
    root.addView(viewport, new LinearLayout.LayoutParams(-1, 0, 1));
    surface = new SurfaceView(this);
    surface.getHolder().addCallback(this);
    viewport.addView(surface, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
    surface.setOnClickListener(v -> focus());
    for (int result : new int[] {PHOTO, MANUAL}) {
      Button button = new Button(this);
      button.setAllCaps(false);
      button.setText(result == PHOTO ? "Leer QR de una foto" : "Introducir código");
      button.setOnClickListener(
          v -> {
            closed = true;
            setResult(result);
            finish();
          });
      root.addView(button, new LinearLayout.LayoutParams(-1, -2));
    }
    setContentView(root);
  }

  public void onResume() {
    super.onResume();
    resumed = true;
    if (surface.getHolder().getSurface().isValid()) start(surface.getHolder());
  }

  public void onPause() {
    resumed = false;
    stop();
    super.onPause();
  }

  public void onDestroy() {
    closed = true;
    decoder.shutdownNow();
    super.onDestroy();
  }

  private void focus() {
    if (camera == null) return;
    try {
      camera.cancelAutoFocus();
      camera.autoFocus(
          (ok, cam) -> {
            if (cam != camera) return;
            if (!focusOnce)
              try {
                cam.cancelAutoFocus();
              } catch (RuntimeException ignored) {
              }
          });
    } catch (RuntimeException ignored) {
    }
  }

  private final Runnable refocus =
      new Runnable() {
        public void run() {
          if (camera != null && focusOnce) {
            focus();
            surface.postDelayed(this, 2400);
          }
        }
      };

  private void start(SurfaceHolder holder) {
    if (camera != null || closed || !resumed) return;
    try {
      Camera.CameraInfo info = new Camera.CameraInfo();
      int id = 0;
      for (int i = 0; i < Camera.getNumberOfCameras(); i++) {
        Camera.getCameraInfo(i, info);
        if (info.facing == Camera.CameraInfo.CAMERA_FACING_BACK) {
          id = i;
          break;
        }
      }
      Camera.getCameraInfo(id, info);
      Camera cam = Camera.open(id);
      camera = cam;
      Camera.Parameters params = cam.getParameters();
      List<String> modes = params.getSupportedFocusModes();
      focusOnce = false;
      if (modes != null) {
        for (String mode :
            new String[] {
              Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE,
              Camera.Parameters.FOCUS_MODE_CONTINUOUS_VIDEO,
              Camera.Parameters.FOCUS_MODE_AUTO
            }) {
          if (modes.contains(mode)) {
            params.setFocusMode(mode);
            focusOnce = mode.equals(Camera.Parameters.FOCUS_MODE_AUTO);
            break;
          }
        }
      }
      Camera.Size choice = null;
      for (Camera.Size size : params.getSupportedPreviewSizes()) {
        if (size.width <= 1920
            && size.height <= 1440
            && (choice == null || size.width * size.height > choice.width * choice.height))
          choice = size;
      }
      if (choice != null) params.setPreviewSize(choice.width, choice.height);
      if (params.getSupportedPreviewFormats().contains(ImageFormat.NV21))
        params.setPreviewFormat(ImageFormat.NV21);
      try {
        cam.setParameters(params);
      } catch (RuntimeException unsupported) {
        focusOnce = Camera.Parameters.FOCUS_MODE_AUTO.equals(cam.getParameters().getFocusMode());
      }
      Camera.Size actual = cam.getParameters().getPreviewSize();
      int w = actual.width, h = actual.height;
      int stride =
          cam.getParameters().getPreviewFormat() == ImageFormat.YV12 ? ((w + 15) / 16) * 16 : w;
      int degrees = getWindowManager().getDefaultDisplay().getRotation() * 90;
      int rotation =
          info.facing == Camera.CameraInfo.CAMERA_FACING_FRONT
              ? (360 - (info.orientation + degrees) % 360) % 360
              : (info.orientation - degrees + 360) % 360;
      cam.setDisplayOrientation(rotation);
      int pw = rotation % 180 == 0 ? w : h, ph = rotation % 180 == 0 ? h : w;
      viewport.post(
          () -> {
            if (camera != cam) return;
            float scale =
                Math.min((float) viewport.getWidth() / pw, (float) viewport.getHeight() / ph);
            if (scale > 0)
              surface.setLayoutParams(
                  new FrameLayout.LayoutParams(
                      Math.round(pw * scale), Math.round(ph * scale), Gravity.CENTER));
          });
      cam.setPreviewDisplay(holder);
      cam.setPreviewCallback(
          (frame, source) -> {
            long now = SystemClock.elapsedRealtime();
            if (closed
                || source != camera
                || frame == null
                || frame.length < stride * h
                || now - last < 240
                || !reading.compareAndSet(false, true)) return;
            last = now;
            // Camera may recycle this buffer before the worker has read the luma plane.
            byte[] y = Arrays.copyOf(frame, stride * h);
            decoder.execute(
                () -> {
                  try {
                    String code =
                        QrReader.read(
                            new PlanarYUVLuminanceSource(y, stride, h, 0, 0, w, h, false));
                    if (code != null)
                      runOnUiThread(
                          () -> {
                            if (closed || camera != source || !resumed) return;
                            closed = true;
                            setResult(RESULT_OK, new Intent().putExtra("code", code));
                            finish();
                          });
                  } finally {
                    reading.set(false);
                  }
                });
          });
      cam.startPreview();
      if (focusOnce) surface.postDelayed(refocus, 450);
    } catch (Exception ex) {
      stop();
      hint.setText(
          "No se pudo abrir la cámara. Elige una foto del QR o introduce el código de la PC.");
    }
  }

  private void stop() {
    surface.removeCallbacks(refocus);
    Camera old = camera;
    camera = null;
    if (old != null) {
      try {
        old.setPreviewCallback(null);
        old.stopPreview();
      } catch (RuntimeException ignored) {
      }
      old.release();
    }
  }

  public void surfaceCreated(SurfaceHolder holder) {
    start(holder);
  }

  public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}

  public void surfaceDestroyed(SurfaceHolder holder) {
    stop();
  }
}
