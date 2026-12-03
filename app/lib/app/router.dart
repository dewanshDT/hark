import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';

import '../screens/history_screen.dart';
import '../screens/settings_screens.dart';
import '../screens/welcome_frame.dart';
import '../ui/tokens.dart';
import 'sections.dart';
import 'settings_shell.dart';

GoRouter buildRouter({String? initialLocation}) {
  return GoRouter(
    initialLocation: initialLocation ?? SettingsSection.general.path,
    routes: [
      GoRoute(path: '/', redirect: (_, _) => SettingsSection.general.path),
      GoRoute(path: '/welcome', redirect: (_, _) => WelcomeStep.welcome.path),
      GoRoute(
        path: '/welcome/:step',
        redirect: (_, state) =>
            WelcomeStep.fromSlug(state.pathParameters['step']!) == null
            ? WelcomeStep.welcome.path
            : null,
        builder: (_, state) => WelcomeFrame(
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

class HarkApp extends StatefulWidget {
  const HarkApp({super.key, this.initialLocation, this.themeMode});

  final String? initialLocation;
  final ThemeMode? themeMode;

  @override
  State<HarkApp> createState() => _HarkAppState();
}

class _HarkAppState extends State<HarkApp> {
  late final GoRouter _router = buildRouter(
    initialLocation: widget.initialLocation,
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
