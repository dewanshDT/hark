import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../ui/ui.dart';
import '../section_page.dart';

const captionSample =
    'so the Mac pass has time to finish. Can you ping Dewansh about the release and the notes from today?';

const captionTextSwatches = [
  SwatchOption('White', '#FFFFFF'),
  SwatchOption('Yellow', '#FFD60A'),
  SwatchOption('Cyan', '#64D2FF'),
  SwatchOption('Green', '#30D158'),
];

const captionBackgroundSwatches = [
  SwatchOption('Black', '#080808'),
  SwatchOption('Graphite', '#2C2C2E'),
  SwatchOption('Navy', '#0A1F44'),
];

/// Text on band contrast under WCAG AA (4.5:1).
bool lowContrast(String text, String background) {
  final t = parseHexColor(text);
  final b = parseHexColor(background);
  return t != null && b != null && contrastRatio(t, b) < 4.5;
}

CaptionAnchor anchorOf(CaptionPlacement p) => switch (p) {
  CaptionPlacement.bottom => CaptionAnchor.bottom,
  CaptionPlacement.top => CaptionAnchor.top,
  CaptionPlacement.corner => CaptionAnchor.corner,
  CaptionPlacement.compact => CaptionAnchor.compact,
};

TextAlign textAlignOf(TextAlignment a) => switch (a) {
  TextAlignment.left => TextAlign.left,
  TextAlignment.center => TextAlign.center,
  TextAlignment.right => TextAlign.right,
};

class CaptionsSection extends ConsumerWidget {
  const CaptionsSection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final ctl = ref.read(settingsProvider.notifier);
    final caps = ref.watch(platformCapabilitiesProvider);
    final corner = !caps.android && s.placement == CaptionPlacement.corner;
    final compact = !caps.android && s.placement == CaptionPlacement.compact;
    return SectionPage(
      title: 'Captions',
      subtitle:
          'How your words look while you talk. The preview updates as you change things.',
      children: [
        CaptionStage(
          text: captionSample,
          placement: anchorOf(s.placement),
          cornerRight: s.cornerSide == Side.right,
          textAlign: textAlignOf(s.alignment),
          size: s.captionSize,
          lines: s.captionLines,
          background: s.captionBackground,
          lineGap: s.captionLineGap,
          textColor: parseHexColor(s.captionTextColor),
          bandColor: parseHexColor(s.captionBackgroundColor),
        ),
        SettingGroup(
          children: [
            if (!caps.android)
              SettingRow(
                title: 'Position',
                trailing: Segmented<CaptionPlacement>(
                  semanticLabel: 'Position',
                  value: s.placement,
                  options: const [
                    SegmentOption(CaptionPlacement.bottom, 'Bottom'),
                    SegmentOption(CaptionPlacement.top, 'Top'),
                    SegmentOption(CaptionPlacement.corner, 'Corner'),
                    SegmentOption(CaptionPlacement.compact, 'Compact'),
                  ],
                  onChanged: (v) => ctl.change((s) => s.copyWith(placement: v)),
                ),
              ),
            if (corner)
              SettingRow(
                title: 'Corner',
                trailing: Segmented<Side>(
                  semanticLabel: 'Corner',
                  value: s.cornerSide,
                  options: const [
                    SegmentOption(Side.left, 'Left'),
                    SegmentOption(Side.right, 'Right'),
                  ],
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(cornerSide: v)),
                ),
              )
            else if (!compact)
              SettingRow(
                title: 'Text alignment',
                trailing: Segmented<TextAlignment>(
                  semanticLabel: 'Text alignment',
                  value: s.alignment,
                  options: const [
                    SegmentOption(TextAlignment.left, 'Left'),
                    SegmentOption(TextAlignment.center, 'Centre'),
                    SegmentOption(TextAlignment.right, 'Right'),
                  ],
                  onChanged: (v) => ctl.change((s) => s.copyWith(alignment: v)),
                ),
              ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
              child: HarkSlider(
                label: 'Text size',
                value: s.captionSize.toDouble(),
                min: 14,
                max: 40,
                divisions: 26,
                valueText: '${s.captionSize} px',
                onChanged: (v) =>
                    ctl.change((s) => s.copyWith(captionSize: v.round())),
              ),
            ),
            if (!compact)
              SettingRow(
                title: 'Lines on screen',
                description: 'Older lines scroll away as you keep talking.',
                trailing: Segmented<int>(
                  semanticLabel: 'Lines on screen',
                  value: s.captionLines,
                  options: const [
                    SegmentOption(1, '1'),
                    SegmentOption(2, '2'),
                    SegmentOption(3, '3'),
                    SegmentOption(4, '4'),
                  ],
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(captionLines: v)),
                ),
              ),
            if (!compact)
              Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 16,
                  vertical: 8,
                ),
                child: HarkSlider(
                  label: 'Line spacing',
                  value: s.captionLineGap.toDouble(),
                  min: 0,
                  max: 16,
                  divisions: 16,
                  valueText: '${s.captionLineGap} px',
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(captionLineGap: v.round())),
                ),
              ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
              child: HarkSlider(
                label: 'Background',
                value: (s.captionBackground * 100).roundToDouble(),
                min: 40,
                max: 100,
                divisions: 12,
                valueText: '${(s.captionBackground * 100).round()}%',
                onChanged: (v) => ctl.change(
                  (s) => s.copyWith(captionBackground: v.round() / 100),
                ),
              ),
            ),
            SettingRow(
              title: 'Text colour',
              trailing: HarkSwatchPicker(
                semanticLabel: 'Text colour',
                value: s.captionTextColor,
                options: captionTextSwatches,
                onChanged: (v) =>
                    ctl.change((s) => s.copyWith(captionTextColor: v)),
              ),
            ),
            SettingRow(
              title: 'Background colour',
              trailing: HarkSwatchPicker(
                semanticLabel: 'Background colour',
                value: s.captionBackgroundColor,
                options: captionBackgroundSwatches,
                onChanged: (v) =>
                    ctl.change((s) => s.copyWith(captionBackgroundColor: v)),
              ),
            ),
            if (lowContrast(s.captionTextColor, s.captionBackgroundColor))
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
                child: Text(
                  'Text may be hard to read',
                  style: HarkType.small.copyWith(
                    color: HarkColors.of(context).attention,
                  ),
                ),
              ),
          ],
        ),
      ],
    );
  }
}
