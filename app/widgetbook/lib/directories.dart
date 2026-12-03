import 'package:flutter/material.dart';
import 'package:hark_settings/ui/ui.dart';
import 'package:widgetbook/widgetbook.dart';

class _Swatches extends StatelessWidget {
  const _Swatches();

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final items = <(String, Color)>[
      ('ground', c.ground),
      ('sidebar', c.sidebar),
      ('surface', c.surface),
      ('raised', c.raised),
      ('hover', c.hover),
      ('line', c.line),
      ('text', c.text),
      ('muted', c.muted),
      ('focus', c.focus),
      ('live', c.live),
      ('done', c.done),
      ('attention', c.attention),
    ];
    return SingleChildScrollView(
      padding: const EdgeInsets.all(32),
      child: Wrap(
        spacing: 12,
        runSpacing: 12,
        children: [
          for (final (name, color) in items)
            SizedBox(
              width: 160,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Container(
                    height: 64,
                    decoration: BoxDecoration(
                      color: color,
                      borderRadius: BorderRadius.circular(HarkRadius.control),
                      border: Border.all(color: c.line),
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(name, style: HarkType.label.copyWith(color: c.text)),
                  Text(
                    '#${(color.toARGB32() & 0xFFFFFF).toRadixString(16).toUpperCase().padLeft(6, '0')}',
                    style: HarkType.small.copyWith(color: c.muted),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class _TypeScale extends StatelessWidget {
  const _TypeScale();

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final rows = <(String, TextStyle)>[
      ('Title 28/600', HarkType.title),
      ('Heading 20/600', HarkType.heading),
      ('Large 16/500', HarkType.large),
      ('Body 14/400', HarkType.body),
      ('Label 13/500', HarkType.label),
      ('Small 12/400', HarkType.small),
      ('Numbers 14 tabular', HarkType.tabularOf(HarkType.body)),
    ];
    return SingleChildScrollView(
      padding: const EdgeInsets.all(32),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 14,
        children: [
          for (final (name, style) in rows)
            Row(
              crossAxisAlignment: CrossAxisAlignment.baseline,
              textBaseline: TextBaseline.alphabetic,
              children: [
                SizedBox(
                  width: 160,
                  child: Text(
                    name,
                    style: HarkType.small.copyWith(color: c.muted),
                  ),
                ),
                Text(
                  name.startsWith('Numbers')
                      ? '0123456789 · 1111 · 8888'
                      : 'Speak, and it is written',
                  style: style.copyWith(color: c.text),
                ),
              ],
            ),
        ],
      ),
    );
  }
}

List<WidgetbookNode> buildDirectories() => [
  WidgetbookFolder(
    name: 'Foundations',
    children: [
      WidgetbookComponent(
        name: 'Colour',
        useCases: [
          WidgetbookUseCase(name: 'Tokens', builder: (_) => const _Swatches()),
        ],
      ),
      WidgetbookComponent(
        name: 'Type',
        useCases: [
          WidgetbookUseCase(name: 'Scale', builder: (_) => const _TypeScale()),
        ],
      ),
    ],
  ),
  WidgetbookFolder(
    name: 'Components',
    children: [
      for (final e in galleryEntries)
        WidgetbookComponent(
          name: e.widgetName,
          useCases: [
            WidgetbookUseCase(
              name: e.title,
              builder: (context) => Padding(
                padding: const EdgeInsets.all(32),
                child: Align(
                  alignment: Alignment.topLeft,
                  child: SizedBox(width: 460, child: ComponentCard(entry: e)),
                ),
              ),
            ),
          ],
        ),
      WidgetbookComponent(
        name: 'Component sheet',
        useCases: [
          WidgetbookUseCase(
            name: 'All components',
            builder: (_) =>
                const SingleChildScrollView(child: ComponentSheet()),
          ),
        ],
      ),
    ],
  ),
];
