import 'package:flutter/material.dart';

import '../icons.dart';
import '../tokens.dart';
import 'buttons.dart';
import 'keycap.dart';
import 'pressable.dart';

class HarkTextField extends StatelessWidget {
  const HarkTextField({
    super.key,
    this.controller,
    this.hint,
    this.icon,
    this.onChanged,
    this.onSubmitted,
    this.enabled = true,
    this.semanticLabel,
    this.initialValue,
  });

  final TextEditingController? controller;
  final String? initialValue;
  final String? hint;
  final HarkIcons? icon;
  final ValueChanged<String>? onChanged;
  final ValueChanged<String>? onSubmitted;
  final bool enabled;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final border = OutlineInputBorder(
      borderRadius: BorderRadius.circular(HarkRadius.control),
      borderSide: BorderSide(color: c.line),
    );
    return SizedBox(
      height: HarkSpace.controlHeightOf(context),
      child: Semantics(
        label: semanticLabel ?? hint,
        textField: true,
        excludeSemantics: true,
        child: TextFormField(
          controller: controller,
          initialValue: controller == null ? initialValue : null,
          enabled: enabled,
          onChanged: onChanged,
          onFieldSubmitted: onSubmitted,
          style: HarkType.label.copyWith(color: c.text),
          cursorColor: c.focus,
          decoration: InputDecoration(
            isDense: true,
            filled: true,
            fillColor: c.ground,
            hintText: hint,
            hintStyle: HarkType.label.copyWith(
              color: c.muted,
              fontWeight: FontWeight.w400,
            ),
            prefixIcon: icon == null
                ? null
                : Padding(
                    padding: const EdgeInsets.only(left: 11, right: 8),
                    child: HarkIcon(icon!, size: 14, color: c.muted),
                  ),
            prefixIconConstraints: const BoxConstraints(),
            contentPadding: const EdgeInsets.symmetric(
              horizontal: 10,
              vertical: 8,
            ),
            border: border,
            enabledBorder: border,
            disabledBorder: border,
            focusedBorder: border.copyWith(
              borderSide: BorderSide(color: c.focus, width: 1.5),
            ),
          ),
        ),
      ),
    );
  }
}

class HarkSwitch extends StatelessWidget {
  const HarkSwitch({
    super.key,
    required this.value,
    required this.onChanged,
    required this.semanticLabel,
  });

  final bool value;
  final ValueChanged<bool>? onChanged;
  final String semanticLabel;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return HarkPressable(
      onTap: onChanged == null ? null : () => onChanged!(!value),
      semanticLabel: semanticLabel,
      toggled: value,
      radius: HarkRadius.full,
      builder: (context, hovered, focused) => Opacity(
        opacity: onChanged == null ? 0.45 : 1,
        child: SizedBox(
          height: HarkSpace.phoneWidth(context) ? HarkSpace.touch : 20,
          child: Center(
            child: AnimatedContainer(
              duration: const Duration(milliseconds: 150),
              width: 36,
              height: 20,
              decoration: BoxDecoration(
                color: value ? c.focus : c.lineStrong,
                borderRadius: BorderRadius.circular(HarkRadius.full),
              ),
              child: AnimatedAlign(
                duration: const Duration(milliseconds: 150),
                alignment: value ? Alignment.centerRight : Alignment.centerLeft,
                child: Container(
                  width: 16,
                  height: 16,
                  margin: const EdgeInsets.all(2),
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: value ? c.ground : const Color(0xFFF3F4F6),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class SegmentOption<T> {
  const SegmentOption(this.value, this.label);
  final T value;
  final String label;
}

class Segmented<T> extends StatelessWidget {
  const Segmented({
    super.key,
    required this.options,
    required this.value,
    required this.onChanged,
    required this.semanticLabel,
  });

  final List<SegmentOption<T>> options;
  final T value;
  final ValueChanged<T>? onChanged;
  final String semanticLabel;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      container: true,
      label: semanticLabel,
      child: Opacity(
        opacity: onChanged == null ? 0.45 : 1,
        child: Container(
          padding: const EdgeInsets.all(2),
          decoration: BoxDecoration(
            color: c.ground,
            border: Border.all(color: c.line),
            borderRadius: BorderRadius.circular(HarkRadius.control),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (var i = 0; i < options.length; i++) ...[
                if (i > 0) const SizedBox(width: 2),
                Flexible(
                  child: HarkPressable(
                    onTap: onChanged == null
                        ? null
                        : () => onChanged!(options[i].value),
                    semanticLabel: options[i].label,
                    selected: options[i].value == value,
                    radius: 8,
                    builder: (context, hovered, _) {
                      final on = options[i].value == value;
                      return Container(
                        height: HarkSpace.phoneWidth(context)
                            ? HarkSpace.touch - 4
                            : 26,
                        padding: const EdgeInsets.symmetric(horizontal: 12),
                        alignment: Alignment.center,
                        decoration: BoxDecoration(
                          color: on ? c.hover : Colors.transparent,
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: Text(
                          options[i].label,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: HarkType.label.copyWith(
                            color: on || hovered ? c.text : c.muted,
                            fontWeight: on ? FontWeight.w500 : FontWeight.w400,
                          ),
                        ),
                      );
                    },
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class HarkSlider extends StatelessWidget {
  const HarkSlider({
    super.key,
    required this.label,
    required this.value,
    required this.min,
    required this.max,
    required this.valueText,
    required this.onChanged,
    this.divisions,
  });

  final String label;
  final double value;
  final double min;
  final double max;
  final String valueText;
  final ValueChanged<double>? onChanged;
  final int? divisions;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Row(
      children: [
        SizedBox(
          width: 80,
          child: Text(label, style: HarkType.label.copyWith(color: c.text)),
        ),
        const SizedBox(width: 12),
        Expanded(
          child: SliderTheme(
            data: SliderThemeData(
              trackHeight: 4,
              activeTrackColor: c.focus,
              inactiveTrackColor: c.line,
              thumbColor: Theme.of(context).brightness == Brightness.dark
                  ? c.text
                  : c.surface,
              disabledActiveTrackColor: c.lineStrong,
              disabledInactiveTrackColor: c.line,
              overlayColor: c.focus.withValues(alpha: 0.2),
              thumbShape: const _HarkThumb(),
              tickMarkShape: SliderTickMarkShape.noTickMark,
              trackShape: const RoundedRectSliderTrackShape(),
              overlayShape: const RoundSliderOverlayShape(overlayRadius: 14),
            ),
            child: Slider(
              value: value.clamp(min, max),
              min: min,
              max: max,
              divisions: divisions,
              label: valueText,
              semanticFormatterCallback: (_) => valueText,
              onChanged: onChanged,
            ),
          ),
        ),
        const SizedBox(width: 12),
        SizedBox(
          width: 48,
          child: Text(
            valueText,
            textAlign: TextAlign.right,
            style: HarkType.tabularOf(HarkType.label).copyWith(color: c.text),
          ),
        ),
      ],
    );
  }
}

class _HarkThumb extends SliderComponentShape {
  const _HarkThumb();

  @override
  Size getPreferredSize(bool isEnabled, bool isDiscrete) =>
      const Size.fromRadius(8);

  @override
  void paint(
    PaintingContext context,
    Offset center, {
    required Animation<double> activationAnimation,
    required Animation<double> enableAnimation,
    required bool isDiscrete,
    required TextPainter labelPainter,
    required RenderBox parentBox,
    required SliderThemeData sliderTheme,
    required TextDirection textDirection,
    required double value,
    required double textScaleFactor,
    required Size sizeWithOverflow,
  }) {
    final canvas = context.canvas;
    canvas.drawCircle(center, 8, Paint()..color = const Color(0x33000000));
    canvas.drawCircle(center, 7.5, Paint()..color = sliderTheme.thumbColor!);
  }
}

/// Shows the current shortcut as keycaps, or a prompt while recording.
class ShortcutField extends StatelessWidget {
  const ShortcutField({
    super.key,
    required this.keys,
    required this.onChange,
    this.prefix = 'Hold',
    this.recording = false,
    this.prompt = 'Press the key or keys you want to use…',
    this.onCancel,
    this.onUseFn,
    this.warning,
  });

  final List<String> keys;
  final String prefix;
  final bool recording;
  final String prompt;
  final VoidCallback? onChange;
  final VoidCallback? onCancel;

  /// Recording only: a button to pick fn, which the keyboard events may not report.
  final VoidCallback? onUseFn;
  final String? warning;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Container(
          height: 36,
          padding: const EdgeInsets.only(left: 12, right: 6),
          decoration: BoxDecoration(
            color: c.ground,
            borderRadius: BorderRadius.circular(HarkRadius.control),
            border: Border.all(
              color: recording ? c.focus : c.line,
              width: recording ? 1.5 : 1,
            ),
            boxShadow: recording
                ? [
                    BoxShadow(
                      color: c.focus.withValues(alpha: 0.2),
                      spreadRadius: 3,
                    ),
                  ]
                : null,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (recording)
                Flexible(
                  child: Text(
                    prompt,
                    overflow: TextOverflow.ellipsis,
                    style: HarkType.label.copyWith(color: c.muted),
                  ),
                )
              else ...[
                Text(prefix, style: HarkType.label.copyWith(color: c.text)),
                const SizedBox(width: 6),
                Keycaps(keys),
              ],
              const SizedBox(width: 16),
              if (recording && onUseFn != null)
                HarkButton(
                  label: 'Use fn',
                  variant: HarkButtonVariant.ghost,
                  onPressed: onUseFn,
                ),
              HarkButton(
                label: recording ? 'Cancel' : 'Change',
                variant: HarkButtonVariant.ghost,
                onPressed: recording ? onCancel : onChange,
              ),
            ],
          ),
        ),
        if (warning != null) ...[
          const SizedBox(height: 10),
          Text(warning!, style: HarkType.small.copyWith(color: c.attention)),
        ],
      ],
    );
  }
}

/// Used by WordChip and ReplaceRow.
class HarkRemoveButton extends StatelessWidget {
  const HarkRemoveButton({
    super.key,
    required this.semanticLabel,
    required this.onPressed,
  });

  final String semanticLabel;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return HarkPressable(
      onTap: onPressed,
      semanticLabel: semanticLabel,
      radius: 4,
      builder: (context, hovered, _) => Container(
        width: HarkSpace.phoneWidth(context) ? HarkSpace.touch : 22,
        height: HarkSpace.phoneWidth(context) ? HarkSpace.touch : 22,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: hovered ? c.hover : Colors.transparent,
          borderRadius: BorderRadius.circular(4),
        ),
        child: HarkIcon(HarkIcons.close, size: 12, color: c.muted),
      ),
    );
  }
}
