import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:go_router/go_router.dart';

import '../screens/history_screen.dart';
import '../screens/settings_screens.dart';
import '../screens/first_run/steps.dart';
import '../data/models.dart';
import '../data/platform.dart';
import '../screens/home_screen.dart';
import '../data/repositories.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../data/providers.dart';
import '../ui/tokens.dart';
import 'sections.dart';
import 'settings_shell.dart';

/// Where a page the agent asks for lives.
String pageLocation(AppPage page) => switch (page) {
  AppPage.settings => SettingsSection.general.path,
  AppPage.history => '/history',
  AppPage.welcome => '/',
  AppPage.about => SettingsSection.about.path,
};

/// The page named by a `--page settings|history|welcome` launch argument.
AppPage? pageFromArgs(List<String> args) {
  final i = args.indexOf('--page');
  if (i < 0 || i + 1 >= args.length) return null;
  for (final p in AppPage.values) {
    if (p.name == args[i + 1]) return p;
  }
  return null;
}

/// Opens on the first-run step you left off at until first run is finished,
/// otherwise on General.
GoRouter buildRouter({
  String? initialLocation,
  ConfigRepository? config,
  PlatformCapabilities caps = PlatformCapabilities.desktop,
}) {
  final steps = WelcomeStep.of(caps);
  return GoRouter(
    initialLocation: initialLocation ?? '/',
    routes: [
      GoRoute(
        path: '/',
        redirect: (_, _) async {
          final s = await config?.get();
          if (s == null || s.firstRunDone) return entryPath(caps);
          final step = s.firstRunStep.clamp(0, steps.length - 1);
          return steps[step].path;
        },
      ),
      GoRoute(path: '/welcome', redirect: (_, _) => WelcomeStep.welcome.path),
      GoRoute(
        path: homePath,
        pageBuilder: (_, _) => const NoTransitionPage(child: HomeScreen()),
      ),
      GoRoute(
        path: '/welcome/:step',
        redirect: (_, state) =>
            !steps.contains(WelcomeStep.fromSlug(state.pathParameters['step']!))
            ? WelcomeStep.welcome.path
            : null,
        builder: (_, state) => FirstRunStep(
          step: WelcomeStep.fromSlug(state.pathParameters['step']!)!,
        ),
      ),
      ShellRoute(
        builder: (context, state, child) =>
            SettingsShell(location: state.uri.path, child: child),
        routes: [
          GoRoute(
            path: '/settings/:section',
            redirect: (_, state) =>
                SettingsSection.fromSlug(state.pathParameters['section']!) ==
                    null
                ? SettingsSection.general.path
                : null,
            pageBuilder: (_, state) => NoTransitionPage(
              key: ValueKey(state.uri.path),
              child: settingsBody(
                SettingsSection.fromSlug(state.pathParameters['section']!)!,
              ),
            ),
          ),
          GoRoute(
            path: '/history',
            pageBuilder: (_, _) =>
                const NoTransitionPage(child: HistoryScreen()),
          ),
        ],
      ),
    ],
    errorBuilder: (_, _) => const SizedBox.shrink(),
  );
}

class HarkApp extends ConsumerStatefulWidget {
  const HarkApp({super.key, this.initialLocation, this.themeMode});

  final String? initialLocation;
  final ThemeMode? themeMode;

  @override
  ConsumerState<HarkApp> createState() => _HarkAppState();
}

class _HarkAppState extends ConsumerState<HarkApp> with WidgetsBindingObserver {
  late final GoRouter _router = buildRouter(
    initialLocation: widget.initialLocation,
    config: ref.read(configRepositoryProvider),
    caps: ref.read(platformCapabilitiesProvider),
  );

  static const _menu = MethodChannel('dev.dewansh.hark/menu');

  @override
  void initState() {
    super.initState();
    _menu.setMethodCallHandler((call) async {
      if (call.method == 'preferences') {
        _router.go(entryPath(ref.read(platformCapabilitiesProvider)));
      }
    });
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      ref.read(agentRepositoryProvider).refresh();
    }
  }

  @override
  void dispose() {
    _menu.setMethodCallHandler(null);
    WidgetsBinding.instance.removeObserver(this);
    _router.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(agentNavigationProvider, (_, next) {
      final page = next.value;
      if (page != null) _router.go(pageLocation(page));
    });
    return MaterialApp.router(
      title: 'Hark Settings',
      debugShowCheckedModeBanner: false,
      routerConfig: _router,
      theme: buildHarkTheme(Brightness.light),
      darkTheme: buildHarkTheme(Brightness.dark),
      themeMode: widget.themeMode ?? ThemeMode.system,
    );
  }
}
