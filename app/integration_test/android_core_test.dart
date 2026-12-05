import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/ffi/generated/api/models.dart';
import 'package:hark_settings/data/ffi/generated/api/setup.dart';
import 'package:hark_settings/data/ffi/generated/api/speech.dart';
import 'package:hark_settings/data/ffi/generated/frb_generated.dart';
import 'package:integration_test/integration_test.dart';

const _jfk =
    'https://github.com/ggml-org/whisper.cpp/raw/master/samples/jfk.wav';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('moonshine-tiny transcribes jfk.wav on device', (tester) async {
    await HarkNative.init();
    final dir = Directory.systemTemp.createTempSync('hark-a0');
    await initPaths(
      paths: FfiPaths(
        configPath: '${dir.path}/config.toml',
        dataDir: '${dir.path}/data',
        modelsDir: '${dir.path}/models',
      ),
    );

    final download = Stopwatch()..start();
    await for (final e in modelsDownload(id: 'moonshine-tiny')) {
      if (e.error != null) fail('download failed: ${e.error}');
      if (e.done) break;
    }
    download.stop();

    final wav = File('${dir.path}/jfk.wav');
    final http = HttpClient();
    final response = await (await http.getUrl(Uri.parse(_jfk))).close();
    await response.pipe(wav.openWrite());
    http.close();

    final r = await speechTranscribeFile(
      modelId: 'moonshine-tiny',
      wavPath: wav.path,
      threads: 4,
    );
    // ignore: avoid_print
    print(
      'HARK_A0 ${jsonEncode({'text': r.text, 'audio_s': r.audioS, 'load_ms': r.loadMs, 'decode_ms': r.decodeMs, 'rtf': r.rtf, 'rss_before_kb': r.rssBeforeKb.toInt(), 'rss_after_kb': r.rssAfterKb.toInt(), 'rss_peak_kb': r.rssPeakKb.toInt(), 'download_ms': download.elapsedMilliseconds})}',
    );
    expect(r.text.toLowerCase(), contains('ask not what your country'));
    dir.deleteSync(recursive: true);
  });
}
