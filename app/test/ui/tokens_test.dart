import 'dart:math';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/ui/ui.dart';

double _lin(double v) =>
    v <= 0.03928 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4).toDouble();
double _lum(Color c) =>
    0.2126 * _lin(c.r) + 0.7152 * _lin(c.g) + 0.0722 * _lin(c.b);
double contrast(Color a, Color b) {
  final l1 = _lum(a), l2 = _lum(b);
  return (max(l1, l2) + 0.05) / (min(l1, l2) + 0.05);
}

void main() {
  for (final (name, c) in [
    ('dark', HarkColors.dark),
    ('light', HarkColors.light),
  ]) {
    group('$name contrast', () {
      for (final bg in [c.ground, c.surface, c.raised, c.sidebar, c.hover]) {
        test('text colours on #${bg.toARGB32().toRadixString(16)}', () {
          for (final fg in [
            c.text,
            c.muted,
            c.focus,
            c.done,
            c.attention,
            c.live,
          ]) {
            expect(
              contrast(fg, bg),
              greaterThanOrEqualTo(4.5),
              reason:
                  '#${fg.toARGB32().toRadixString(16)} on #${bg.toARGB32().toRadixString(16)}',
            );
          }
        });
      }
      test('primary button ink on fill', () {
        expect(
          contrast(c.primaryInk, c.primaryFill),
          greaterThanOrEqualTo(4.5),
        );
      });
    });
  }

  test('dark values match spec.design', () {
    expect(HarkColors.dark.ground, const Color(0xFF0F1114));
    expect(HarkColors.dark.live, const Color(0xFFFF5A5F));
    expect(HarkColors.dark.done, const Color(0xFF6FDC9A));
    expect(HarkColors.dark.attention, const Color(0xFFF5C46B));
    expect(HarkColors.dark.focus, const Color(0xFF8AB4FF));
  });

  test('theme carries the colour extension per brightness', () {
    expect(
      buildHarkTheme(Brightness.light).extension<HarkColors>()!.ground,
      HarkColors.light.ground,
    );
    expect(
      buildHarkTheme(Brightness.dark).extension<HarkColors>()!.ground,
      HarkColors.dark.ground,
    );
  });
}
