import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';

import '../screens/history_screen.dart';
import '../screens/settings_screens.dart';
import '../screens/first_run/steps.dart';
import '../data/repositories.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../data/providers.dart';
import '../ui/tokens.dart';
import 'sections.dart';
import 'settings_shell.dart';

/// Opens on the first-run step you left off at until first run is finished,
/// otherwise on General.
GoRouter buildRouter({String? initialLocation, ConfigRepository? config}) {
  return GoRouter(
    initialLocation: initialLocation ?? '/',
    routes: [
      GoRoute(
        path: '/',
        redirect: (_, _) async {
          final s = await config?.get();
          if (s == null || s.firstRunDone) return SettingsSection.general.path;
          final step = s.firstRunStep.clamp(0, WelcomeStep.values.length - 1);
          return WelcomeStep.values[step].path;
        },
      ),
      GoRoute(path: '/welcome', redirect: (_, _) => WelcomeStep.welcome.path),
      GoRoute(
        path: '/welcome/:step',
        redirect: (_, state) =>
            WelcomeStep.fromSlug(state.pathParameters['step']!) == null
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

class _HarkAppState extends ConsumerState<HarkApp> {
  late final GoRouter _router = buildRouter(
    initialLocation: widget.initialLocation,
    config: ref.read(configRepositoryProvider),
  );

  @override
  void dispose() {
    _router.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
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
