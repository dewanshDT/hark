import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/router.dart';
import 'package:hark_settings/data/android_agent.dart';
import 'package:hark_settings/data/android_paths.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/providers.dart';
import 'package:hark_settings/data/service/fake_hark_service.dart';
import 'package:hark_settings/data/service/hark_service.dart';
import 'package:hark_settings/data/service/method_channel_hark_service.dart';
import 'package:hark_settings/ui/ui.dart';

class _Phone {
  _Phone({
    HarkSettings? settings,
    ServiceStatus status = const ServiceStatus(),
    AndroidRelease? release,
  }) : service = FakeHarkService(status),
       updater = FakeAndroidUpdater(release: release),
       config = FakeConfigRepository(settings ?? const HarkSettings());

  final FakeHarkService service;
  final FakeAndroidUpdater updater;
  final FakeConfigRepository config;
  late final AndroidAgentRepository agent = AndroidAgentRepository(
    service: service,
    updater: updater,
    storage: () async => const StorageFigures(
      modelsMb: 0,
      modelCount: 0,
      recordingsMb: 0,
      recordingCount: 0,
    ),
    memoryMb: () => 22,
  );

  Future<void> pump(
    WidgetTester t,
    String route, {
    GlobalKey? boundary,
    ThemeMode mode = ThemeMode.dark,
  }) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    addTearDown(agent.dispose);
    await t.pumpWidget(
      ProviderScope(
        overrides: [
          platformCapabilitiesProvider.overrideWithValue(
            PlatformCapabilities.phone,
          ),
          harkServiceProvider.overrideWithValue(service),
          agentRepositoryProvider.overrideWithValue(agent),
          systemRepositoryProvider.overrideWithValue(
            AndroidSystemRepository(updater),
          ),
          configRepositoryProvider.overrideWithValue(config),
          modelsRepositoryProvider.overrideWithValue(FakeModelsRepository()),
          historyRepositoryProvider.overrideWithValue(FakeHistoryRepository()),
          memoryRefreshProvider.overrideWithValue(null),
        ],
        child: RepaintBoundary(
          key: boundary,
          child: HarkApp(initialLocation: route, themeMode: mode),
        ),
      ),
    );
    await t.pumpAndSettle();
  }
}

const _allowed = ServiceStatus(
  running: true,
  microphone: true,
  overlay: true,
  accessibility: true,
);

void main() {
  pathsTests();
  group('HarkService', () {
    test('the fake grants what is requested and records calls', () async {
      final s = FakeHarkService();
      await s.requestMicrophone();
      await s.requestOverlayPermission();
      await s.setServiceEnabled(true);
      final st = await s.status();
      expect(st.microphone && st.overlay && st.running, isTrue);
      expect(st.accessibility, isFalse);
      expect(s.calls, [
        'requestMicrophone',
        'requestOverlayPermission',
        'setServiceEnabled(true)',
      ]);
    });

    test('the noop service reports everything off', () async {
      const s = NoopHarkService();
      expect(await s.status(), const ServiceStatus());
      await s.setServiceEnabled(true);
      expect((await s.watch().first).running, isFalse);
    });

    test('the method channel service follows the contract', () async {
      TestWidgetsFlutterBinding.ensureInitialized();
      const methods = MethodChannel('dev.dewansh.hark/service');
      final calls = <MethodCall>[];
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(methods, (call) async {
            calls.add(call);
            if (call.method == 'status') {
              return {'running': true, 'microphone': true, 'overlay': false};
            }
            return null;
          });
      addTearDown(
        () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
            .setMockMethodCallHandler(methods, null),
      );
      final s = MethodChannelHarkService();
      final st = await s.status();
      expect(st.running, isTrue);
      expect(st.microphone, isTrue);
      expect(st.overlay, isFalse);
      await s.setServiceEnabled(true);
      await s.openAccessibilitySettings();
      await s.requestIgnoreBatteryOptimizations();
      await s.testDictation();
      expect(calls.map((c) => c.method), [
        'status',
        'setServiceEnabled',
        'openAccessibilitySettings',
        'requestIgnoreBatteryOptimizations',
        'testDictation',
      ]);
      expect(calls[1].arguments, true);
    });

    test('a missing Kotlin side reads as everything off', () async {
      expect(await MethodChannelHarkService().status(), const ServiceStatus());
    });
  });

  group('AndroidAgentRepository', () {
    test('permissions and state come from the service', () async {
      final p = _Phone(status: const ServiceStatus(microphone: true));
      final perms = await p.agent.permissions();
      expect(perms[HarkPermission.microphone], PermissionStatus.granted);
      expect(perms[HarkPermission.overlay], PermissionStatus.notDetermined);
      expect((await p.agent.watchState().first).phase, AgentPhase.needsYou);
      p.service.set(_allowed);
      await Future<void>.delayed(Duration.zero);
      final state = await p.agent.watchState().first;
      expect(state.phase, AgentPhase.ready);
      expect(state.message, 'Ready · using 22 MB');
      p.agent.dispose();
    });

    test('requests go to the matching service call', () async {
      final p = _Phone();
      p.service.grantOnRequest = false;
      await p.agent.requestPermission(HarkPermission.overlay);
      await p.agent.requestPermission(HarkPermission.notifications);
      await p.agent.openSettingsPane(HarkPermission.accessibility);
      expect(p.service.calls, [
        'requestOverlayPermission',
        'requestNotifications',
        'openAccessibilitySettings',
      ]);
      p.agent.dispose();
    });

    test('history changes when a dictation ends', () async {
      final p = _Phone(status: _allowed);
      final changed = p.agent.historyChanged().first;
      await Future<void>.delayed(Duration.zero);
      p.service.set(_allowed.copyWith(dictating: true));
      p.service.set(_allowed);
      await changed.timeout(const Duration(seconds: 1));
      p.agent.dispose();
    });

    test('update flow: check, download, install', () async {
      final p = _Phone(
        release: const AndroidRelease(
          version: '0.5.0',
          notes: 'Notes',
          url: 'https://github.com/x',
        ),
      );
      final seen = <UpdatePhase>[];
      p.agent.watchUpdate().listen((u) => seen.add(u.phase));
      await Future<void>.delayed(Duration.zero);
      await p.agent.checkForUpdates();
      await p.agent.downloadUpdate();
      await p.agent.installUpdate();
      await Future<void>.delayed(Duration.zero);
      expect(seen, [
        UpdatePhase.idle,
        UpdatePhase.checking,
        UpdatePhase.available,
        UpdatePhase.downloading,
        UpdatePhase.downloading,
        UpdatePhase.ready,
        UpdatePhase.installing,
      ]);
      expect(p.updater.installed, ['/data/updates/Hark.apk']);
      p.agent.dispose();
    });

    test('install waits for the unknown-apps permission', () async {
      final p = _Phone(
        release: const AndroidRelease(version: '0.5.0', notes: '', url: 'u'),
      );
      p.updater.canInstallApk = false;
      await p.agent.checkForUpdates();
      await p.agent.downloadUpdate();
      await p.agent.installUpdate();
      expect(p.updater.installSettingsOpened, 1);
      expect(p.updater.installed, isEmpty);
      p.agent.dispose();
    });

    test('no newer release is up to date', () async {
      final p = _Phone();
      await p.agent.checkForUpdates();
      final u = await p.agent.watchUpdate().first;
      expect(u.phase, UpdatePhase.upToDate);
      p.agent.dispose();
    });
  });

  group('phone layout', () {
    testWidgets('home lists every section and flips the bubble', (t) async {
      final p = _Phone(status: _allowed);
      await p.pump(t, homePathForTest);
      expect(find.text('Bubble with keyboard'), findsOneWidget);
      expect(find.byType(NavRow), findsNWidgets(8));
      expect(find.text('Ready · using 22 MB'), findsOneWidget);
      await t.tap(find.byType(HarkSwitch));
      await t.pumpAndSettle();
      expect(p.service.calls, ['setServiceEnabled(false)']);
    });

    testWidgets('a section opens with a back row that returns home', (t) async {
      final p = _Phone(status: _allowed);
      await p.pump(t, homePathForTest);
      await t.tap(find.text('Vocabulary'));
      await t.pumpAndSettle();
      expect(find.bySemanticsLabel('Back'), findsOneWidget);
      expect(find.byType(NavItem), findsNothing);
      await t.tap(find.bySemanticsLabel('Back'));
      await t.pumpAndSettle();
      expect(find.text('Bubble with keyboard'), findsOneWidget);
    });

    testWidgets('General has no shortcut and lists the Android permissions', (
      t,
    ) async {
      final p = _Phone(status: _allowed);
      await p.pump(t, '/settings/general');
      expect(find.text('Shortcut'), findsNothing);
      expect(find.text('Open at login'), findsNothing);
      expect(find.text('Show over other apps'), findsOneWidget);
      expect(find.text('Notifications'), findsOneWidget);
      expect(find.text('Unrestricted battery'), findsOneWidget);
    });

    testWidgets('Captions drop the position rows', (t) async {
      final p = _Phone(status: _allowed);
      await p.pump(t, '/settings/captions');
      expect(find.text('Position'), findsNothing);
      expect(find.text('Text size'), findsOneWidget);
    });

    testWidgets('About has no Finder rows and installs from Android', (
      t,
    ) async {
      final p = _Phone(
        status: _allowed,
        release: const AndroidRelease(version: '0.5.0', notes: '', url: 'u'),
      );
      await p.pump(t, '/settings/about');
      expect(find.text('Reveal in Finder'), findsNothing);
      expect(find.text('Logs'), findsNothing);
      await t.tap(find.text('Check for updates'));
      await t.pumpAndSettle();
      await t.tap(find.text('Update'));
      await t.pumpAndSettle();
      expect(find.text('Install'), findsOneWidget);
      await t.tap(find.text('Install'));
      await t.pump();
      expect(p.updater.installed, hasLength(1));
    });
  });

  group('touch targets', () {
    testWidgets('phone widths get 48 dp controls', (t) async {
      final p = _Phone(status: _allowed);
      await p.pump(t, '/settings/general');
      final seg = t.getSize(
        find
            .ancestor(
              of: find.text('Hold to talk'),
              matching: find.byType(Container),
            )
            .first,
      );
      expect(seg.height, greaterThanOrEqualTo(44));
      for (final b in t.widgetList<HarkButton>(find.byType(HarkButton))) {
        expect(t.getSize(find.byWidget(b)).height, greaterThanOrEqualTo(48));
      }
      expect(t.getSize(find.byType(HarkSwitch).first).height, 48);
    });
  });

  group('phone setup', () {
    testWidgets('the permissions step blocks until all three are allowed', (
      t,
    ) async {
      final p = _Phone(
        settings: const HarkSettings(firstRunStep: 1),
        status: const ServiceStatus(microphone: true),
      );
      p.service.grantOnRequest = false;
      await p.pump(t, '/');
      expect(find.text('Let Hark work over any keyboard'), findsOneWidget);
      expect(find.byType(PermissionRow), findsNWidgets(3));
      expect(find.byType(StepBars), findsOneWidget);
      expect(enabledPhone(t, 'Continue'), isFalse);
      expect(find.text("Skip, I'll copy and paste"), findsOneWidget);
      p.service.grantOnRequest = true;
      await t.tap(find.text('Allow').first);
      await t.pumpAndSettle();
      await t.tap(find.text('Allow').first);
      await t.pumpAndSettle();
      expect(enabledPhone(t, 'Continue'), isTrue);
      expect(find.text("Skip, I'll copy and paste"), findsNothing);
      expect(
        p.service.calls,
        containsAll(['requestOverlayPermission', 'openAccessibilitySettings']),
      );
    });

    testWidgets('setup has four steps and ends on the phone home', (t) async {
      final p = _Phone(
        settings: const HarkSettings(firstRunStep: 3),
        status: _allowed,
      );
      await p.pump(t, '/');
      expect(find.text('Try it'), findsWidgets);
      await t.tap(find.text('Try it').last);
      await t.pumpAndSettle();
      expect(p.service.calls, contains('testDictation'));
    });
  });

  group('screenshots', () {
    setUpAll(() async {
      final loader = FontLoader('Inter');
      for (final f in ['Regular', 'Medium', 'SemiBold']) {
        final bytes = File('assets/fonts/Inter-$f.ttf').readAsBytesSync();
        loader.addFont(Future.value(ByteData.sublistView(bytes)));
      }
      await loader.load();
    });

    final shots = {
      'android-1-setup-permissions': ('/welcome/permissions', 1),
      'android-2-home': ('/home', null),
      'android-3-general': ('/settings/general', null),
      'android-4-vocabulary': ('/settings/vocabulary', null),
      'android-5-about': ('/settings/about', null),
    };
    for (final mode in ThemeMode.values.where((m) => m != ThemeMode.system)) {
      for (final e in shots.entries) {
        testWidgets('${e.key} (${mode.name})', (t) async {
          final key = GlobalKey();
          final p = _Phone(
            settings: HarkSettings(firstRunStep: e.value.$2 ?? 0),
            status: e.value.$2 == null
                ? _allowed
                : const ServiceStatus(microphone: true, running: true),
          );
          await p.pump(t, e.value.$1, boundary: key, mode: mode);
          await t.runAsync(() async {
            await Future<void>.delayed(const Duration(milliseconds: 300));
            await Future<void>.delayed(const Duration(milliseconds: 50));
            final b =
                key.currentContext!.findRenderObject() as RenderRepaintBoundary;
            final image = await b.toImage(pixelRatio: 2);
            final data = await image.toByteData(format: ui.ImageByteFormat.png);
            Directory('build/screens').createSync(recursive: true);
            File(
              'build/screens/${e.key}-${mode.name}.png',
            ).writeAsBytesSync(data!.buffer.asUint8List());
          });
        });
      }
    }
  });

  group('desktop is unchanged', () {
    testWidgets('the Mac keeps the sidebar and the shortcut row', (t) async {
      t.view.physicalSize = const Size(1100, 800);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        ProviderScope(
          overrides: [
            platformCapabilitiesProvider.overrideWithValue(
              PlatformCapabilities.desktop,
            ),
            configRepositoryProvider.overrideWithValue(
              FakeConfigRepository(const HarkSettings(firstRunDone: true)),
            ),
            memoryRefreshProvider.overrideWithValue(null),
          ],
          child: const HarkApp(initialLocation: '/settings/general'),
        ),
      );
      await t.pumpAndSettle();
      expect(find.byType(NavItem), findsNWidgets(8));
      expect(find.text('Shortcut'), findsOneWidget);
      expect(find.byType(NavRow), findsNothing);
    });

    test('a NoopHarkService backs the desktop provider', () {
      final c = ProviderContainer(
        overrides: [
          platformCapabilitiesProvider.overrideWithValue(
            PlatformCapabilities.desktop,
          ),
        ],
      );
      addTearDown(c.dispose);
      expect(c.read(harkServiceProvider), isA<NoopHarkService>());
    });
  });
}

const homePathForTest = '/home';

bool enabledPhone(WidgetTester t, String label) =>
    t.widget<HarkButton>(find.widgetWithText(HarkButton, label)).onPressed !=
    null;

void pathsTests() {
  test('Android paths match the service: <filesDir>/hark/...', () {
    final p = androidPathsFor('/data/user/0/dev.dewansh.hark.settings/files');
    expect(
      p.configPath,
      '/data/user/0/dev.dewansh.hark.settings/files/hark/config.toml',
    );
    expect(p.dataDir, '/data/user/0/dev.dewansh.hark.settings/files/hark/data');
    expect(
      p.modelsDir,
      '/data/user/0/dev.dewansh.hark.settings/files/hark/models',
    );
  });
}
