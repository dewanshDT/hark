import 'package:flutter/material.dart';
import 'package:hark_settings/ui/ui.dart';
import 'package:widgetbook/widgetbook.dart';

import 'directories.dart';

void main() {
  runApp(const HarkWidgetbook());
}

class HarkWidgetbook extends StatelessWidget {
  const HarkWidgetbook({super.key});

  @override
  Widget build(BuildContext context) {
    return Widgetbook.material(
      directories: buildDirectories(),
      addons: [
        MaterialThemeAddon(
          themes: [
            WidgetbookTheme(
              name: 'Dark',
              data: buildHarkTheme(Brightness.dark),
            ),
            WidgetbookTheme(
              name: 'Light',
              data: buildHarkTheme(Brightness.light),
            ),
          ],
        ),
      ],
    );
  }
}
