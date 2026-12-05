import 'dart:math';

import 'package:flutter/material.dart';

import '../tokens.dart';
import 'inputs.dart';
import 'pressable.dart';

/// Parses `#RRGGBB` (any case) into an opaque colour, or null.
Color? parseHexColor(String s) {
  final m = RegExp(r'^#([0-9a-fA-F]{6})$').firstMatch(s.trim());
  if (m == null) return null;
  return Color(0xFF000000 | int.parse(m.group(1)!, radix: 16));
}

double _luminance(Color c) {
  double lin(double v) =>
      v <= 0.03928 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
}

/// WCAG contrast ratio between two colours, 1 to 21.
double contrastRatio(Color a, Color b) {
  final la = _luminance(a);
  final lb = _luminance(b);
  final hi = la > lb ? la : lb;
  final lo = la > lb ? lb : la;
  return (hi + 0.05) / (lo + 0.05);
}

class SwatchOption {
  const SwatchOption(this.label, this.hex);
  final String label;
  final String hex;
}

/// A row of colour dots plus a Custom entry that takes a `#RRGGBB` value.
/// [onChanged] only fires with valid, upper-case hex.
class HarkSwatchPicker extends StatefulWidget {
  const HarkSwatchPicker({
    super.key,
    required this.semanticLabel,
    required this.value,
    required this.options,
    required this.onChanged,
  });

  final String semanticLabel;
  final String value;
  final List<SwatchOption> options;
  final ValueChanged<String> onChanged;

  @override
  State<HarkSwatchPicker> createState() => _HarkSwatchPickerState();
}

class _HarkSwatchPickerState extends State<HarkSwatchPicker> {
  late bool _custom = !_isPreset(widget.value);
  late final TextEditingController _controller = TextEditingController(
    text: widget.value,
  );
  bool _invalid = false;

  bool _isPreset(String hex) =>
      widget.options.any((o) => o.hex.toUpperCase() == hex.toUpperCase());

  @override
  void didUpdateWidget(HarkSwatchPicker old) {
    super.didUpdateWidget(old);
    if (old.value != widget.value &&
        widget.value.toUpperCase() != _controller.text.toUpperCase()) {
      _controller.text = widget.value;
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _typed(String v) {
    final text = v.trim();
    final ok = parseHexColor(text) != null;
    setState(() => _invalid = !ok && text.isNotEmpty);
    if (ok) widget.onChanged(text.toUpperCase());
  }

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      container: true,
      label: widget.semanticLabel,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.end,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final o in widget.options) ...[
                _Dot(
                  option: o,
                  selected:
                      !_custom &&
                      o.hex.toUpperCase() == widget.value.toUpperCase(),
                  onTap: () {
                    setState(() {
                      _custom = false;
                      _invalid = false;
                    });
                    widget.onChanged(o.hex.toUpperCase());
                  },
                ),
                const SizedBox(width: 8),
              ],
              HarkPressable(
                onTap: () => setState(() => _custom = true),
                semanticLabel: '${widget.semanticLabel}: Custom',
                selected: _custom,
                radius: HarkRadius.chip,
                builder: (context, hovered, _) => Container(
                  height: 28,
                  padding: const EdgeInsets.symmetric(horizontal: 10),
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: hovered ? c.hover : c.raised,
                    borderRadius: BorderRadius.circular(HarkRadius.chip),
                    border: Border.all(
                      color: _custom ? c.focus : c.line,
                      width: _custom ? 1.5 : 1,
                    ),
                  ),
                  child: Text(
                    'Custom…',
                    style: HarkType.label.copyWith(
                      color: c.text,
                      fontWeight: FontWeight.w400,
                    ),
                  ),
                ),
              ),
            ],
          ),
          if (_custom) ...[
            const SizedBox(height: 8),
            SizedBox(
              width: 140,
              child: HarkTextField(
                controller: _controller,
                hint: '#RRGGBB',
                semanticLabel: '${widget.semanticLabel} hex value',
                onChanged: _typed,
              ),
            ),
            if (_invalid) ...[
              const SizedBox(height: 4),
              Text(
                'Use six hex digits, like #FFD60A',
                style: HarkType.small.copyWith(color: c.attention),
              ),
            ],
          ],
        ],
      ),
    );
  }
}

class _Dot extends StatelessWidget {
  const _Dot({
    required this.option,
    required this.selected,
    required this.onTap,
  });

  final SwatchOption option;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final color = parseHexColor(option.hex) ?? Colors.transparent;
    return Tooltip(
      message: '${option.label} ${option.hex}',
      child: HarkPressable(
        onTap: onTap,
        semanticLabel: option.label,
        selected: selected,
        radius: HarkRadius.full,
        builder: (context, hovered, _) => Container(
          width: 28,
          height: 28,
          padding: const EdgeInsets.all(3),
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            border: Border.all(
              color: selected ? c.focus : (hovered ? c.lineStrong : c.line),
              width: selected ? 2 : 1,
            ),
          ),
          child: DecoratedBox(
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: color,
              border: Border.all(color: c.line),
            ),
          ),
        ),
      ),
    );
  }
}
