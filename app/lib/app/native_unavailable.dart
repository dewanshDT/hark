import 'package:flutter/material.dart';

import '../ui/ui.dart';

/// Release builds must not run on fakes: without the native library the app shows this instead.
class NativeUnavailableApp extends StatelessWidget {
  const NativeUnavailableApp({super.key, this.error});

  final String? error;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Hark Settings',
      debugShowCheckedModeBanner: false,
      theme: buildHarkTheme(Brightness.light),
      darkTheme: buildHarkTheme(Brightness.dark),
      home: Builder(
        builder: (context) {
          final c = HarkColors.of(context);
          return Scaffold(
            backgroundColor: c.surface,
            body: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 480),
                child: Padding(
                  padding: const EdgeInsets.all(24),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: 12,
                    children: [
                      Text(
                        "Hark Settings can't start",
                        style: HarkType.title.copyWith(color: c.text),
                      ),
                      const HarkBanner(
                        message:
                            'Its core library could not be loaded, so nothing here would be real. Reinstall Hark, then open it again.',
                      ),
                      if (error != null)
                        SelectableText(
                          error!,
                          style: HarkType.small.copyWith(color: c.muted),
                        ),
                    ],
                  ),
                ),
              ),
            ),
          );
        },
      ),
    );
  }
}
