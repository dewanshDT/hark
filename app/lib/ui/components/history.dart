import 'package:flutter/material.dart';

import '../icons.dart';
import '../tokens.dart';
import 'buttons.dart';
import 'inputs.dart';
import 'pressable.dart';

class SelectOption<T> {
  const SelectOption(this.value, this.label);
  final T value;
  final String label;
}

/// A compact dropdown: a real button that opens a keyboard-navigable menu.
class HarkSelect<T> extends StatelessWidget {
  const HarkSelect({
    super.key,
    required this.options,
    required this.value,
    required this.onChanged,
    required this.semanticLabel,
    this.width = 140,
  });

  final List<SelectOption<T>> options;
  final T value;
  final ValueChanged<T>? onChanged;
  final String semanticLabel;
  final double width;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final current = options.firstWhere(
      (o) => o.value == value,
      orElse: () => options.first,
    );
    return MenuAnchor(
      style: MenuStyle(
        backgroundColor: WidgetStatePropertyAll(c.raised),
        surfaceTintColor: const WidgetStatePropertyAll(Colors.transparent),
        side: WidgetStatePropertyAll(BorderSide(color: c.line)),
        shape: WidgetStatePropertyAll(
          RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(HarkRadius.control),
          ),
        ),
        minimumSize: WidgetStatePropertyAll(Size(width, 0)),
      ),
      menuChildren: [
        for (final o in options)
          MenuItemButton(
            onPressed: onChanged == null ? null : () => onChanged!(o.value),
            style: ButtonStyle(
              textStyle: WidgetStatePropertyAll(HarkType.label),
              foregroundColor: WidgetStatePropertyAll(c.text),
              overlayColor: WidgetStatePropertyAll(c.hover),
            ),
            trailingIcon: o.value == value
                ? HarkIcon(HarkIcons.check, size: 14, color: c.focus)
                : null,
            child: Text(o.label),
          ),
      ],
      builder: (context, controller, _) => HarkPressable(
        onTap: onChanged == null
            ? null
            : () => controller.isOpen ? controller.close() : controller.open(),
        semanticLabel: '$semanticLabel: ${current.label}',
        builder: (context, hovered, _) => Opacity(
          opacity: onChanged == null ? 0.45 : 1,
          child: Container(
            width: width,
            height: HarkSpace.controlHeightOf(context),
            padding: const EdgeInsets.only(left: 10, right: 8),
            decoration: BoxDecoration(
              color: hovered ? c.hover : c.ground,
              borderRadius: BorderRadius.circular(HarkRadius.control),
              border: Border.all(color: c.line),
            ),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    current.label,
                    overflow: TextOverflow.ellipsis,
                    style: HarkType.label.copyWith(
                      color: c.text,
                      fontWeight: FontWeight.w400,
                    ),
                  ),
                ),
                HarkIcon(HarkIcons.chevronDown, size: 14, color: c.muted),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Sticky day label with a count and an inline-confirmed "Clear day".
/// Confirmation is plain, never red: red means only that the mic is live.
class DayHeader extends StatefulWidget {
  const DayHeader({
    super.key,
    required this.label,
    required this.count,
    required this.onClear,
  });

  final String label;
  final int count;
  final VoidCallback onClear;

  @override
  State<DayHeader> createState() => _DayHeaderState();
}

class _DayHeaderState extends State<DayHeader> {
  bool _confirming = false;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final plural = widget.count == 1 ? 'dictation' : 'dictations';
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 16),
      decoration: BoxDecoration(
        color: c.sidebar,
        border: Border(bottom: BorderSide(color: c.line)),
      ),
      child: Row(
        children: [
          Semantics(
            header: true,
            child: Text.rich(
              TextSpan(
                children: [
                  TextSpan(
                    text: widget.label,
                    style: HarkType.small.copyWith(
                      color: c.text,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  TextSpan(text: ' · ${widget.count}'),
                ],
              ),
              style: HarkType.small.copyWith(color: c.muted),
            ),
          ),
          const Spacer(),
          if (_confirming) ...[
            Text(
              'Delete ${widget.count} $plural?',
              style: HarkType.small.copyWith(color: c.muted),
            ),
            const SizedBox(width: 8),
            _Small(
              label: 'Delete ${widget.label}',
              text: 'Delete',
              onPressed: () {
                setState(() => _confirming = false);
                widget.onClear();
              },
            ),
            _Small(
              label: 'Keep ${widget.label}',
              text: 'Keep',
              onPressed: () => setState(() => _confirming = false),
            ),
          ] else
            _Small(
              label: 'Clear day ${widget.label}',
              text: 'Clear day',
              onPressed: () => setState(() => _confirming = true),
            ),
        ],
      ),
    );
  }
}

class _Small extends StatelessWidget {
  const _Small({
    required this.label,
    required this.text,
    required this.onPressed,
  });

  final String label;
  final String text;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return HarkPressable(
      onTap: onPressed,
      semanticLabel: label,
      radius: 6,
      builder: (context, hovered, _) => Container(
        height: 24,
        padding: const EdgeInsets.symmetric(horizontal: 8),
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: hovered ? c.hover : Colors.transparent,
          borderRadius: BorderRadius.circular(6),
        ),
        child: Text(text, style: HarkType.small.copyWith(color: c.focus)),
      ),
    );
  }
}

String _norm(String w) =>
    w.toLowerCase().replaceAll(RegExp(r"[^\p{L}\p{N}']", unicode: true), '');

/// Words of [raw] with a flag for the ones the clean-up removed or changed.
List<(String word, bool removed)> rawDiff(String raw, String cleaned) {
  final a = raw.split(RegExp(r'\s+')).where((w) => w.isNotEmpty).toList();
  final b = cleaned
      .split(RegExp(r'\s+'))
      .map(_norm)
      .where((w) => w.isNotEmpty)
      .toList();
  final an = a.map(_norm).toList();
  final dp = List.generate(a.length + 1, (_) => List.filled(b.length + 1, 0));
  for (var i = a.length - 1; i >= 0; i--) {
    for (var j = b.length - 1; j >= 0; j--) {
      dp[i][j] = an[i] == b[j]
          ? dp[i + 1][j + 1] + 1
          : (dp[i + 1][j] >= dp[i][j + 1] ? dp[i + 1][j] : dp[i][j + 1]);
    }
  }
  final kept = List.filled(a.length, false);
  var i = 0, j = 0;
  while (i < a.length && j < b.length) {
    if (an[i] == b[j]) {
      kept[i] = true;
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      i++;
    } else {
      j++;
    }
  }
  return [
    for (var k = 0; k < a.length; k++) (a[k], !kept[k] && an[k].isNotEmpty),
  ];
}

/// What the engine heard, with removed words struck through (D10).
class OriginalText extends StatelessWidget {
  const OriginalText({super.key, required this.raw, required this.cleaned});

  final String raw;
  final String cleaned;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final base = HarkType.body.copyWith(
      fontSize: 13,
      color: c.muted,
      height: 1.5,
    );
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      decoration: BoxDecoration(
        color: c.ground,
        border: Border.all(color: c.line),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Text.rich(
        TextSpan(
          children: [
            const TextSpan(text: 'You said: '),
            for (final (word, removed) in rawDiff(raw, cleaned)) ...[
              TextSpan(
                text: word,
                style: removed
                    ? TextStyle(
                        decoration: TextDecoration.lineThrough,
                        decorationColor: c.muted,
                      )
                    : TextStyle(color: c.text),
              ),
              const TextSpan(text: ' '),
            ],
          ],
        ),
        style: base,
      ),
    );
  }
}

/// A small "heard → meant" form that adds a vocabulary replacement.
class ReplaceWordForm extends StatefulWidget {
  const ReplaceWordForm({
    super.key,
    required this.onAdd,
    required this.onCancel,
    this.initialHeard = '',
  });

  final void Function(String heard, String meant) onAdd;
  final VoidCallback onCancel;
  final String initialHeard;

  @override
  State<ReplaceWordForm> createState() => _ReplaceWordFormState();
}

class _ReplaceWordFormState extends State<ReplaceWordForm> {
  late final _heard = TextEditingController(text: widget.initialHeard);
  final _meant = TextEditingController();

  @override
  void initState() {
    super.initState();
    _heard.addListener(_changed);
    _meant.addListener(_changed);
  }

  void _changed() => setState(() {});

  @override
  void dispose() {
    _heard.dispose();
    _meant.dispose();
    super.dispose();
  }

  bool get _valid =>
      _heard.text.trim().isNotEmpty &&
      _meant.text.trim().isNotEmpty &&
      _heard.text.trim().toLowerCase() != _meant.text.trim().toLowerCase();

  void _submit() {
    if (_valid) widget.onAdd(_heard.text.trim(), _meant.text.trim());
  }

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        SizedBox(
          width: 160,
          child: HarkTextField(
            controller: _heard,
            hint: 'Hark heard',
            semanticLabel: 'Hark heard',
            onSubmitted: (_) => _submit(),
          ),
        ),
        HarkIcon(HarkIcons.arrowRight, size: 14, color: c.muted),
        SizedBox(
          width: 160,
          child: HarkTextField(
            controller: _meant,
            hint: 'You meant',
            semanticLabel: 'You meant',
            onSubmitted: (_) => _submit(),
          ),
        ),
        HarkButton(
          label: 'Add',
          variant: HarkButtonVariant.primary,
          onPressed: _valid ? _submit : null,
        ),
        HarkButton(
          label: 'Cancel',
          variant: HarkButtonVariant.ghost,
          onPressed: widget.onCancel,
        ),
      ],
    );
  }
}

/// One dictation: a single line that expands in place. The line and the
/// actions are separate buttons, never nested.
class HistoryRow extends StatefulWidget {
  const HistoryRow({
    super.key,
    required this.time,
    required this.app,
    required this.text,
    required this.raw,
    required this.expanded,
    required this.onToggle,
    required this.onCopy,
    required this.onInsertAgain,
    required this.onCopyRaw,
    required this.onAddReplacement,
    required this.onDelete,
  });

  final String time;
  final String app;
  final String text;
  final String raw;
  final bool expanded;
  final VoidCallback onToggle;
  final VoidCallback onCopy;
  final VoidCallback onInsertAgain;
  final VoidCallback onCopyRaw;
  final void Function(String heard, String meant) onAddReplacement;
  final VoidCallback onDelete;

  @override
  State<HistoryRow> createState() => _HistoryRowState();
}

class _HistoryRowState extends State<HistoryRow> {
  bool _replacing = false;
  String? _done;

  @override
  void didUpdateWidget(HistoryRow old) {
    super.didUpdateWidget(old);
    if (!widget.expanded) {
      _replacing = false;
      _done = null;
    }
  }

  void _say(String s) => setState(() => _done = s);

  String get _firstRemoved {
    for (final (w, removed) in rawDiff(widget.raw, widget.text)) {
      if (removed) return w.replaceAll(RegExp(r'^\W+|\W+$'), '');
    }
    return '';
  }

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final e = widget.expanded;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
      decoration: BoxDecoration(
        color: e ? c.ground.withValues(alpha: 0.5) : Colors.transparent,
        border: Border(bottom: BorderSide(color: c.line)),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 64,
            child: Padding(
              padding: const EdgeInsets.only(top: 5),
              child: Text(
                widget.time,
                style: HarkType.tabularOf(
                  HarkType.small,
                ).copyWith(color: c.muted),
              ),
            ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                HarkPressable(
                  onTap: widget.onToggle,
                  semanticLabel:
                      '${widget.time}, ${widget.app}: ${widget.text}',
                  selected: e,
                  radius: 6,
                  builder: (context, hovered, _) => Padding(
                    padding: const EdgeInsets.symmetric(vertical: 2),
                    child: Text(
                      widget.text,
                      maxLines: e ? null : 1,
                      overflow: e
                          ? TextOverflow.visible
                          : TextOverflow.ellipsis,
                      style: HarkType.body.copyWith(color: c.text),
                    ),
                  ),
                ),
                if (e) ...[
                  const SizedBox(height: 8),
                  OriginalText(raw: widget.raw, cleaned: widget.text),
                  const SizedBox(height: 10),
                  if (_replacing)
                    ReplaceWordForm(
                      initialHeard: _firstRemoved,
                      onCancel: () => setState(() => _replacing = false),
                      onAdd: (h, m) {
                        widget.onAddReplacement(h, m);
                        setState(() {
                          _replacing = false;
                          _done = 'Added: $h → $m';
                        });
                      },
                    )
                  else
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        HarkButton(
                          label: _done == 'Copied' ? 'Copied' : 'Copy',
                          onPressed: () {
                            widget.onCopy();
                            _say('Copied');
                          },
                        ),
                        HarkButton(
                          label: _done == 'Inserted'
                              ? 'Inserted'
                              : 'Insert again',
                          onPressed: () {
                            widget.onInsertAgain();
                            _say('Inserted');
                          },
                        ),
                        HarkButton(
                          label: _done == 'Copied what I said'
                              ? 'Copied'
                              : 'Copy what I said',
                          onPressed: () {
                            widget.onCopyRaw();
                            _say('Copied what I said');
                          },
                        ),
                        HarkButton(
                          label: 'Always replace a word…',
                          variant: HarkButtonVariant.ghost,
                          onPressed: () => setState(() => _replacing = true),
                        ),
                        HarkButton(
                          label: 'Delete',
                          variant: HarkButtonVariant.ghost,
                          onPressed: widget.onDelete,
                        ),
                        if (_done != null && _done!.startsWith('Added'))
                          Text(
                            _done!,
                            style: HarkType.small.copyWith(color: c.muted),
                          ),
                      ],
                    ),
                  const SizedBox(height: 4),
                ],
              ],
            ),
          ),
          const SizedBox(width: 12),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
            decoration: BoxDecoration(
              color: c.ground,
              border: Border.all(color: c.line),
              borderRadius: BorderRadius.circular(HarkRadius.chip),
            ),
            child: Text(
              widget.app,
              style: HarkType.small.copyWith(color: c.muted),
            ),
          ),
        ],
      ),
    );
  }
}
