import 'package:flutter/material.dart';

import '../tokens.dart';
import 'buttons.dart';
import 'choice.dart';
import 'feedback.dart';
import 'pressable.dart';

enum ModelTileState { notDownloaded, downloading, ready }

String formatSpeed(double? x) =>
    x == null ? 'Not measured' : '${x.round()}× real time';

/// Accuracy is words right on LibriSpeech, mapped 80..100% onto the bar.
double accuracyFill(double acc) => ((acc - 80) / 20).clamp(0.0, 1.0);

class ModelTile extends StatelessWidget {
  const ModelTile({
    super.key,
    required this.name,
    required this.description,
    required this.state,
    this.accuracy,
    this.speed,
    this.timing,
    this.selected = false,
    this.recommended = false,
    this.progress = 0,
    this.onSelect,
    this.onDownload,
    this.onCancel,
    this.onMeasure,
    this.onDelete,
    this.error,
    this.onRetry,
    this.details,
    this.vocabulary = false,
    this.experimental = false,
    this.unavailable,
  });

  final String name;
  final String description;
  final ModelTileState state;

  /// Percent of words right, e.g. 91.8.
  final double? accuracy;

  /// Times real time, or null when not measured on this device.
  final double? speed;

  /// Replaces the speed meter text, e.g. "About 1 s per sentence here".
  final String? timing;
  final bool selected;
  final bool recommended;
  final double progress;
  final VoidCallback? onSelect;
  final VoidCallback? onDownload;
  final VoidCallback? onCancel;
  final VoidCallback? onMeasure;

  /// Frees the disk space of an installed model; asks first.
  final VoidCallback? onDelete;

  /// Why the last download or speed test failed.
  final String? error;
  final VoidCallback? onRetry;

  /// A quiet line of facts under the meters, e.g. "538 MB download · 2.4 GB of memory · MIT".
  final String? details;

  /// Shows the "Vocabulary" badge: the model honours the user's word list.
  final bool vocabulary;

  /// Shows the "Experimental" badge.
  final bool experimental;

  /// Why this machine cannot run the model; disables the whole card.
  final String? unavailable;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final ready = state == ModelTileState.ready;
    final blocked = unavailable != null;
    return Opacity(
      opacity: blocked ? 0.55 : 1,
      child: _card(context, c, ready, blocked),
    );
  }

  Widget _card(BuildContext context, HarkColors c, bool ready, bool blocked) {
    return HarkPressable(
      onTap: state == ModelTileState.downloading || blocked ? null : onSelect,
      semanticLabel: state == ModelTileState.downloading || blocked
          ? null
          : name,
      selected: selected,
      radius: 12,
      focusRing: state != ModelTileState.downloading,
      builder: (context, hovered, _) => Container(
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
          color: hovered ? c.hover : c.raised,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(
            color: selected ? c.focus : c.line,
            width: selected ? 1.5 : 1,
          ),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            HarkRadio(on: selected, enabled: ready && !blocked),
            const SizedBox(width: 14),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Wrap(
                    crossAxisAlignment: WrapCrossAlignment.center,
                    spacing: 8,
                    children: [
                      Text(name, style: HarkType.label.copyWith(color: c.text)),
                      if (selected) _Badge('In use', c.focus, c.ground),
                      if (recommended && !selected)
                        _Badge('Recommended', c.hover, c.muted),
                      if (vocabulary) _Badge('Vocabulary', c.hover, c.muted),
                      if (experimental)
                        _Badge('Experimental', c.attentionTint, c.text),
                    ],
                  ),
                  const SizedBox(height: 3),
                  Text(
                    description,
                    style: HarkType.small.copyWith(color: c.muted),
                  ),
                  const SizedBox(height: 10),
                  if (blocked)
                    Text(
                      unavailable!,
                      style: HarkType.small.copyWith(color: c.text),
                    )
                  else if (state == ModelTileState.downloading)
                    DownloadBar(value: progress)
                  else
                    Wrap(
                      spacing: 24,
                      runSpacing: 8,
                      children: [
                        if (accuracy != null)
                          _Meter(
                            label:
                                '${accuracy!.toStringAsFixed(1)}% words right',
                            fill: accuracyFill(accuracy!),
                            active: true,
                          ),
                        _Meter(
                          label: timing ?? formatSpeed(speed),
                          fill: timing != null
                              ? 0
                              : speed == null
                              ? 0
                              : (speed! / 100).clamp(0.0, 1.0),
                          active: timing != null
                              ? !timing!.startsWith('Not')
                              : speed != null,
                        ),
                      ],
                    ),
                  if (details != null && !blocked) ...[
                    const SizedBox(height: 8),
                    Text(
                      details!,
                      style: HarkType.small.copyWith(color: c.muted),
                    ),
                  ],
                  if (error != null) ...[
                    const SizedBox(height: 8),
                    InlineError(message: error!, onRetry: onRetry),
                  ],
                ],
              ),
            ),
            const SizedBox(width: 12),
            if (!blocked)
              switch (state) {
                ModelTileState.notDownloaded => HarkButton(
                  label: 'Download',
                  onPressed: onDownload,
                ),
                ModelTileState.downloading => HarkButton(
                  label: 'Cancel',
                  variant: HarkButtonVariant.ghost,
                  onPressed: onCancel,
                ),
                ModelTileState.ready => Column(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  spacing: 6,
                  children: [
                    if (speed == null && onMeasure != null)
                      HarkButton(label: 'Measure', onPressed: onMeasure),
                    if (onDelete != null && !selected)
                      ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 240),
                        child: InlineConfirm(
                          label: 'Delete',
                          question: 'Delete $name? You can download it again.',
                          confirmLabel: 'Delete',
                          onConfirm: onDelete!,
                        ),
                      ),
                  ],
                ),
              },
          ],
        ),
      ),
    );
  }
}

/// A group label over a run of [ModelTile]s, e.g. "Recommended for German".
class ModelGroupHeader extends StatelessWidget {
  const ModelGroupHeader({super.key, required this.title, this.note});

  final String title;

  /// A line under the title, e.g. a warning that every model struggles in this language.
  final String? note;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Padding(
      padding: const EdgeInsets.only(top: 8, bottom: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: Text(title, style: HarkType.label.copyWith(color: c.text)),
          ),
          if (note != null) ...[
            const SizedBox(height: 2),
            Text(note!, style: HarkType.small.copyWith(color: c.muted)),
          ],
        ],
      ),
    );
  }
}

class HarkRadio extends StatelessWidget {
  const HarkRadio({super.key, required this.on, required this.enabled});
  final bool on;
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Padding(
      padding: const EdgeInsets.only(top: 2),
      child: Container(
        width: 16,
        height: 16,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          border: Border.all(
            color: on
                ? c.focus
                : c.lineStrong.withValues(alpha: enabled ? 1 : 0.5),
            width: 1.6,
          ),
        ),
        child: on
            ? Container(
                width: 8,
                height: 8,
                decoration: BoxDecoration(
                  color: c.focus,
                  shape: BoxShape.circle,
                ),
              )
            : null,
      ),
    );
  }
}

class _Badge extends StatelessWidget {
  const _Badge(this.text, this.bg, this.fg);
  final String text;
  final Color bg;
  final Color fg;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
    decoration: BoxDecoration(
      color: bg,
      borderRadius: BorderRadius.circular(4),
    ),
    child: Text(
      text,
      style: HarkType.small.copyWith(
        fontSize: 11,
        fontWeight: FontWeight.w600,
        color: fg,
      ),
    ),
  );
}

class _Meter extends StatelessWidget {
  const _Meter({required this.label, required this.fill, required this.active});
  final String label;
  final double fill;
  final bool active;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return SizedBox(
      width: 150,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            height: 4,
            decoration: BoxDecoration(
              color: c.line,
              borderRadius: BorderRadius.circular(2),
            ),
            alignment: Alignment.centerLeft,
            child: FractionallySizedBox(
              widthFactor: fill,
              child: Container(
                decoration: BoxDecoration(
                  color: c.text,
                  borderRadius: BorderRadius.circular(2),
                ),
              ),
            ),
          ),
          const SizedBox(height: 4),
          Text(
            label,
            style: HarkType.tabularOf(
              HarkType.small,
            ).copyWith(color: active ? c.text : c.muted),
          ),
        ],
      ),
    );
  }
}

/// A thin progress bar with its percentage; [label] replaces "Downloading".
class DownloadBar extends StatelessWidget {
  const DownloadBar({
    super.key,
    required this.value,
    this.label = 'Downloading',
  });
  final double value;
  final String label;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Container(
          height: 4,
          decoration: BoxDecoration(
            color: c.line,
            borderRadius: BorderRadius.circular(2),
          ),
          alignment: Alignment.centerLeft,
          child: FractionallySizedBox(
            widthFactor: value.clamp(0.0, 1.0),
            child: Container(
              decoration: BoxDecoration(
                color: c.focus,
                borderRadius: BorderRadius.circular(2),
              ),
            ),
          ),
        ),
        const SizedBox(height: 4),
        Text(
          '$label · ${(value * 100).round()}%',
          style: HarkType.tabularOf(HarkType.small).copyWith(color: c.muted),
        ),
      ],
    );
  }
}

class MemorySegment {
  const MemorySegment(this.label, this.mb, {this.loaded = true});
  final String label;
  final double mb;
  final bool loaded;
}

class MemoryMeter extends StatelessWidget {
  const MemoryMeter({
    super.key,
    required this.totalMb,
    required this.caption,
    required this.segments,
    this.scaleMb = 500,
  });

  final double totalMb;
  final String caption;
  final List<MemorySegment> segments;
  final double scaleMb;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final shades = [c.text, c.focus, c.done];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.baseline,
          textBaseline: TextBaseline.alphabetic,
          children: [
            Text(
              '${totalMb.round()} MB',
              style: HarkType.tabularOf(HarkType.title).copyWith(color: c.text),
            ),
            const SizedBox(width: 8),
            Text(caption, style: HarkType.small.copyWith(color: c.muted)),
          ],
        ),
        const SizedBox(height: 12),
        ClipRRect(
          borderRadius: BorderRadius.circular(4),
          child: Container(
            height: 8,
            color: c.line,
            child: Row(
              children: [
                for (var i = 0; i < segments.length; i++)
                  if (segments[i].loaded)
                    Expanded(
                      flex: (segments[i].mb / scaleMb * 1000).round().clamp(
                        1,
                        1000,
                      ),
                      child: ColoredBox(color: shades[i % shades.length]),
                    ),
                Expanded(
                  flex:
                      (1000 -
                              segments
                                  .where((s) => s.loaded)
                                  .fold<int>(
                                    0,
                                    (a, s) =>
                                        a +
                                        (s.mb / scaleMb * 1000).round().clamp(
                                          1,
                                          1000,
                                        ),
                                  ))
                          .clamp(1, 1000),
                  child: const SizedBox.shrink(),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),
        for (var i = 0; i < segments.length; i++)
          Padding(
            padding: const EdgeInsets.only(bottom: 6),
            child: Row(
              children: [
                Container(
                  width: 8,
                  height: 8,
                  decoration: BoxDecoration(
                    color: segments[i].loaded
                        ? shades[i % shades.length]
                        : null,
                    border: segments[i].loaded
                        ? null
                        : Border.all(color: c.muted),
                    borderRadius: BorderRadius.circular(2),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    segments[i].label,
                    style: HarkType.small.copyWith(
                      color: segments[i].loaded ? c.text : c.muted,
                    ),
                  ),
                ),
                Text(
                  segments[i].loaded
                      ? '${segments[i].mb.round()} MB'
                      : 'not loaded',
                  style: HarkType.tabularOf(
                    HarkType.small,
                  ).copyWith(color: segments[i].loaded ? c.text : c.muted),
                ),
              ],
            ),
          ),
      ],
    );
  }
}
