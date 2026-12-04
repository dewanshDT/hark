import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../tokens.dart';

/// A block of release notes: headings, bullets, paragraphs, and `**bold**`, `` `code` `` and
/// `[links](https://…)` inside them. Not a full Markdown renderer.
class ReleaseNotes extends StatefulWidget {
  const ReleaseNotes({super.key, required this.markdown, this.onLink});

  final String markdown;

  /// Called with the address when a link is clicked.
  final ValueChanged<String>? onLink;

  @override
  State<ReleaseNotes> createState() => _ReleaseNotesState();
}

enum _BlockKind { heading, bullet, paragraph }

class _Block {
  const _Block(this.kind, this.text);
  final _BlockKind kind;
  final String text;
}

List<_Block> _blocks(String markdown) {
  final out = <_Block>[];
  final paragraph = <String>[];
  void flush() {
    if (paragraph.isNotEmpty) {
      out.add(_Block(_BlockKind.paragraph, paragraph.join(' ')));
      paragraph.clear();
    }
  }

  for (final raw in markdown.split('\n')) {
    final line = raw.trim();
    final heading = RegExp(r'^#{1,6}\s+(.*)$').firstMatch(line);
    final bullet = RegExp(r'^[-*+]\s+(.*)$').firstMatch(line);
    if (line.isEmpty) {
      flush();
    } else if (heading != null) {
      flush();
      out.add(_Block(_BlockKind.heading, heading.group(1)!));
    } else if (bullet != null) {
      flush();
      out.add(_Block(_BlockKind.bullet, bullet.group(1)!));
    } else {
      paragraph.add(line);
    }
  }
  flush();
  return out;
}

class _ReleaseNotesState extends State<ReleaseNotes> {
  final _recognizers = <TapGestureRecognizer>[];

  @override
  void dispose() {
    for (final r in _recognizers) {
      r.dispose();
    }
    super.dispose();
  }

  static final _inline = RegExp(
    r'\[([^\]]+)\]\(([^)\s]+)\)|\*\*([^*]+)\*\*|`([^`]+)`',
  );

  List<InlineSpan> _spans(String text, TextStyle base, HarkColors c) {
    final spans = <InlineSpan>[];
    var at = 0;
    for (final m in _inline.allMatches(text)) {
      if (m.start > at) spans.add(TextSpan(text: text.substring(at, m.start)));
      if (m.group(1) != null) {
        final url = m.group(2)!;
        final tap = TapGestureRecognizer()
          ..onTap = () => widget.onLink?.call(url);
        _recognizers.add(tap);
        spans.add(
          TextSpan(
            text: m.group(1),
            recognizer: tap,
            mouseCursor: SystemMouseCursors.click,
            style: TextStyle(
              color: c.focus,
              decoration: TextDecoration.underline,
              decorationColor: c.focus,
            ),
          ),
        );
      } else if (m.group(3) != null) {
        spans.add(
          TextSpan(
            text: m.group(3),
            style: const TextStyle(fontWeight: FontWeight.w600),
          ),
        );
      } else {
        spans.add(
          TextSpan(
            text: m.group(4),
            style: TextStyle(
              fontFamily: 'Menlo',
              fontFamilyFallback: const ['monospace'],
              backgroundColor: c.hover,
            ),
          ),
        );
      }
      at = m.end;
    }
    if (at < text.length) spans.add(TextSpan(text: text.substring(at)));
    return spans;
  }

  @override
  Widget build(BuildContext context) {
    for (final r in _recognizers) {
      r.dispose();
    }
    _recognizers.clear();
    final c = HarkColors.of(context);
    final blocks = _blocks(widget.markdown);
    final body = HarkType.body.copyWith(color: c.text, height: 1.5);
    return Semantics(
      container: true,
      label: 'Release notes',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          for (var i = 0; i < blocks.length; i++)
            Padding(
              padding: EdgeInsets.only(top: i == 0 ? 0 : 8),
              child: switch (blocks[i].kind) {
                _BlockKind.heading => Text.rich(
                  TextSpan(
                    children: _spans(blocks[i].text, body, c),
                    style: HarkType.label.copyWith(color: c.text),
                  ),
                ),
                _BlockKind.bullet => Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SizedBox(
                      width: 16,
                      child: Text('•', style: body.copyWith(color: c.muted)),
                    ),
                    Expanded(
                      child: Text.rich(
                        TextSpan(
                          children: _spans(blocks[i].text, body, c),
                          style: body,
                        ),
                      ),
                    ),
                  ],
                ),
                _BlockKind.paragraph => Text.rich(
                  TextSpan(
                    children: _spans(blocks[i].text, body, c),
                    style: body,
                  ),
                ),
              },
            ),
        ],
      ),
    );
  }
}
