package app.surco.player;

import com.google.zxing.*;
import com.google.zxing.common.*;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.*;

final class QrReader {
  static String read(LuminanceSource source) {
    Map<DecodeHintType, Object> hints = new EnumMap<>(DecodeHintType.class);
    hints.put(DecodeHintType.TRY_HARDER, Boolean.TRUE);
    QRCodeReader decoder = new QRCodeReader();
    for (int pass = 0; pass < 4; pass++) {
      LuminanceSource src = source;
      if (pass == 1 && src.isCropSupported()) {
        int w = src.getWidth(), h = src.getHeight(), side = Math.min(w, h) * 4 / 5;
        src = src.crop((w - side) / 2, (h - side) / 2, side, side);
      }
      if (pass == 3) src = src.invert();
      try {
        Binarizer bin = pass == 2 ? new GlobalHistogramBinarizer(src) : new HybridBinarizer(src);
        String code = Pairing.clean(decoder.decode(new BinaryBitmap(bin), hints).getText());
        if (Pairing.accountAddress(code)) return code;
        if (Pairing.invitation(code)) return Pairing.expand(code);
      } catch (ReaderException | java.io.IOException | RuntimeException ignored) {
      } finally {
        decoder.reset();
      }
    }
    return null;
  }
}
